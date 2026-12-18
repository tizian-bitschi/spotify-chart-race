import { zipSync } from 'fflate';
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import type { Page } from '@playwright/test';
import { expect, historyZip, songLabels, wiedergabe } from '../../browser/fixture';
import { test, download, chooseFile, goToStep, submitDraft } from './jobs';
import { login } from './login';

async function compare(page: Page, history: object[] = [wiedergabe('2024-01-01', 'West', 'A')]) {
  await login(page, 'anna');
  await chooseFile(page, historyZip(history));
  await goToStep(page, 'Ausgabe');
  await page.getByRole('button', { name: 'Nur CSV' }).click();
  await goToStep(page, 'Charts');
  await page.getByRole('checkbox', { name: /Song.*7/ }).check();
  return page.getByRole('button', { name: /Anpassen.*Song.*7 Tage/ });
}

function winnersCsv(files: Record<string, Uint8Array>, days: number) {
  return new TextDecoder().decode(files['songs-' + days + '/winners.csv']);
}

async function leadersByWindow(page: Page) {
  const files = await download(page, await submitDraft(page));
  expect(Object.keys(files).sort()).toEqual(['songs-30/winners.csv', 'songs-7/winners.csv']);
  return [winnersCsv(files, 7), winnersCsv(files, 30)];
}

for (const skip of [{ skipped: true }, { reason_end: 'fwdbtn' }]) {
  test('Anzahlwertung zählt 30 Sekunden, überspringt ' + JSON.stringify(skip), async ({ page }) => {
    const settings = await compare(page, [
      wiedergabe('2024-01-01', 'West', 'Welle', 30000),
      { ...wiedergabe('2024-01-01', 'Ost', 'Flut', 31000), ...skip },
    ]);
    await settings.click();
    const cap = page.getByRole('spinbutton', { name: /Höchstens/ });
    await cap.fill('0');
    await page.getByRole('combobox', { name: 'Wertung' }).selectOption('plays');
    await expect(cap).toBeHidden();
    await page.getByRole('button', { name: 'Übernehmen' }).click();
    await expect(settings).toBeFocused();
    await goToStep(page, 'Prüfen');
    await expect(page.getByText(/Anzahlwertung · Europe\/Berlin/)).toBeVisible();
    const [sevenDays, thirtyDays] = await leadersByWindow(page);
    expect(sevenDays).toContain(';West;Welle;');
    expect(sevenDays).not.toContain(';Ost;Flut;');
    expect(thirtyDays).toContain(';Ost;Flut;');
    expect(thirtyDays).not.toContain(';West;Welle;');
  });
}

test('Minutengrenze bleibt im Entwurf und lässt sich einzeln zurücksetzen', async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 800 });
  const history = [
    wiedergabe('2024-01-01', 'West', 'A', 720000),
    wiedergabe('2024-01-01', 'Ost', 'B', 240000),
    wiedergabe('2024-01-01', 'Ost', 'B', 240000),
  ];
  const settings = await compare(page, history);
  const other = page.getByRole('button', { name: /Anpassen.*Song.*30 Tage/ });
  await other.click();
  const zone = page.getByRole('combobox', { name: 'Zeitzone' });
  await zone.fill('UTC');
  await page.getByRole('button', { name: 'Übernehmen' }).click();
  await settings.click();
  await expect(zone).toHaveValue('Europe/Berlin');
  const cap = page.getByRole('spinbutton');
  await cap.fill('5');
  await page.getByRole('button', { name: 'Übernehmen' }).click();
  const choice = page.getByRole('checkbox', { name: /Song.*7/ });
  await choice.uncheck();
  await expect(settings).toBeHidden();
  await choice.check();
  await settings.press('Enter');
  await expect(cap).toHaveValue('5');
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(320);
  await page.getByRole('button', { name: 'Übernehmen' }).click();
  const [sevenDays, thirtyDays] = await leadersByWindow(page);
  expect(sevenDays).toContain(';Ost;B;');
  expect(thirtyDays).toContain(';West;A;');
  await chooseFile(page, historyZip(history));
  await goToStep(page, 'Charts');
  await settings.click();
  await page.getByRole('button', { name: 'Zurücksetzen' }).click();
  await expect(cap).toHaveValue('');
  await page.getByRole('button', { name: 'Übernehmen' }).click();
  await other.click();
  await expect(zone).toHaveValue('UTC');
  await page.getByRole('button', { name: 'Übernehmen' }).click();
  for (const csv of await leadersByWindow(page)) expect(csv).toContain(';West;A;');
  await chooseFile(page, historyZip(history));
  await goToStep(page, 'Charts');
  await choice.uncheck();
  const files = await download(page, await submitDraft(page));
  expect(Object.keys(files)).toEqual(['songs-30/winners.csv']);
});

test('Ungültige Regeln verhindern die Übernahme und den Upload', async ({ page }) => {
  const settings = await compare(page);
  const uploads: string[] = [];
  page.on('request', request => {
    if (request.method() === 'POST') uploads.push(request.url());
  });
  await settings.click();
  const zone = page.getByRole('combobox', { name: 'Zeitzone' });
  await zone.fill('Europe/Atlantis');
  const cap = page.getByRole('spinbutton');
  const apply = page.getByRole('button', { name: 'Übernehmen' });
  for (const value of ['0', '1.5', '4294967296']) {
    await cap.fill(value);
    await apply.click();
    await expect(cap).toBeFocused();
    await expect(page.getByText(/1 bis 4.294.967.295/)).toBeVisible();
  }
  await cap.fill('4294967295');
  await apply.click();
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
  const settings = await compare(page, [
    { ...wiedergabe('2023-12-31', 'West', 'Welle'), ts: '2023-12-31T23:30:00Z' },
  ]);
  await settings.click();
  await page.getByRole('combobox', { name: 'Zeitzone' }).fill('  UTC  ');
  await page.getByRole('button', { name: 'Übernehmen' }).click();
  await goToStep(page, 'Ausgabe');
  await page.getByLabel(/HTML/).check();
  const files = await download(page, await submitDraft(page));
  const chart = await offlineCharts(page, folder, files);
  for (const [days, date] of [[7, '2023-12-31'], [30, '2024-01-01']] as const) {
    expect(await chart(days, date)).toContain('#1|1.0 MIN|Welle|West');
    expect(winnersCsv(files, days)).toContain(';West;Welle;');
  }
});

test('Plattformen werden nur bei exakter Übereinstimmung ausgeschlossen', async ({ page, folder }) => {
  const settings = await compare(page, [
    { ...wiedergabe('2024-01-01', 'West', 'Welle', 360000), platform: 'web' },
    { ...wiedergabe('2024-01-01', 'Ost', 'Flut', 180000), platform: 'web-player' },
  ]);
  await page.getByRole('checkbox', { name: /Artist-Top-10/ }).check();
  await settings.click();
  await page.getByRole('button', { name: 'Plattformen erkennen' }).click();
  const dialog = page.getByRole('dialog');
  await expect(dialog.getByRole('checkbox', { name: 'web-player' })).toBeVisible();
  await expect(dialog.getByLabel('Plattformen ausschließen')).toBeHidden();
  await expect(dialog.getByText(/Gib pro Zeile/)).toBeHidden();
  await dialog.getByRole('checkbox', { name: 'web', exact: true }).check();
  await dialog.getByRole('combobox', { name: 'Zeitzone' }).fill(' UTC ');
  await page.getByRole('button', { name: 'Übernehmen' }).click();
  await goToStep(page, 'Ausgabe');
  await page.getByLabel(/HTML/).check();
  await goToStep(page, 'Charts');
  await page.getByRole('link', { name: 'Meine Aufträge' }).click();
  await page.getByRole('link', { name: /Zurück zum Entwurf/ }).click();
  await expect(page.getByRole('checkbox', { name: /Artist-Top-10/ })).toBeChecked();
  await goToStep(page, 'Prüfen');
  const summary = page.getByRole('region', { name: 'Zusammenfassung' });
  await expect(summary.getByRole('group', { name: 'Songs · 7 Tage' })).toContainText('UTC · ohne web');
  await expect(summary.getByRole('group', { name: 'Songs · 30 Tage' })).toContainText('alle Plattformen');
  await expect(summary.getByRole('group', { name: 'Artists · 30 Tage' })).toContainText('Europe/Berlin · alle Plattformen');
  const files = await download(page, await submitDraft(page));
  const artists = new TextDecoder().decode(files['artists-30/Top-10.csv']);
  expect(artists.trim().split(/\r?\n/).slice(1)).toEqual(['1;West;6,00;1;1', '2;Ost;3,00;1;1']);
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
  await chooseFile(page, historyZip([wiedergabe('2024-01-01', 'West', 'A')]));
  await goToStep(page, 'Charts');
  for (const name of [/Artist-Top-10/, /Balken/, /Linien/]) {
    await page.getByRole('checkbox', { name }).check();
    await page.getByRole('button', { name: new RegExp('Anpassen.*' + name.source) }).click();
    await expect(page.getByRole('combobox', { name: 'Zeitzone' })).toHaveValue('Europe/Berlin');
    await expect(page.getByRole('combobox', { name: 'Wertung' })).toHaveCount(0);
    await expect(page.getByRole('spinbutton')).toHaveCount(0);
    await page.getByRole('button', { name: 'Übernehmen' }).click();
  }
});

test('Abbrechen und Escape verwerfen Änderungen und geben den Fokus zurück', async ({ page }) => {
  await login(page, 'anna');
  await chooseFile(page, historyZip([wiedergabe('2024-01-01', 'West', 'A')]));
  await goToStep(page, 'Charts');
  const settings = page.getByRole('button', { name: /Anpassen.*Song.*30 Tage/ });
  const dialog = page.getByRole('dialog', { name: /Song.*30 Tage/ });
  const zone = dialog.getByRole('combobox', { name: 'Zeitzone' });
  for (const escape of [true, false]) {
    await settings.press('Enter');
    await expect(dialog).toBeVisible();
    await expect(zone).toHaveValue('Europe/Berlin');
    await zone.fill('UTC');
    if (escape) await zone.press('Escape');
    else await dialog.getByRole('button', { name: 'Abbrechen' }).click();
    await expect(settings).toBeFocused();
  }
  await settings.click();
  await expect(zone).toHaveValue('Europe/Berlin');
});

test('Leere Erkennung erlaubt manuelle Ausschlüsse bis zum Dateiwechsel', async ({ page }) => {
  const settings = await compare(page, [{ platform: '' }]);
  const manual = page.getByLabel('Plattformen ausschließen');
  await settings.click();
  await expect(manual).toBeHidden();
  await page.getByRole('button', { name: 'Plattformen erkennen' }).click();
  await expect(page.getByText(/Keine Plattformen erkannt/)).toBeVisible();
  await manual.fill('Desktop');
  await page.getByRole('button', { name: 'Übernehmen' }).click();
  await settings.click();
  await expect(manual).toHaveValue('Desktop');
  await page.keyboard.press('Escape');
  await chooseFile(page, historyZip([{ platform: 'Web' }]));
  await expect(page.getByText(/Plattformausschlüsse zurückgesetzt/)).toBeVisible();
  await goToStep(page, 'Charts');
  await settings.click();
  await expect(manual).toBeHidden();
  await page.getByRole('button', { name: 'Plattformen erkennen' }).click();
  await expect(page.getByRole('dialog').getByRole('checkbox', { name: 'Web' })).toBeVisible();
  await expect(manual).toBeHidden();
});

test('Nach erfolgreichem zweiten Versuch gelten nur sichtbare Häkchen', async ({ page }) => {
  const settings = await compare(page, [{ platform: 'Web' }]);
  const detect = page.getByRole('button', { name: 'Plattformen erkennen' });
  const manual = page.getByLabel('Plattformen ausschließen');
  await page.route('**/platforms.mjs', route => route.abort(), { times: 1 });
  await settings.click();
  await detect.click();
  await manual.fill('Desktop\nWeb');
  await detect.click();
  await expect(page.getByRole('checkbox', { name: 'Web', exact: true })).toBeChecked();
  await expect(manual).toBeHidden();
  await page.getByRole('button', { name: 'Übernehmen' }).click();
  await goToStep(page, 'Prüfen');
  const summary = page.getByRole('region', { name: 'Zusammenfassung' });
  await expect(summary).toContainText('ohne Web');
  await expect(summary).not.toContainText('Desktop');
});

test('Dateiwechsel verwirft laufende Erkennung, manuelle Eingabe bleibt nach Fehler möglich', async ({ page }) => {
  const settings = await compare(page, [{ platform: 'alt' }]);
  const detect = page.getByRole('button', { name: 'Plattformen erkennen' });
  const manual = page.getByLabel('Plattformen ausschließen');
  const apply = page.getByRole('button', { name: 'Übernehmen' });
  let release!: () => void;
  const delayed = new Promise<void>(resolve => { release = resolve; });
  await page.route('**/platforms.mjs', async route => {
    await delayed;
    await route.continue();
  }, { times: 1 });
  await settings.click();
  await page.getByLabel('Zeitzone').fill('UTC');
  await detect.click();
  await expect(page.getByText(/lokal ermittelt/)).toBeVisible({ timeout: 400 });
  await expect(manual).toBeHidden();
  await apply.click();
  await chooseFile(page, Buffer.from('ungültig'));
  release();
  await goToStep(page, 'Charts');
  await settings.click();
  await expect(manual).toBeHidden();
  await expect(page.getByLabel('Zeitzone')).toHaveValue('UTC');
  await detect.click();
  await expect(page.getByText(/Keine Plattformen erkannt/)).toBeVisible();
  await expect(manual).toHaveValue('');
  await expect(page.getByText(/Gib pro Zeile/)).toBeVisible();
  await expect(page.getByRole('checkbox', { name: 'alt', exact: true })).toHaveCount(0);
  await manual.fill('Desktop');
  await apply.click();
  await goToStep(page, 'Prüfen');
  await expect(page.getByText(/UTC · ohne Desktop/)).toBeVisible();
  await goToStep(page, 'Hörverlauf');
  await expect(page.getByText(/Alle Plattformen zählen wieder/)).toBeHidden();
});

test('Nur Audiohistorien liefern eindeutige Plattformen mit unveränderter Schreibweise', async ({ page }) => {
  await login(page, 'anna');
  await chooseFile(page, Buffer.from(zipSync({
    'Spotify/Streaming_History_Audio_0.json': [Buffer.from('[{"platform":"Web"}]'), { level: 0 }],
    'Spotify/Streaming_History_Audio_1.json': Buffer.from('[{"platform":"Web"},{"platform":" web "}]'),
    'Spotify/Streaming_History_Video_0.json': Buffer.from('[{"platform":"Video"}]'),
    'Spotify/Account.json': Buffer.from('ungültig'),
  })));
  await goToStep(page, 'Charts');
  await page.getByRole('button', { name: /Anpassen.*Song/ }).click();
  await page.getByRole('button', { name: 'Plattformen erkennen' }).click();
  const dialog = page.getByRole('dialog');
  await expect(dialog.getByRole('checkbox')).toHaveCount(2);
  await dialog.getByRole('checkbox', { name: 'web', exact: true }).check();
  await expect(dialog.getByLabel('Plattformen ausschließen')).toBeHidden();
  await dialog.getByRole('button', { name: 'Übernehmen' }).click();
  await page.getByRole('button', { name: /Anpassen.*Song/ }).click();
  await expect(dialog.getByRole('checkbox', { name: 'web', exact: true })).toBeChecked();
  await expect(dialog.getByRole('checkbox', { name: 'Web', exact: true })).not.toBeChecked();
  await dialog.getByRole('button', { name: 'Zurücksetzen' }).click();
  await expect(dialog.getByRole('checkbox', { checked: true })).toHaveCount(0);
});
