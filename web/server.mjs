import { chmodSync, createReadStream, fstatSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createServer, STATUS_CODES } from 'node:http';
import { join } from 'node:path';
import { pipeline } from 'node:stream/promises';
import { Jobs, QuotaExceeded } from './jobs.mjs';
import { parseViews, zones } from './processing.mjs';
import { prepare, UploadError } from './upload.mjs';

const root = '/jobs';
const socket = '/run/charts/web.sock';
const platforms = readFileSync(new URL('./platforms.mjs', import.meta.url), 'utf8');
const template = readFileSync(new URL('./index.html', import.meta.url), 'utf8')
  .replace('{{zones}}', [...zones].map(zone => '<option>' + escape(zone) + '</option>').join(''));

function escape(value) {
  return value.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;')
    .replaceAll('"', '&quot;').replaceAll("'", '&#39;');
}

function send(response, status, message = STATUS_CODES[status], type = 'text/plain') {
  response.writeHead(status, {
    'Content-Type': type + '; charset=utf-8',
    'Content-Length': Buffer.byteLength(message),
  });
  response.end(message);
}

function json(response, data, status = 200) {
  if (!data) return send(response, 404);
  if (status === 202) response.setHeader('Location', data.url);
  send(response, status, JSON.stringify(data), 'application/json');
}

async function handle(jobs, request, response) {
  response.setHeader('Cache-Control', 'no-store');
  const owner = request.headers['remote-user'];
  if (!owner) return send(response, 403);
  const { method, url } = request;
  const match = /^\/jobs\/([0-9a-f]{32})(\/download)?$/.exec(url);
  if (method === 'GET') {
    if (url === '/platforms.mjs') return send(response, 200, platforms, 'text/javascript');
    if (url === '/') return send(response, 200, template.replaceAll('{{user}}', () => escape(owner)), 'text/html');
    if (url === '/jobs') {
      response.setHeader('X-Chart-User', owner);
      return json(response, jobs.personal(owner));
    }
    if (!match) return send(response, 404);
    if (!match[2]) return json(response, jobs.find(owner, match[1]));
    const fd = jobs.download(owner, match[1]);
    if (fd === undefined) return send(response, 404);
    response.writeHead(200, {
      'Content-Type': 'application/zip',
      'Content-Disposition': 'attachment; filename="Charts.zip"',
      'Content-Length': fstatSync(fd).size,
    });
    return pipeline(createReadStream(null, { fd }), response);
  }
  if (method === 'DELETE' && match && !match[2]) return json(response, await jobs.cancel(owner, match[1]));
  if (method !== 'POST' || url.split('?')[0] !== '/charts') return send(response, 404);
  if (request.headers['content-type']?.split(';')[0].trim().toLowerCase() !== 'application/zip') {
    return send(response, 415);
  }
  const query = url.slice('/charts?'.length);
  let selection;
  try {
    const { views, outputs } = parseViews(query);
    selection = { views: views.map(view => view.name), outputs };
    const uploadId = request.headers['x-chart-upload'];
    if (/^[a-f0-9]{8}-[a-f0-9]{4}-4[a-f0-9]{3}-[89ab][a-f0-9]{3}-[a-f0-9]{12}$/.test(uploadId)) {
      selection.uploadId = uploadId;
    }
  } catch (error) {
    return send(response, 400, error.message);
  }
  const job = await jobs.accept(owner, async work => {
    writeFileSync(join(work, 'settings.txt'), query);
    await prepare(request, work);
  }, selection);
  json(response, job, 202);
}

export function start({ now = Date.now, timeoutMs = () => 3_600_000 } = {}) {
  const jobs = new Jobs(root, now, timeoutMs);
  const server = createServer({ requestTimeout: 300_000, connectionsCheckingInterval: 1000 }, (request, response) => {
    handle(jobs, request, response).catch(error => {
      if (response.headersSent) return response.destroy();
      if (error instanceof QuotaExceeded) return send(response, 429, error.message);
      if (error instanceof UploadError) {
        response.setHeader('X-Chart-Rejected', '1');
        if ([400, 413].includes(error.status)) response.setHeader('X-Chart-Error-Field', 'file');
        return send(response, error.status, error.message);
      }
      send(response, 500, 'Die Auswertung ist fehlgeschlagen. Versuche es später erneut.');
    });
  });
  const cleanup = setInterval(() => jobs.expire(), 1000);
  server.on('close', () => clearInterval(cleanup));
  rmSync(socket, { force: true });
  return server.listen(socket, () => chmodSync(socket, 0o660));
}

if (import.meta.main) start();
