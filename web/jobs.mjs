import childProcess from 'node:child_process';
import { randomUUID } from 'node:crypto';
import fs from 'node:fs';
import { join } from 'node:path';

const hour = 3_600_000;

export class QuotaExceeded extends Error {}

function remove(path) {
  try {
    fs.rmSync(path, { recursive: true, force: true });
    return true;
  } catch {
    console.error('Cannot remove job files, retrying');
    return false;
  }
}

function readPhase(work) {
  try {
    return fs.readFileSync(join(work, 'phase'), 'utf8');
  } catch {
    return null;
  }
}

class Job {
  constructor(root, key, metadata) {
    this.key = key;
    this.folder = join(root, key);
    this.work = join(this.folder, 'work');
    this.output = join(this.folder, 'Charts.zip');
    this.data = metadata;
    this.cleanupPending = true;
    this.savePending = false;
  }

  save() {
    const temp = join(this.folder, 'job.tmp');
    fs.writeFileSync(temp, JSON.stringify(this.data));
    fs.renameSync(temp, join(this.folder, 'job.json'));
  }

  finish(state, finished) {
    this.data.state = state;
    this.data.finished = finished;
    this.savePending = true;
    this.retry();
  }

  retry() {
    if (this.cleanupPending) {
      const cleaned = remove(this.work);
      const keptOrRemoved = this.data.state === 'done' || remove(this.output);
      this.cleanupPending = !cleaned || !keptOrRemoved;
    }
    if (this.savePending) {
      try {
        this.save();
        this.savePending = false;
      } catch {
        console.error('Cannot persist job status, retrying');
      }
    }
  }

  get expires() {
    return this.data.finished ? Date.parse(this.data.finished) + hour : Infinity;
  }

  visibleTo(owner, now) {
    return owner === this.data.owner && now < this.expires;
  }

  status(waiting, now) {
    const { created, views, outputs, state, finished, timed_out, missing_soundtrack, warnings } = this.data;
    return {
      url: '/jobs/' + this.key, uploadId: this.data.uploadId, created, views, outputs,
      state: this.savePending ? 'saving' : state,
      expiresInMs: finished ? Math.max(0, this.expires - now) : null,
      timedOut: timed_out, missingSoundtrack: missing_soundtrack, warnings,
      phase: state === 'running' ? readPhase(this.work) : null,
      position: state === 'waiting' ? waiting.indexOf(this) + 1 : null,
    };
  }
}

export class Jobs {
  jobs = new Map();
  waiting = [];
  abandoned = new Set();
  uploading = new Set();

  constructor(root, now, timeoutMs = () => hour) {
    this.root = root;
    this.now = now;
    this.timeoutMs = timeoutMs;
    fs.mkdirSync(root, { recursive: true });
    const restored = [];
    for (const key of fs.readdirSync(root)) {
      const folder = join(root, key);
      const metadata = join(folder, 'job.json');
      if (key.startsWith('upload-')) {
        this.abandoned.add(folder);
        continue;
      }
      if (!/^[a-f0-9]{32}$/.test(key)) continue;
      if (!fs.existsSync(metadata)) {
        this.abandoned.add(folder);
        continue;
      }
      const job = new Job(root, key, JSON.parse(fs.readFileSync(metadata, 'utf8')));
      if (!job.data.finished && !fs.existsSync(job.work)) {
        // Cleanup succeeded before the final timestamp reached disk.
        job.finish('failed', job.data.created);
      } else if (job.data.state === 'running') {
        job.finish('failed', new Date(now()).toISOString());
      }
      restored.push(job);
    }
    // Older jobs predate the sequence counter. Keep them first in timestamp order.
    restored.sort((a, b) => (a.data.sequence ?? 0) - (b.data.sequence ?? 0)
      || Date.parse(a.data.created) - Date.parse(b.data.created));
    this.nextSequence = (restored.at(-1)?.data.sequence ?? 0) + 1;
    for (const job of restored) {
      this.jobs.set(job.key, job);
      if (job.data.state === 'waiting') this.waiting.push(job);
    }
    this.expire();
    this.runNext();
  }

  discard(folder) {
    if (!remove(folder)) this.abandoned.add(folder);
  }

  expire() {
    const now = this.now();
    for (const folder of this.abandoned) {
      if (remove(folder)) this.abandoned.delete(folder);
    }
    for (const [key, job] of this.jobs) {
      if (!job.data.finished) continue;
      if (job.expires > now) job.retry();
      else if (remove(job.folder)) this.jobs.delete(key);
    }
  }

  async accept(owner, prepare, selection) {
    this.checkQuota(owner, this.now());
    if (this.uploading.has(owner)) {
      throw new QuotaExceeded('Dein Upload läuft noch oder wird geprüft. Warte auf den Abschluss.');
    }
    if (this.uploading.size >= 2) {
      throw new QuotaExceeded('Es laufen bereits zwei Uploads. Versuche es gleich noch einmal.');
    }
    const work = fs.mkdtempSync(join(this.root, 'upload-'));
    this.uploading.add(owner);
    try {
      await prepare(work);
      return this.submit(owner, work, selection);
    } finally {
      this.uploading.delete(owner);
      this.discard(work);
    }
  }

  checkQuota(owner, now) {
    const personal = [...this.jobs.values()].filter(job => job.data.owner === owner);
    if (personal.some(job => !job.data.finished)) {
      throw new QuotaExceeded('Dein Auftrag wartet noch oder läuft. Warte auf den Abschluss oder brich ihn ab.');
    }
    if (personal.filter(job => Date.parse(job.data.created) > now - hour).length >= 5) {
      throw new QuotaExceeded('Du hast bereits fünf Aufträge in den letzten 60 Minuten gestartet. ' +
        'Versuche es eine Stunde nach dem ersten dieser Aufträge erneut.');
    }
  }

  submit(owner, work, { views, outputs, uploadId } = {}) {
    // Keep quota checking and committing the directory in one event-loop turn.
    const now = this.now();
    this.checkQuota(owner, now);
    const job = new Job(this.root, randomUUID().replaceAll('-', ''), {
      owner, views, outputs, uploadId, sequence: this.nextSequence++, created: new Date(now).toISOString(),
      state: 'waiting', finished: null,
      timed_out: false, missing_soundtrack: false, warnings: {},
    });
    fs.mkdirSync(job.folder, { mode: 0o700 });
    try {
      fs.renameSync(work, job.work);
      job.save();
    } catch (error) {
      this.discard(job.folder);
      throw error;
    }
    this.jobs.set(job.key, job);
    this.waiting.push(job);
    queueMicrotask(() => this.runNext());
    return job.status(this.waiting, now);
  }

  personal(owner) {
    const now = this.now();
    return [...this.jobs.values()].reverse()
      .filter(job => job.visibleTo(owner, now))
      .map(job => job.status(this.waiting, now));
  }

  find(owner, key) {
    const job = this.jobs.get(key);
    const now = this.now();
    if (job?.visibleTo(owner, now)) return job.status(this.waiting, now);
  }

  download(owner, key) {
    if (this.find(owner, key)?.state === 'done') return fs.openSync(this.jobs.get(key).output, 'r');
  }

  async cancel(owner, key) {
    const job = this.jobs.get(key);
    if (!job?.visibleTo(owner, this.now())) return;
    if (job.data.state === 'waiting') {
      this.waiting.splice(this.waiting.indexOf(job), 1);
      job.finish('cancelled', new Date(this.now()).toISOString());
    } else if (job.data.state === 'running') {
      this.running.cancelled = true;
      this.running.process.stdin.end();
      await this.running.closed;
    }
    return job.status(this.waiting, this.now());
  }

  async runNext() {
    if (this.running || !this.waiting.length) return;
    const job = this.waiting.shift();
    job.data.state = 'running';
    let state = 'failed';
    try {
      job.save();
      const timeout = this.timeoutMs();
      const worker = childProcess.spawn('chart-web', ['supervise', job.work, job.output], {
        stdio: ['pipe', 'ignore', 'ignore'],
      });
      // A failed spawn also emits close. Wait for the supervisor before removing files.
      worker.on('error', () => console.error('Cannot start processing'));
      const closed = new Promise(resolve => worker.once('close', resolve));
      this.running = { process: worker, cancelled: false, closed };
      const timer = setTimeout(() => {
        job.data.timed_out = true;
        worker.stdin.end();
      }, timeout);
      const code = await closed;
      clearTimeout(timer);
      if (this.running.cancelled) {
        job.data.timed_out = false;
        state = 'cancelled';
      } else if (!job.data.timed_out) {
        job.data.missing_soundtrack = code === 22;
        if (code === 0) {
          job.data.warnings = JSON.parse(fs.readFileSync(join(job.work, 'warnings.json'), 'utf8'));
          state = 'done';
        }
      }
    } catch {
      console.error('Cannot process job');
    }
    this.running = null;
    job.finish(state, new Date(this.now()).toISOString());
    queueMicrotask(() => this.runNext());
  }
}
