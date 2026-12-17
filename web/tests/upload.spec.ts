import { readFileSync, writeFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';
import { unzipSync, zipSync } from 'fflate';
import { expect, historyZip, songLabels, test, wiedergabe } from '../../browser/fixture';
import { login } from './login';

const smartphone = { width: 360, height: 800 };

for (const [device, viewport] of [
  ['Desktop', { width: 1280, height: 720 }],
  ['Smartphone', smartphone],
] as const) {
  test(`Song-Top-10 offline mit 30 Tagen Zeitwertung auf dem ${device}`, async ({ page, folder }) => {
    await page.setViewportSize(viewport);
    await login(page, 'anna');
    await expect(page.getByLabel('Spotify-ZIP')).toBeVisible();
    const history = [
      wiedergabe('2024-01-01', 'West', 'Welle', 120000),
      wiedergabe('2024-01-02', 'Ost', 'Flut'),
      wiedergabe('2024-01-31', 'Ost', 'Flut', 90000),
    ];
    await page.getByLabel('Spotify-ZIP').setInputFiles({
      name: 'spotify.zip', mimeType: 'application/zip',
      buffer: historyZip(history),
    });
    const download = page.waitForEvent('download');
    await page.getByRole('button', { name: 'Songcharts herunterladen' }).click();
    const files = unzipSync(readFileSync(await (await download).path()));
    expect(Object.keys(files)).toEqual(['Songs.html']);

    writeFileSync(join(folder, 'Songs.html'), files['Songs.html']);
    const labels = await songLabels(page);
    await page.context().setOffline(true);
    await page.goto(pathToFileURL(join(folder, 'Songs.html')).href);
    await expect(page.locator('output')).toHaveText('2024-01-01');
    expect(await labels()).toEqual(expect.arrayContaining(['LAST 30 DAYS', 'Welle', '2.0 MIN']));
    await page.getByRole('slider').fill('1');
    await expect(page.locator('output')).toHaveText('2024-01-02');
    const secondDay = (await labels()).join('|');
    expect(secondDay).toContain('#1|2.0 MIN|Welle|West');
    expect(secondDay).toContain('Flut|Ost|1.0');
    await page.getByRole('slider').press('End');
    await expect(page.locator('output')).toHaveText('2024-01-31');
    expect((await labels()).join('|')).toContain('#1|2.5 MIN|Flut|Ost');
  });
}

test('Ein ungültiges ZIP erklärt den Fehler auf dem Smartphone', async ({ page }) => {
  await page.setViewportSize(smartphone);
  await login(page, 'ben');
  await page.getByLabel('Spotify-ZIP').setInputFiles({
    name: 'defekt.zip', mimeType: 'application/zip', buffer: Buffer.from('kaputt'),
  });
  const button = page.getByRole('button', { name: 'Songcharts herunterladen' });
  await button.click();
  await expect(page.getByRole('status')).toContainText('erweiterten Hörverlauf');
  await expect(button).toBeEnabled();
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(360);
});

test('Nach einem abgewiesenen ZIP gelingt die nächste Auswertung', async ({ page }) => {
  await login(page, 'anna');
  const submit = async (buffer: Buffer) => {
    await page.getByLabel('Spotify-ZIP').setInputFiles({
      name: 'spotify.zip', mimeType: 'application/zip', buffer,
    });
    await page.getByRole('button', { name: 'Songcharts herunterladen' }).click();
  };
  await submit(Buffer.from(zipSync({ 'video.json': new Uint8Array() })));
  await expect(page.getByRole('status')).toContainText('Audio');
  const download = page.waitForEvent('download');
  await submit(historyZip([wiedergabe('2024-01-01', 'West', 'Welle')]));
  expect(Object.keys(unzipSync(readFileSync(await (await download).path())))).toEqual(['Songs.html']);
});
