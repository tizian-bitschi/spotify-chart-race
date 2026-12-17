import { execFileSync } from 'node:child_process';
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { expectLeader } from './leader';
import { expect, historyZip, wiedergabe } from '../../browser/fixture';
import { download, submit, test } from './jobs';
import { login } from './login';

for (const [reason, id] of [['fehlen', 'n'], ['zu kurz sind', 'g']]) {
  test(`MP4-Export scheitert, wenn alle Hörproben ${reason}`, async ({ page }) => {
    await login(page, 'anna');
    const job = await submit(page, historyZip([
      wiedergabe('2024-01-01', 'Nord', 'Schnee', 60000, id.repeat(22)),
      wiedergabe('2024-01-03', 'Nord', 'Schnee', 60000, id.repeat(22)),
    ]));
    const row = page.getByRole('listitem').first();
    await expect(row).toContainText('MP4-Export fehlgeschlagen. Die gesamte Tonspur fehlt.', { timeout: 15000 });
    expect(await page.evaluate(async url => (await fetch(url)).status, job + '/download')).toBe(404);
  });
}

function expectSilence(path: string, time: string) {
  const pcm = execFileSync('ffmpeg', ['-v', 'error', '-ss', time, '-i', path,
    '-t', '0.1', '-ac', '1', '-ar', '24000', '-f', 's16le', '-']);
  expect(pcm.length).toBe(4800);
  expect(pcm.every(byte => byte === 0)).toBe(true);
}

test('Songfilm zeigt Ersatzcover und meldet fehlende sowie zu kurze Hörproben', async ({ page, folder }) => {
  test.setTimeout(300_000);
  await login(page, 'anna');
  const job = await submit(page, historyZip([
    wiedergabe('2024-01-01', '+44', "'=Schnee <b>", 60000, 'n'.repeat(22)),
    wiedergabe('2024-01-03', 'West', 'Welle', 120000, 'a'.repeat(22)),
    wiedergabe('2024-01-05', 'Ost', 'Flut', 180000, 'g'.repeat(22)),
    wiedergabe('2024-01-07', 'Ost', 'Flut', 180000, 'g'.repeat(22)),
  ]));
  const row = page.getByRole('listitem').first();
  await expect(row).toContainText(/Fertig|fehlgeschlagen/, { timeout: 240_000 });
  execFileSync('docker', ['compose', 'restart', 'web']);
  await expect(async () => {
    await page.reload();
    await expect(row).toContainText('Fertig', { timeout: 1500 });
  }).toPass({ timeout: 15000 });
  await expect(row).toContainText("Cover fehlt · +44 – '=Schnee <b>");
  await expect(row).toContainText("Hörprobe fehlt · +44 – '=Schnee <b>");
  await expect(row).toContainText('Hörprobe zu kurz · Ost – Flut');
  await expect(row).not.toContainText('West');
  const path = join(folder, 'film.mp4');
  writeFileSync(path, (await download(page, job))['songs-30/Gesamtfilm.mp4']);
  expectSilence(path, '0.3');
  expectLeader(path, '1.2', '260:520', 'West');
  expectSilence(path, '1.8');
  expectSilence(path, '2.7');
  // The sleeve has a bright record label inside a dark ring.
  const strip = execFileSync('ffmpeg', ['-v', 'error', '-ss', '0.3', '-i', path, '-frames:v', '1',
    '-vf', 'crop=64:4:264:532', '-pix_fmt', 'gray', '-f', 'rawvideo', '-']);
  expect(strip[38]).toBeGreaterThan(115);
  expect(strip[55]).toBeLessThan(55);
});

test('Beide Gesamtwertungen melden eine zu kurze Hörprobe des letzten Spitzenreiters', async ({ page }) => {
  test.setTimeout(300_000);
  await login(page, 'anna');
  await page.locator('[value=songs-30]').uncheck();
  await page.getByLabel(/Balken/).check();
  await page.getByLabel(/Linien/).check();
  await submit(page, historyZip([
    wiedergabe('2024-01-01', 'West', 'Welle', 60000, 'a'.repeat(22)),
    wiedergabe('2024-01-02', 'Ost', 'Flut', 120000, 'g'.repeat(22)),
  ]));
  const row = page.getByRole('listitem').first();
  await expect(row).toContainText('Fertig', { timeout: 240_000 });
  await expect(row.getByText('Hörprobe zu kurz · Ost')).toHaveCount(2);
  await expect(row).not.toContainText('Hörprobe fehlt');
});

test('Artist-Filme nennen alle Spitzenreiter eines stillen Musikeinsatzes', async ({ page }) => {
  test.setTimeout(300_000);
  await login(page, 'anna');
  await page.locator('[value=songs-30]').uncheck();
  await page.getByLabel(/Artist-Top-10/).check();
  await page.getByLabel(/Balken/).check();
  const job = await submit(page, historyZip([
    wiedergabe('2024-01-01', 'West', 'Welle', 60000, 'a'.repeat(22)),
    wiedergabe('2024-01-02', 'Nord', 'Schnee', 120000, 'n'.repeat(22)),
    wiedergabe('2024-01-03', 'Süd', 'Sonne', 180000, 's'.repeat(22)),
  ]));
  const row = page.getByRole('listitem').first();
  await expect(row).toContainText(/Fertig|fehlgeschlagen/, { timeout: 240_000 });
  for (const artist of ['Nord', 'Süd']) {
    await expect(row.getByText('Porträt fehlt · ' + artist)).toHaveCount(2);
    await expect(row.getByText('Hörprobe fehlt · ' + artist)).toHaveCount(2);
  }
  await expect(row).not.toContainText('West');
  expect(Object.keys(await download(page, job))).toHaveLength(2);
});
