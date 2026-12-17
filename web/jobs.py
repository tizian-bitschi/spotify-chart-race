import sys
from dataclasses import dataclass
from datetime import datetime, timezone
from pathlib import Path
from shutil import rmtree
from subprocess import Popen
from threading import Condition, Thread
from uuid import uuid4

from processing import read_phase

ROOT = Path("/jobs")
INPUT_ARCHIVE = "history.zip"


@dataclass
class Job:
    owner: str
    folder: Path
    created: str
    state: str = "waiting"

    @property
    def output(self):
        return self.folder / "Charts.zip"

    def status(self, waiting):
        return dict(url=f"/jobs/{self.folder.name}", created=self.created, state=self.state,
                    phase=read_phase(self.folder / "work") if self.state == "running" else None,
                    position=waiting.index(self) + 1 if self.state == "waiting" else None)


class Jobs:
    def __init__(self):
        ROOT.mkdir(exist_ok=True)
        self.changed = Condition()
        self.jobs = {}
        self.waiting = []
        Thread(target=self.run, daemon=True).start()

    def submit(self, owner, work):
        folder = ROOT / uuid4().hex
        folder.mkdir(mode=0o700)
        work.rename(folder / "work")
        with self.changed:
            job = Job(owner, folder, datetime.now(timezone.utc).isoformat())
            self.jobs[folder.name] = job
            self.waiting.append(job)
            self.changed.notify()
            return job.status(self.waiting)

    def personal(self, owner):
        with self.changed:
            return [job.status(self.waiting) for job in reversed(self.jobs.values()) if job.owner == owner]

    def find(self, owner, key):
        with self.changed:
            job = self.jobs.get(key)
            if job and job.owner == owner:
                return job.status(self.waiting), job.output

    def run(self):
        while True:
            with self.changed:
                self.changed.wait_for(lambda: self.waiting)
                job = self.waiting.pop(0)
                job.state = "running"
            work = job.folder / "work"
            try:
                process = Popen([sys.executable, "processing.py", work / INPUT_ARCHIVE, job.output],
                                start_new_session=True)
                success = process.wait() == 0
            except OSError:
                success = False
            finally:
                rmtree(work, ignore_errors=True)
            with self.changed:
                job.state = "done" if success else "failed"
