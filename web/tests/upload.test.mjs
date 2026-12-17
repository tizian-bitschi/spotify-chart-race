import { test } from 'node:test';
import assert from 'node:assert/strict';
import { Readable } from 'node:stream';
import { mkdtempSync, rmSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { tmpdir } from 'node:os';
import { receive } from '../upload.mjs';

function upload(t, chunks, headers = { 'transfer-encoding': 'chunked' }) {
  const root = mkdtempSync(join(tmpdir(), 'upload-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const request = Readable.from(chunks);
  request.headers = headers;
  const path = join(root, 'raw.zip');
  return receive(request, path).then(() => statSync(path).size);
}

test('rejects a declared oversize before reading and detects an incomplete body', async t => {
  await assert.rejects(upload(t, [], { 'content-length': '95000001' }), { status: 413 });
  await assert.rejects(upload(t, [Buffer.from('abc')], { 'content-length': '4' }), /unvollständig/);
  await assert.rejects(upload(t, [], {}), { status: 411 });
});

test('accepts 95 MB chunked and rejects one additional byte', async t => {
  const chunks = Array(95).fill(Buffer.alloc(1_000_000));
  assert.equal(await upload(t, chunks), 95_000_000);
  await assert.rejects(upload(t, [...chunks, Buffer.alloc(1)]), { status: 413, message: /95 MB/ });
});
