import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import type { Page } from '@playwright/test';
import { expect, historyZip, songLabels, wiedergabe } from '../../browser/fixture';
import { test, download, submit } from './jobs';
import { login } from './login';

async function compare(page: Page) {
  await login(page, 'anna');
  await page.getByRole('checkbox', { name: /Song.*7/ }).check();
  await page.getByLabel(/Gesamtfilm/).uncheck();
  await page.getByLabel(/CSV/).check();
  return page.getByRole('button', { name: /Anpassen.*Song.*7 Tage/ });
}

function winnersCsv(files: Record<string, Uint8Array>, days: number) {
  return new TextDecoder().decode(files['songs-' + days + '/winners.csv']);
}

async function leadersByWindow(page: Page, history: object[]) {
  const files = await download(page, await submit(page, historyZip(history)));
  expect(Object.keys(files).sort()).toEqual(['songs-30/winners.csv', 'songs-7/winners.csv']);
  return [winnersCsv(files, 7), winnersCsv(files, 30)];
}

for (const skip of [{ skipped: true }, { reason_end: 'fwdbtn' }]) {
  test('Anzahlwertung zählt 30 Sekunden, überspringt ' + JSON.stringify(skip), async ({ page }) => {
    const settings = await compare(page);
    await settings.click();
    const cap = page.getByRole('spinbutton', { name: /Höchstens/ });
    await cap.fill('5');
    await page.getByRole('combobox', { name: 'Wertung' }).selectOption('plays');
    await expect(cap).toBeHidden();
    await settings.click();
    await expect(page.getByText(/Anzahlwertung · Europe\/Berlin/)).toBeVisible();
    const [sevenDays, thirtyDays] = await leadersByWindow(page, [
      wiedergabe('2024-01-01', 'West', 'Welle', 30000),
      { ...wiedergabe('2024-01-01', 'Ost', 'Flut', 31000), ...skip },
    ]);
    expect(sevenDays).toContain(';West;Welle;');
    expect(sevenDays).not.toContain(';Ost;Flut;');
    expect(thirtyDays).toContain(';Ost;Flut;');
    expect(thirtyDays).not.toContain(';West;Welle;');
  });
}

test('Minutengrenze bleibt im Entwurf und lässt sich einzeln zurücksetzen', async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 800 });
  const settings = await compare(page);
  const other = page.getByRole('button', { name: /Anpassen.*Song.*30 Tage/ });
  await other.click();
  const zone = page.getByRole('combobox', { name: 'Zeitzone' });
  await zone.fill('UTC');
  await settings.click();
  await expect(zone).toHaveValue('Europe/Berlin');
  const cap = page.getByRole('spinbutton');
  await cap.fill('5');
  const choice = page.getByRole('checkbox', { name: /Song.*7/ });
  await choice.uncheck();
  await expect(settings).toBeHidden();
  await choice.check();
  await settings.press('Enter');
  await expect(cap).toHaveValue('5');
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(320);
  const history = [
    wiedergabe('2024-01-01', 'West', 'A', 720000),
    wiedergabe('2024-01-01', 'Ost', 'B', 240000),
    wiedergabe('2024-01-01', 'Ost', 'B', 240000),
  ];
  const [sevenDays, thirtyDays] = await leadersByWindow(page, history);
  expect(sevenDays).toContain(';Ost;B;');
  expect(thirtyDays).toContain(';West;A;');
  await page.getByRole('link', { name: 'Erstellen' }).click();
  if (!await cap.isVisible()) await settings.click();
  await page.getByRole('button', { name: 'Zurücksetzen' }).click();
  await expect(cap).toHaveValue('');
  await other.click();
  await expect(zone).toHaveValue('UTC');
  for (const csv of await leadersByWindow(page, history)) expect(csv).toContain(';West;A;');
  await page.getByRole('link', { name: 'Erstellen' }).click();
  await choice.uncheck();
  const files = await download(page, await submit(page, historyZip(history)));
  expect(Object.keys(files)).toEqual(['songs-30/winners.csv']);
});

test('Erster Fehler öffnet die betroffene Ansicht und verhindert den Upload', async ({ page }) => {
  const settings = await compare(page);
  const other = page.getByRole('button', { name: /Anpassen.*Song.*30 Tage/ });
  await page.getByLabel('Spotify-ZIP').setInputFiles({
    name: 'spotify.zip', mimeType: 'application/zip',
    buffer: historyZip([wiedergabe('2024-01-01', 'West', 'A')]),
  });
  const uploads: string[] = [];
  page.on('request', request => {
    if (request.method() === 'POST') uploads.push(request.url());
  });
  await settings.click();
  const zone = page.getByRole('combobox', { name: 'Zeitzone' });
  await zone.fill('Europe/Atlantis');
  await other.click();
  const cap = page.getByRole('spinbutton');
  const start = page.getByRole('button', { name: /starten/ });
  for (const value of ['0', '1.5', '4294967296']) {
    await cap.fill(value);
    await other.click();
    await start.click();
    await expect(cap).toBeFocused();
    await expect(page.getByText(/1 bis 4.294.967.295/)).toBeVisible();
  }
  await cap.fill('4294967295');
  await start.click();
  await expect(zone).toBeFocused();
  await expect(zone).toHaveValue('Europe/Atlantis');
  await expect(page.getByText(/Unbekannte Zeitzone/)).toBeVisible();
  expect(uploads).toEqual([]);
});

async function offlineCharts(page: Page, folder: string, files: Record<string, Uint8Array>) {
  const labels = await songLabels(page);
  await page.context().setOffline(true);
  return async (days: number, date: string) => {
    const file = join(folder, days + '.html');
    writeFileSync(file, files['songs-' + days + '/Songs.html']);
    await page.goto(pathToFileURL(file).href);
    await expect(page.locator('output')).toHaveText(date);
    return (await labels()).join('|');
  };
}

test('UTC und Berlin zählen dieselbe Wiedergabe in unterschiedlichen Jahren', async ({ page, folder }) => {
  const settings = await compare(page);
  await settings.click();
  await page.getByRole('combobox', { name: 'Zeitzone' }).fill('UTC');
  await page.getByLabel(/HTML/).check();
  const files = await download(page, await submit(page, historyZip([
    { ...wiedergabe('2023-12-31', 'West', 'Welle'), ts: '2023-12-31T23:30:00Z' },
  ])));
  const chart = await offlineCharts(page, folder, files);
  for (const [days, date] of [[7, '2023-12-31'], [30, '2024-01-01']] as const) {
    expect(await chart(days, date)).toContain('#1|1.0 MIN|Welle|West');
    expect(winnersCsv(files, days)).toContain(';West;Welle;');
  }
});

test('Plattformen werden nur bei exakter Übereinstimmung ausgeschlossen', async ({ page, folder }) => {
  const settings = await compare(page);
  await settings.click();
  await page.getByLabel('Plattformen ausschließen').last().fill('web');
  await settings.click();
  await expect(page.getByText(/ohne web$/)).toBeVisible();
  await page.getByLabel(/HTML/).check();
  const files = await download(page, await submit(page, historyZip([
    { ...wiedergabe('2024-01-01', 'West', 'Welle', 360000), platform: 'web' },
    { ...wiedergabe('2024-01-01', 'Ost', 'Flut', 180000), platform: 'web-player' },
  ])));
  const chart = await offlineCharts(page, folder, files);
  const filtered = await chart(7, '2024-01-01');
  expect(filtered).toContain('#1|3.0 MIN|Flut|Ost');
  expect(filtered).not.toContain('Welle');
  expect(await chart(30, '2024-01-01')).toMatch(/#1\|6\.0 MIN\|Welle\|West.*\|Flut\|Ost\|3\.0/);
  expect(winnersCsv(files, 7)).toContain(';Ost;Flut;');
  expect(winnersCsv(files, 7)).not.toContain(';West;Welle;');
  expect(winnersCsv(files, 30)).toContain(';West;Welle;');
  expect(winnersCsv(files, 30)).not.toContain(';Ost;Flut;');
});

test('Alle Artist-Ansichten verwenden ausschließlich unbegrenzte Zeitwertung', async ({ page }) => {
  await login(page, 'anna');
  for (const name of [/Artist-Top-10/, /Balken/, /Linien/]) {
    await page.getByRole('checkbox', { name }).check();
    await page.getByRole('button', { name: new RegExp('Anpassen.*' + name.source) }).click();
    await expect(page.getByRole('combobox', { name: 'Zeitzone' })).toHaveValue('Europe/Berlin');
    await expect(page.getByRole('combobox', { name: 'Wertung' })).toHaveCount(0);
    await expect(page.getByRole('spinbutton')).toHaveCount(0);
  }
});
