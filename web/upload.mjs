import { execFile } from 'node:child_process';
import { open, unlink } from 'node:fs/promises';
import { promisify } from 'node:util';
import { join } from 'node:path';

const run = promisify(execFile);
const limit = 95_000_000;
const invalid = 'Der Upload ist unvollständig oder ungültig. Bitte erneut versuchen.';
const tooLarge = 'Das ZIP darf höchstens 95 MB groß sein.';

export class UploadError extends Error {
  constructor(message, status = 400) {
    super(message);
    this.status = status;
  }
}

export async function receive(request, path) {
  // Node's HTTP parser rejects conflicting framing and decodes chunked bodies.
  const length = request.headers['content-length'];
  const encoding = request.headers['transfer-encoding'];
  if (encoding && encoding.toLowerCase() !== 'chunked') throw new UploadError(invalid);
  if (!encoding && !/^\d{1,18}$/.test(length)) throw new UploadError(invalid, 411);
  if (Number(length) > limit) throw new UploadError(tooLarge, 413);

  let size = 0;
  const file = await open(path, 'wx', 0o600);
  try {
    // Leave the socket open for the 413 response on early exit.
    for await (const chunk of request.iterator({ destroyOnReturn: false })) {
      size += chunk.length;
      if (size > limit) throw new UploadError(tooLarge, 413);
      await file.writeFile(chunk);
    }
    if (length !== undefined && size !== Number(length)) throw new UploadError(invalid);
  } finally {
    await file.close();
  }
}

export async function prepare(request, work) {
  const raw = join(work, 'raw.zip');
  await receive(request, raw);
  try {
    await run('chart-web', ['validate', raw, join(work, 'history.zip')], { timeout: 120_000 });
  } catch (error) {
    if (error.killed) throw new UploadError('Die ZIP-Prüfung hat zu lange gedauert. Bitte erneut versuchen.', 503);
    if (error.code === 2 || error.code === 3) {
      throw new UploadError(error.stderr.trim(), error.code === 3 ? 413 : 400);
    }
    throw error;
  }
  await unlink(raw);
}
