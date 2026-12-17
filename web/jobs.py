import ctypes
import json
import os
import re
import select
import signal
import sys
from dataclasses import dataclass, field
from datetime import datetime, timedelta, timezone
from pathlib import Path
from shutil import rmtree
from subprocess import Popen
from threading import Condition, Thread
from typing import Optional
from uuid import uuid4

from processing import NO_SOUNDTRACK, WARNINGS, read_phase

RETENTION = timedelta(hours=1)
ROOT = Path("/jobs")
UPLOAD_PREFIX = "upload-"
INPUT_ARCHIVE = "history.zip"


def timeout_seconds():
    return 3600


def remove_tree(folder):
    try:
        rmtree(folder)
    except FileNotFoundError as error:
        if error.filename is not None and Path(error.filename) == folder:
            return True
    except OSError:
        pass
    else:
        return True
    print("Cannot remove job directory, retrying", file=sys.stderr)
    return False


def adopt_render_processes():
    # Puppeteer starts Chromium in a separate session. Linux must reparent
    # orphaned browsers to this server so we can wait for their last writes.
    PR_SET_CHILD_SUBREAPER = 36
    if ctypes.CDLL(None, use_errno=True).prctl(PR_SET_CHILD_SUBREAPER, 1, 0, 0, 0):
        raise OSError(ctypes.get_errno(), "Cannot adopt render processes")


def stop_render_processes():
    # Only one job runs at a time. Newly orphaned descendants are adopted
    # by the main thread as each parent exits, including crash handlers.
    children = Path(f"/proc/self/task/{os.getpid()}/children")
    while pids := children.read_text().split():
        for pid in map(int, pids):
            os.kill(pid, signal.SIGKILL)
            os.waitpid(pid, 0)


@dataclass
class Job:
    owner: str
    folder: Path
    created: str
    state: str = "waiting"
    finished: Optional[str] = None
    cleanup_pending: bool = True
    save_pending: bool = False
    timed_out: bool = False
    missing_soundtrack: bool = False
    warnings: dict[str, list[str]] = field(default_factory=dict)

    def save(self):
        temporary = self.folder / "job.tmp"
        metadata = dict(owner=self.owner, created=self.created, state=self.state, finished=self.finished,
                        timed_out=self.timed_out, missing_soundtrack=self.missing_soundtrack, warnings=self.warnings)
        temporary.write_text(json.dumps(metadata), encoding="utf-8")
        temporary.replace(self.folder / "job.json")

    @property
    def output(self):
        return self.folder / "Charts.zip"

    def clean_files(self):
        self.cleanup_pending = not remove_tree(self.folder / "work")
        if self.state != "done":
            try:
                self.output.unlink(missing_ok=True)
            except OSError:
                print("Cannot remove incomplete output, retrying", file=sys.stderr)
                self.cleanup_pending = True

    def finish(self, state, finished=None):
        self.state = state
        self.finished = finished or datetime.now(timezone.utc).isoformat()
        self.clean_files()
        self.persist_completion()

    def persist_completion(self):
        try:
            self.save()
            self.save_pending = False
        except OSError:
            if not self.save_pending:
                print("Cannot persist job status, retrying", file=sys.stderr)
            self.save_pending = True

    @property
    def published_state(self):
        return "saving" if self.save_pending else self.state

    @property
    def expires(self):
        if self.finished:
            return datetime.fromisoformat(self.finished) + RETENTION

    def visible_to(self, owner):
        return self.owner == owner and (not self.finished or datetime.now(timezone.utc) < self.expires)

    def status(self, waiting):
        remaining = (self.expires - datetime.now(timezone.utc)) if self.finished else None
        return dict(url=f"/jobs/{self.folder.name}", created=self.created, state=self.published_state,
                    expiresInMs=max(0, remaining.total_seconds() * 1000) if remaining is not None else None,
                    timedOut=self.timed_out, missingSoundtrack=self.missing_soundtrack, warnings=self.warnings,
                    phase=read_phase(self.folder / "work") if self.state == "running" else None,
                    position=waiting.index(self) + 1 if self.state == "waiting" else None)


class QuotaExceeded(Exception):
    pass


class Jobs:
    def __init__(self):
        adopt_render_processes()
        ROOT.mkdir(exist_ok=True)
        self.changed = Condition()
        self.abandoned = set()
        self.restore()
        self.expire()
        Thread(target=self.cleanup, daemon=True).start()
        Thread(target=self.run, daemon=True).start()

    def restore(self):
        restored = []
        for folder in ROOT.iterdir():
            if not folder.name.startswith(UPLOAD_PREFIX) and not re.fullmatch(r"[a-f0-9]{32}", folder.name):
                continue
            metadata = folder / "job.json"
            if not metadata.is_file():
                # Interrupted uploads and uncommitted submissions have no owner.
                self.abandoned.add(folder)
                continue
            job = Job(folder=folder, **json.loads(metadata.read_text(encoding="utf-8")))
            if job.state in ("running", "waiting") and not (folder / "work").is_dir():
                # Cleanup ran but the final timestamp never reached disk. Use the
                # earliest known time so a restart cannot renew retention.
                job.finish("failed", finished=job.created)
            elif job.state == "running":
                job.finish("failed")
            restored.append(job)
        ordered = sorted(restored, key=lambda job: job.created)
        self.jobs = {job.folder.name: job for job in ordered}
        self.waiting = [job for job in ordered if job.state == "waiting"]

    def expire(self):
        now = datetime.now(timezone.utc)
        next_check = 60
        self.abandoned = {folder for folder in self.abandoned if not remove_tree(folder)}
        if self.abandoned:
            next_check = 1
        for key, job in list(self.jobs.items()):
            deadline = job.expires
            if deadline is None:
                continue
            if deadline > now:
                if job.save_pending:
                    job.persist_completion()
                if job.cleanup_pending:
                    job.clean_files()
                if job.cleanup_pending or job.save_pending:
                    next_check = min(next_check, 1)
                next_check = min(next_check, (deadline - now).total_seconds())
                continue
            if not remove_tree(job.folder):
                next_check = min(next_check, 1)
                continue
            del self.jobs[key]
        return next_check

    def cleanup(self):
        with self.changed:
            while True:
                self.changed.wait(timeout=self.expire())

    def submit(self, owner, work):
        with self.changed:
            now = datetime.now(timezone.utc)
            personal = [job for job in self.jobs.values() if job.owner == owner]
            if any(not job.finished for job in personal):
                raise QuotaExceeded("Dein Auftrag wartet noch oder läuft. Warte auf den Abschluss oder brich ihn ab.")
            cutoff = now - timedelta(hours=1)
            if sum(datetime.fromisoformat(job.created) > cutoff for job in personal) >= 5:
                raise QuotaExceeded("Du hast bereits fünf Aufträge in den letzten 60 Minuten gestartet. "
                                    "Versuche es eine Stunde nach dem ersten dieser Aufträge erneut.")
            folder = ROOT / uuid4().hex
            folder.mkdir(mode=0o700)
            job = Job(owner, folder, now.isoformat())
            try:
                work.rename(folder / "work")
                job.save()
            except OSError:
                if not remove_tree(folder):
                    self.abandoned.add(folder)
                    self.changed.notify_all()
                raise
            self.jobs[folder.name] = job
            self.waiting.append(job)
            self.changed.notify_all()
            return job.status(self.waiting)

    def personal(self, owner):
        with self.changed:
            return [job.status(self.waiting) for job in reversed(self.jobs.values()) if job.visible_to(owner)]

    def find(self, owner, key, download=False):
        with self.changed:
            job = self.jobs.get(key)
            if job and job.visible_to(owner):
                if not download:
                    return job.status(self.waiting)
                if job.published_state == "done":
                    return job.output.open("rb")

    def cancel(self, owner, key):
        with self.changed:
            job = self.jobs.get(key)
            if not job or not job.visible_to(owner):
                return None
            if job.state == "waiting":
                self.waiting.remove(job)
                job.finish("cancelled")
                self.changed.notify_all()
            elif job.state == "running":
                self.cancel_requested = True
                os.killpg(self.process.pid, signal.SIGKILL)
                self.changed.wait_for(lambda: job.state != "running")
            return job.status(self.waiting)

    def run(self):
        while True:
            with self.changed:
                self.changed.wait_for(lambda: self.waiting)
                job = self.waiting.pop(0)
                job.state = "running"
                self.cancel_requested = False
                try:
                    job.save()
                    work = job.folder / "work"
                    self.process = Popen(
                        [sys.executable, "processing.py", work / INPUT_ARCHIVE, job.output],
                        env=dict(os.environ, TMPDIR=str(work), HOME=str(work)),
                        start_new_session=True,
                    )
                except OSError:
                    job.finish("failed")
                    self.changed.notify_all()
                    continue

            # Reserve the process group ID until cancellation can no longer signal it.
            pidfd = os.pidfd_open(self.process.pid)
            try:
                poller = select.poll()
                poller.register(pidfd, select.POLLIN)
                ready = poller.poll(timeout_seconds() * 1000)
            finally:
                os.close(pidfd)
            with self.changed:
                # Also stop descendants left behind by a crashed worker.
                os.killpg(self.process.pid, signal.SIGKILL)
                code = self.process.wait()
                job.missing_soundtrack = code == NO_SOUNDTRACK and not self.cancel_requested
                stop_render_processes()
                job.timed_out = not ready and not self.cancel_requested
                state = "done" if code == 0 and ready else "failed"
                if state == "done" and not self.cancel_requested:
                    try:
                        job.warnings = json.loads((work / WARNINGS).read_text(encoding="utf-8"))
                    except (OSError, ValueError):
                        state = "failed"
                job.finish("cancelled" if self.cancel_requested else state)
                self.changed.notify_all()
