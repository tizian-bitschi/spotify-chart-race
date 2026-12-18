// This file is mounted beside server.mjs only by the synthetic test setup.
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import { createServer } from 'node:http';
import { setTimeout as delay } from 'node:timers/promises';
import { start } from './server.mjs';

function generate(source, ...flags) {
  return execFileSync('ffmpeg', ['-v', 'error', '-f', 'lavfi', '-i', source, ...flags, '-']);
}

const media = createServer(async ({ url }, response) => {
  fs.appendFileSync('/media-requests', url + '\n');
  const key = url.split('/').at(-1);
  if (url.startsWith('/embed/artist/g') || !['a', 'b', 'g'].some(letter => key === letter.repeat(22))) {
    response.writeHead(404).end();
    return;
  }
  const west = key.startsWith('a');
  if (url.startsWith('/embed/')) {
    await delay(600); // Keep media acquisition visible across a status refresh.
    const entity = {
      artists: [{ name: west ? 'West' : 'Ost', uri: 'spotify:artist:' + key }],
      audioPreview: { url: 'https://p.scdn.co/mp3-preview/' + key },
      visualIdentity: { image: [{ url: 'https://i.scdn.co/' + key }] },
    };
    const data = { props: { pageProps: { state: { data: { entity } } } } };
    response.end('<script id="__NEXT_DATA__">' + JSON.stringify(data) + '</script>');
  } else if (url.startsWith('/mp3-preview/')) {
    const duration = key.startsWith('g') ? 0.3 : 12;
    response.end(generate('sine=frequency=' + (west ? 440 : 880) + ':duration=' + duration, '-f', 'mp3'));
  } else {
    response.end(generate('color=' + (west ? 'red' : 'blue') + ':s=300x300', '-frames:v', '1', '-f', 'mjpeg'));
  }
});

media.listen(0, '127.0.0.1', () => {
  process.env.CHART_RACE_SPOTIFY_TEST_PORT = String(media.address().port);
  const offset = '/jobs/clock-offset';
  if (!fs.existsSync(offset)) fs.writeFileSync(offset, '0');
  start({
    now: () => {
      const frozen = fs.statSync('/jobs/clock-frozen', { throwIfNoEntry: false });
      const time = frozen ? Math.trunc(frozen.mtimeMs) : Date.now();
      return time + Number(fs.readFileSync(offset, 'utf8')) * 1000;
    },
    timeoutMs: () => fs.existsSync('/tmp/short-timeout') ? 2000 : 3600_000,
  });
});
