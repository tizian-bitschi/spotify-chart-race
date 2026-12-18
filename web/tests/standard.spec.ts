import { unzipSync, zipSync } from 'fflate';
import { readFileSync, truncateSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, historyZip, wiedergabe } from '../../browser/fixture';
import { layouts } from './acceptance';
import { download, submit, test, upload } from './jobs';
import { expectYearChangeFilm, yearChangeHistory } from './leader';
import { login } from './login';
import { web } from './web';

for (const [device, viewport] of Object.entries(layouts)) {
  test(device + ' · Standardfilm per Tastatur und Download nach erneuter Anmeldung', async ({ browser, page, folder }) => {
    test.setTimeout(300_000);
    web('test -f /app/media.mjs');
    await page.setViewportSize(viewport);
    await login(page, 'anna');
    const create = page.getByRole('link', { name: 'Erstellen' });
    const jobs = page.getByRole('link', { name: 'Meine Aufträge' });
    const picker = page.getByLabel('Spotify-ZIP');
    const start = page.getByRole('button', { name: /starten/ });
    if (device === 'Desktop') {
      for (const action of [create, jobs, picker, start]) await expect(action).toBeInViewport({ ratio: 1 });
    }
    await expect(page.getByRole('checkbox', { checked: true })).toHaveCount(2);
    await expect(page.getByRole('checkbox', { name: /Song.*30/ })).toBeChecked();
    await expect(page.getByLabel(/Gesamtfilm/)).toBeChecked();
    await expect(page.getByRole('region', { name: 'Zusammenfassung' })).toContainText('Zeitwertung');
    await expect(page.getByText(/Streaming_History_Audio/)).toContainText('95 MB');
    await expect(page.getByText(/Server.*Hörproben/)).toBeVisible();
    await expect(page.getByText(/eine Stunde/).first()).toBeVisible();

    const uploads: string[] = [];
    page.on('request', r => { if (r.method() === 'POST') uploads.push(r.url()); });
    await create.press('Enter');
    await page.keyboard.press('Tab');
    await expect(picker).toBeFocused();
    const dialog = page.waitForEvent('filechooser');
    await page.keyboard.press('Enter');
    const buffer = historyZip(yearChangeHistory);
    await (await dialog).setFiles({ name: 'musik.zip', mimeType: 'application/zip', buffer });
    await expect(page.getByText('musik.zip · ' + buffer.length + ' Byte')).toBeVisible({ timeout: 400 });
    await expect(page.getByText('Datei ändern')).toBeVisible();
    for (let i = 0; i < 20 && !await start.evaluate(el => el === document.activeElement); i++)
      await page.keyboard.press('Tab');
    await expect(start).toBeFocused();
    expect(uploads).toEqual([]);
    const accepted = page.waitForResponse(r => r.status() === 202);
    await page.keyboard.press('Enter');
    const order = page.getByRole('listitem');
    await expect(order.getByRole('heading')).toBeFocused();
    await expect(order).toContainText('Auftrag angenommen. Du kannst die Seite schließen.');
    await expect(order).toContainText('Ab Abschluss hast du eine Stunde Zeit');
    const job = (await accepted).headers().location;
    expect(uploads).toHaveLength(1);
    await page.close();

    const again = await browser.newPage({ viewport });
    await login(again, 'anna');
    await again.getByRole('link', { name: 'Meine Aufträge' }).press('Enter');
    const row = again.getByRole('listitem');
    await expect(row.getByRole('heading')).toHaveText('Song-Top-10 · 30 Tage · MP4-Gesamtfilm');
    const link = row.getByRole('link', { name: 'ZIP herunterladen' });
    await expect(link).toBeVisible({ timeout: 240_000 });
    await expect(link).toHaveAttribute('href', job + '/download');
    await again.keyboard.press('Tab');
    await expect(link).toBeFocused();
    const result = again.waitForEvent('download');
    await again.keyboard.press('Enter');
    const files = unzipSync(readFileSync(await (await result).path()));
    await again.close();
    expect(Object.keys(files)).toEqual(['songs-30/Gesamtfilm.mp4']);
    const path = join(folder, 'Gesamtfilm.mp4');
    writeFileSync(path, files['songs-30/Gesamtfilm.mp4']);
    expectYearChangeFilm(path, 'Gesamtfilm');
  });
}

test('Zu große ZIP lokal ablehnen, fehlenden Audio-Hörverlauf korrigieren', async ({ page, folder }) => {
  await login(page, 'anna');
  const settings = page.getByRole('button', { name: /Anpassen.*Song.*30 Tage/ });
  await settings.click();
  const ranking = page.getByRole('combobox', { name: 'Wertung' });
  await ranking.selectOption('plays');
  await settings.click();
  const posts: string[] = [];
  page.on('request', r => { if (r.method() === 'POST') posts.push(r.url()); });
  const path = join(folder, 'gross.zip');
  writeFileSync(path, '');
  truncateSync(path, 95_000_001);
  const picker = page.getByLabel('Spotify-ZIP');
  await picker.setInputFiles(path);
  await expect(page.getByRole('status')).toContainText('95 MB', { timeout: 400 });
  await expect(page.getByRole('button', { name: /starten/ })).toBeDisabled();
  expect(posts).toEqual([]);

  const response = await upload(page, Buffer.from(zipSync({ 'video.json': new Uint8Array() })));
  expect(response.status()).toBe(400);
  await expect(picker).toBeFocused();
  await expect(picker).toHaveAttribute('aria-invalid', 'true');
  await expect(page.getByRole('status')).toContainText('Audio');
  await expect(page.getByRole('listitem')).toHaveCount(0);
  await page.getByLabel(/Gesamtfilm/).uncheck();
  await page.getByLabel(/CSV/).check();
  await expect(picker).toHaveAttribute('aria-invalid', 'true');
  await expect(picker).toHaveAccessibleDescription(/Audio/);
  await settings.click();
  await expect(ranking).toHaveValue('plays');
  await settings.click();
  const job = await submit(page, historyZip([
    wiedergabe('2024-01-01', 'West', 'Welle', 30000),
    { ...wiedergabe('2024-01-01', 'Ost', 'Flut', 31000), skipped: true },
  ]));
  const files = await download(page, job);
  expect(Object.keys(files)).toEqual(['songs-30/winners.csv']);
  const leaders = new TextDecoder().decode(files['songs-30/winners.csv']);
  expect(leaders).toContain(';West;Welle;');
  expect(leaders).not.toContain(';Ost;Flut;');
  await expect(page.getByRole('listitem')).toHaveCount(1);
  expect(posts).toHaveLength(2);
});

test('Entpackte Datei über 500 MB führt zurück zur Dateiauswahl', async ({ page }) => {
  await login(page, 'anna');
  await page.route('**/charts?*', route => route.fulfill({
    status: 413, contentType: 'text/plain', headers: { 'X-Chart-Error-Field': 'file' },
    body: 'Entpackt sind höchstens 500 MB erlaubt.',
  }));
  await upload(page, historyZip(yearChangeHistory));
  const picker = page.getByLabel('Spotify-ZIP');
  await expect(picker).toBeFocused();
  await expect(picker).toHaveAccessibleDescription(/500 MB/);
  await expect(picker).toHaveAttribute('aria-invalid', 'true');
});

test('Aktionen bleiben bei 320 CSS-Pixeln und 200 % Zoom erreichbar', async ({ browser, page }) => {
  // 1280 × 720 bei 200 % Browserzoom entspricht 640 × 360 CSS-Pixeln mit doppelt so vielen Gerätepixeln.
  const zoom = await browser.newPage({ viewport: { width: 640, height: 360 }, deviceScaleFactor: 2 });
  await page.setViewportSize({ width: 320, height: 800 });
  for (const screen of [page, zoom]) {
    await login(screen, 'anna');
    await screen.getByLabel('Spotify-ZIP').setInputFiles({
      name: 'ausfuehrlicher-spotify-export-mit-erweitertem-hoerverlauf.zip',
      buffer: historyZip(yearChangeHistory), mimeType: 'application/zip',
    });
    await screen.getByRole('checkbox', { name: /Song.*7/ }).check();
    await screen.getByLabel(/Jahresfilme/).check();
    for (const action of [screen.getByRole('link', { name: 'Erstellen' }), screen.getByLabel('Spotify-ZIP'),
      screen.getByRole('button', { name: /starten/ }), screen.getByRole('link', { name: 'Meine Aufträge' })]) {
      await action.scrollIntoViewIfNeeded();
      await expect(action).toBeInViewport({ ratio: 1 });
    }
    expect(await screen.evaluate(() => document.documentElement.scrollWidth)).toBe(screen.viewportSize()!.width);
  }
  await zoom.close();
});
