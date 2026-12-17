import { test } from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { join } from 'node:path';
import { tmpdir } from 'node:os';
import { Jobs } from '../jobs.mjs';

function setup(t) {
  const root = fs.mkdtempSync(join(tmpdir(), 'jobs-'));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  let time = Date.now();
  const restart = () => new Jobs(root, () => time);
  const queue = restart();
  const work = fs.mkdtempSync(join(root, 'upload-'));
  fs.writeFileSync(join(work, 'private.zip'), '');
  const key = queue.submit('anna', work).url.split('/').pop();
  const folder = join(root, key);
  return { queue, restart, key, folder, advance(ms) { time += ms; } };
}

test('retries saving the completion time without renewing retention', async t => {
  const { queue, restart, key, folder, advance } = setup(t);
  fs.mkdirSync(join(folder, 'job.tmp'));
  const pending = await queue.cancel('anna', key);
  assert.equal(pending.state, 'saving');
  assert.ok(!fs.existsSync(join(folder, 'work')));
  advance(5000);
  queue.expire();
  assert.equal(queue.find('anna', key).state, 'saving');
  fs.rmdirSync(join(folder, 'job.tmp'));
  queue.expire();
  const restored = restart().find('anna', key);
  assert.equal(restored.state, 'cancelled');
  assert.equal(restored.expiresInMs, pending.expiresInMs - 5000);
});

test('restart during a failed save uses acceptance time for expiry', async t => {
  const { queue, restart, key, folder, advance } = setup(t);
  fs.mkdirSync(join(folder, 'job.tmp'));
  advance(5000);
  await queue.cancel('anna', key);
  advance(3595000);
  assert.equal(restart().find('anna', key), undefined);
  assert.ok(!fs.existsSync(folder));
});

test('retries cleanup without logging private paths and cleans remnants on restart', async t => {
  const { queue, restart, key, folder } = setup(t);
  const work = join(folder, 'work');
  const output = join(folder, 'Charts.zip');
  fs.writeFileSync(output, '');
  const log = t.mock.method(console, 'error', () => {});
  const failure = t.mock.method(fs, 'rmSync', path => { throw new Error(path); });
  await queue.cancel('anna', key);
  queue.expire();
  assert.ok(fs.existsSync(join(work, 'private.zip')));
  assert.ok(fs.existsSync(output));
  assert.ok(log.mock.callCount());
  for (const call of log.mock.calls) assert.ok(!call.arguments.join(' ').includes(folder));
  failure.mock.restore();
  queue.expire();
  assert.ok(!fs.existsSync(work));
  assert.ok(!fs.existsSync(output));
  fs.mkdirSync(work);
  restart();
  assert.ok(!fs.existsSync(work));
});
