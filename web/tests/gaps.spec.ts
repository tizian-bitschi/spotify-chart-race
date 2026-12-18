import { execFileSync } from 'node:child_process';
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { expectLeader } from './leader';
import { expect, historyZip, wiedergabe } from '../../browser/fixture';
import { advance, download, submit, chooseFile, goToStep, submitDraft, test } from './jobs';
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

function expectSilence(path: string, start: number, end: number) {
  const pcm = execFileSync('ffmpeg', ['-v', 'error', '-i', path,
    '-ac', '2', '-ar', '48000', '-f', 's16le', '-']);
  const first = Math.round(start * 48000) * 4;
  const last = Math.round(end * 48000) * 4;
  expect(pcm.length).toBeGreaterThanOrEqual(last);
  // Check every sample of both channels. Allow low-level AAC noise at the cut.
  for (let i = first; i < last; i += 2) {
    const peak = Math.abs(pcm.readInt16LE(i));
    const atCut = Math.min(i - first, last - i) < 1024 * 4;
    if (peak > (atCut ? 64 : 0)) throw new Error('Ton bei ' + i / 192000 + ' s mit Amplitude ' + peak);
  }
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
  await page.context().clearCookies();
  await login(page, 'anna');
  await page.getByRole('link', { name: 'Meine Aufträge' }).click();
  const [restored] = await page.evaluate(async () => (await fetch('/jobs')).json());
  expect(restored.warnings).toEqual({
    'songs-30': [
      { kind: 'missingCover', name: "+44 – '=Schnee <b>" },
      { kind: 'missingPreview', name: "+44 – '=Schnee <b>" },
      { kind: 'shortPreview', name: 'Ost – Flut' },
    ],
  });
  const notes = row.getByRole('region', { name: /Song-Top-10 · 30 Tage/ });
  await expect(notes).toContainText('3 Hinweise');
  await notes.getByText('Alle Hinweise anzeigen').click();
  await expect(notes.getByText("Cover fehlt · +44 – '=Schnee <b>. Der Film zeigt eine Ersatzgrafik.")).toBeVisible();
  await expect(notes.getByText("Hörprobe fehlt · +44 – '=Schnee <b>. Der gesamte Musikeinsatz bleibt still.")).toBeVisible();
  await expect(notes.getByText('Hörprobe zu kurz · Ost – Flut. Der gesamte Musikeinsatz bleibt still.')).toBeVisible();
  await expect(row).not.toContainText('West');
  const path = join(folder, 'film.mp4');
  writeFileSync(path, (await download(page, job))['songs-30/Gesamtfilm.mp4']);
  // Seven days span three seconds. West leads on days three and four.
  expectSilence(path, 0, 6 / 7);
  expectLeader(path, '1.2', '260:520', 'West');
  expectSilence(path, 12 / 7, 3);
  // The sleeve has a bright record label inside a dark ring.
  const strip = execFileSync('ffmpeg', ['-v', 'error', '-ss', '0.3', '-i', path, '-frames:v', '1',
    '-vf', 'crop=64:4:264:532', '-pix_fmt', 'gray', '-f', 'rawvideo', '-']);
  expect(strip[38]).toBeGreaterThan(115);
  expect(strip[55]).toBeLessThan(55);
  for (const user of ['ben', 'anna'] as const) {
    if (user === 'anna') advance(3601);
    await page.context().clearCookies();
    await login(page, user);
    await page.getByRole('link', { name: 'Meine Aufträge' }).click();
    await expect(page.getByText('Keine Aufträge vorhanden.')).toBeVisible();
    await expect(notes).toHaveCount(0);
    expect(await page.evaluate(async () => (await fetch('/jobs')).json())).toEqual([]);
  }
});

test('Beide Gesamtwertungen ersetzen das Porträt und lassen die letzte Hörprobe aus', async ({ page, folder }) => {
  test.setTimeout(300_000);
  await login(page, 'anna');
  await chooseFile(page, historyZip([
    wiedergabe('2024-01-01', 'West', 'Welle', 60000, 'a'.repeat(22)),
    wiedergabe('2024-01-02', 'Ost', 'Flut', 120000, 'g'.repeat(22)),
  ]));
  await goToStep(page, 'Charts');
  await page.getByRole('checkbox', { name: /Song.*30 Tage/ }).uncheck();
  await page.getByRole('checkbox', { name: /Balken/ }).check();
  await page.getByRole('checkbox', { name: /Linien/ }).check();
  const job = await submitDraft(page);
  const row = page.getByRole('listitem').first();
  await expect(row).toContainText('Fertig', { timeout: 240_000 });
  await expect(row).not.toContainText('Hörprobe fehlt');
  const files = await download(page, job);
  for (const [view, name, crop] of [
    ['artists-bars', /Balken/, '154:1812'],
    ['artists-lines', /Linien/, '128:1826'],
  ] as const) {
    const notes = row.getByRole('region', { name });
    await expect(notes.getByText('Porträt fehlt · Ost. Der Film zeigt eine Ersatzgrafik.')).toBeVisible();
    await expect(notes.getByText('Hörprobe zu kurz · Ost. Der gesamte Musikeinsatz bleibt still.')).toBeVisible();
    const path = join(folder, view + '.mp4');
    writeFileSync(path, files[view + '/Gesamtfilm.mp4']);
    // One day of West, then Ost for one day plus 67 days of final standings.
    expectSilence(path, 0.06, 4.14);
    const strip = execFileSync('ffmpeg', ['-v', 'error', '-ss', '1', '-i', path, '-frames:v', '1',
      '-vf', 'crop=40:4:' + crop, '-pix_fmt', 'gray', '-f', 'rawvideo', '-']);
    // Record with a dark spindle hole, bright label and dark outer ring.
    expect(strip[1]).toBeLessThan(65);
    expect(strip[10]).toBeGreaterThan(125);
    expect(strip[28]).toBeLessThan(80);
  }
});

test('Artist-Filme nennen alle Spitzenreiter eines stillen Musikeinsatzes', async ({ page }) => {
  test.setTimeout(300_000);
  await login(page, 'anna');
  await chooseFile(page, historyZip([
    wiedergabe('2024-01-01', 'West', 'Welle', 60000, 'a'.repeat(22)),
    wiedergabe('2024-01-02', 'Nord', 'Schnee', 120000, 'n'.repeat(22)),
    wiedergabe('2024-01-03', 'Süd', 'Sonne', 180000, 's'.repeat(22)),
  ]));
  await goToStep(page, 'Charts');
  await page.getByRole('checkbox', { name: /Song.*30 Tage/ }).uncheck();
  await page.getByRole('checkbox', { name: /Artist-Top-10/ }).check();
  await page.getByRole('checkbox', { name: /Balken/ }).check();
  const job = await submitDraft(page);
  const row = page.getByRole('listitem').first();
  await expect(row).toContainText(/Fertig|fehlgeschlagen/, { timeout: 240_000 });
  for (const toggle of await row.getByText('Alle Hinweise anzeigen').all()) await toggle.click();
  for (const artist of ['Nord', 'Süd']) {
    await expect(row.getByText('Porträt fehlt · ' + artist)).toHaveCount(2);
    await expect(row.getByText('Hörprobe fehlt · ' + artist)).toHaveCount(2);
  }
  await expect(row).not.toContainText('West');
  expect(Object.keys(await download(page, job))).toHaveLength(2);
});
