import { test } from 'node:test';
import assert from 'node:assert/strict';
import childProcess from 'node:child_process';
import { EventEmitter } from 'node:events';
import fs from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { setImmediate } from 'node:timers/promises';
import { Jobs, QuotaExceeded } from '../jobs.mjs';

function setup(t, timeoutMs) {
  const root = fs.mkdtempSync(join(tmpdir(), 'queue-'));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const workers = [];
  t.mock.method(childProcess, 'spawn', (name, [command, work, output]) => {
    const worker = new EventEmitter();
    worker.stdin = { end: t.mock.fn() };
    workers.push({ name, command, work, output, worker });
    return worker;
  });
  const queue = new Jobs(root, Date.now, timeoutMs);
  const submit = owner => queue.submit(owner, fs.mkdtempSync(join(root, 'upload-'))).url.split('/').pop();
  return { root, workers, queue, submit };
}

test('equal timestamps preserve FIFO across restarts regardless of directory order', async t => {
  t.mock.timers.enable({ apis: ['Date', 'setTimeout'], now: 1000 });
  const { root, submit } = setup(t);
  const first = submit('anna');
  const second = submit('ben');
  const third = submit('carla');
  await setImmediate();

  const entries = [third, second, first];
  t.mock.method(fs, 'readdirSync', () => [...entries]);
  const restarted = new Jobs(root, Date.now);
  assert.equal(restarted.find('ben', second).state, 'running');
  assert.equal(restarted.find('carla', third).position, 1);
  const fourth = await restarted.accept('dan', async () => {});
  assert.equal(fourth.created, restarted.find('carla', third).created);
  entries.unshift(fourth.url.split('/').pop());

  const restored = new Jobs(root, Date.now);
  assert.equal(restored.find('carla', third).state, 'running');
  assert.equal(restored.personal('dan')[0].position, 1);
});

test('only two accounts can upload at once and failed uploads release both limits', async t => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const { queue } = setup(t);
  const pending = Promise.withResolvers();
  const anna = queue.accept('anna', () => pending.promise);
  await assert.rejects(queue.accept('anna', assert.fail), /Dein Upload/);
  const ben = queue.accept('ben', () => pending.promise);
  await assert.rejects(queue.accept('carla', assert.fail), /zwei Uploads/);
  pending.reject(new Error('aborted'));
  await Promise.all([anna, ben].map(p => assert.rejects(p, /aborted/)));
  await queue.accept('anna', async () => {});
  await assert.rejects(queue.accept('anna', assert.fail), /Dein Auftrag/);
  await queue.accept('carla', async () => {});
});

test('cancellation waits for supervisor exit before cleanup and the next job', async t => {
  const { queue, submit, workers } = setup(t);
  const first = submit('anna');
  assert.throws(() => submit('anna'), QuotaExceeded);
  const next = submit('ben');
  await setImmediate();
  assert.equal(workers.length, 1);
  assert.equal(queue.find('ben', next).position, 1);
  assert.equal(await queue.cancel('ben', first), undefined);
  const { worker, work, name, command } = workers[0];
  assert.equal(name, 'chart-web');
  assert.equal(command, 'supervise');
  const cancelled = queue.cancel('anna', first);
  assert.equal(worker.stdin.end.mock.callCount(), 1);
  assert.ok(fs.existsSync(work));
  worker.emit('close', 0);
  assert.equal((await cancelled).state, 'cancelled');
  assert.ok(!fs.existsSync(work));

  const second = workers[1];
  fs.writeFileSync(join(second.work, 'warnings.json'), '{"songs-7":["West"]}');
  fs.writeFileSync(second.output, 'ZIP');
  second.worker.emit('close', 0);
  await setImmediate();
  assert.deepEqual(queue.find('ben', next).warnings, { 'songs-7': ['West'] });
  assert.equal(queue.download('anna', next), undefined);
  const fd = queue.download('ben', next);
  assert.equal(fs.readFileSync(fd, 'utf8'), 'ZIP');
  fs.closeSync(fd);
});

test('timeout stops the supervisor and discards partial output', async t => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const { queue, submit, workers } = setup(t, () => 1000);
  const key = submit('anna');
  await setImmediate();
  const { worker, output } = workers[0];
  fs.writeFileSync(output, '');
  t.mock.timers.tick(1000);
  assert.equal(worker.stdin.end.mock.callCount(), 1);
  worker.emit('close', 0);
  await setImmediate();
  assert.equal(queue.find('anna', key).timedOut, true);
  assert.equal(queue.find('anna', key).state, 'failed');
  assert.ok(!fs.existsSync(output));
});

test('only the owner sees selected views and outputs until expiry, including after restart', async t => {
  t.mock.timers.enable({ apis: ['Date', 'setTimeout'], now: 1000 });
  const { root, workers, queue } = setup(t);
  const selection = { views: ['songs-7', 'artists-lines'], outputs: ['html', 'csv'] };
  const accepted = await queue.accept('anna', async () => {}, selection);
  assert.deepEqual(queue.personal('anna')[0].views, selection.views);
  await setImmediate();
  const { work, worker } = workers[0];
  fs.writeFileSync(join(work, 'warnings.json'), '{}');
  worker.emit('close', 0);
  await setImmediate();
  assert.ok(!fs.existsSync(work));

  const restored = new Jobs(root, Date.now);
  const [job] = restored.personal('anna');
  assert.equal(job.state, 'done');
  assert.equal(job.created, accepted.created);
  assert.deepEqual(job.views, selection.views);
  assert.deepEqual(job.outputs, selection.outputs);
  assert.deepEqual(restored.personal('ben'), []);
  t.mock.timers.tick(3_600_000);
  assert.deepEqual(restored.personal('anna'), []);
});
