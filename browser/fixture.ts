import { test as base, expect } from '@playwright/test';
import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { zipSync, strToU8 } from 'fflate';

export { expect };

export const overallLeaderRows = [1788, 1807];

export function wiedergabe(date: string, artist: string, title: string, ms = 60000, id = '') {
  return {
    ts: date + 'T12:00:00Z',
    ms_played: ms,
    master_metadata_album_artist_name: artist,
    master_metadata_track_name: title,
    spotify_track_uri: 'spotify:track:' + id,
  };
}

export function historyZip(history: object[]) {
  return Buffer.from(zipSync({
    'Streaming_History_Audio_test.json': strToU8(JSON.stringify(history)),
  }));
}

export const test = base.extend<{
  folder: string;
  generate: (history: object[], ...args: string[]) => void;
  openView: (file: string) => Promise<void>;
}>({
  folder: async ({}, use) => {
    const folder = mkdtempSync(join(tmpdir(), 'chart-race-'));
    try {
      await use(folder);
    } finally {
      rmSync(folder, { recursive: true, force: true });
    }
  },
  generate: async ({ folder }, use) => {
    const name = process.platform === 'win32' ? 'chart-race.exe' : 'chart-race';
    const exe = join(folder, name);
    copyFileSync(process.env.CHART_RACE ?? join('target', 'debug', name), exe);
    await use((history, command, ...args) => {
      writeFileSync(join(folder, 'history.zip'), historyZip(history));
      execFileSync(exe, [command, 'history.zip', '--out', 'out', ...args], { cwd: folder });
    });
  },
  openView: async ({ folder, page }, use) => {
    const errors: string[] = [];
    page.on('pageerror', error => errors.push(error.message));
    page.on('request', request => {
      if (/^https?:/.test(request.url())) errors.push(request.url());
    });
    await use(async file => {
      await page.goto(pathToFileURL(join(folder, 'out', file)).href);
    });
    expect(errors).toEqual([]);
  },
});

export async function songLabels(page: import('@playwright/test').Page) {
  await page.addInitScript(() => {
    const ctx = CanvasRenderingContext2D.prototype;
    const draw = ctx.fillText;
    const labels: string[] = [];
    Object.assign(window, { labels });
    ctx.fillText = function (...args) {
      if (args[0] === 'TOP 10') labels.length = 0;
      if (this.globalAlpha > 0) labels.push(args[0]);
      draw.apply(this, args);
    };
  });
  return () => page.evaluate(() => (window as Window & typeof globalThis & { labels: string[] }).labels);
}
