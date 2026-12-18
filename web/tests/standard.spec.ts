import { unzipSync, zipSync } from 'fflate';
import { readFileSync, truncateSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, historyZip, wiedergabe } from '../../browser/fixture';
import { layouts } from './acceptance';
import { chooseFile, goToStep, download, submitDraft, test, upload } from './jobs';
import { expectYearChangeFilm, yearChangeHistory } from './leader';
import { login } from './login';
import { web } from './web';

for (const [device, viewport] of Object.entries(layouts)) {
  test(device + ' · Standardfilm per Tastatur und Download nach erneuter Anmeldung', async ({ browser, page, folder }) => {
    test.setTimeout(300_000);
    web('test -f /app/media.mjs');
    await page.setViewportSize(viewport);
    await login(page, 'anna');
    const jobs = page.getByRole('link', { name: 'Meine Aufträge' });
    const picker = page.getByLabel('Spotify-ZIP');
    const start = page.getByRole('button', { name: /Film starten/ });
    await expect(page.getByRole('button', { name: 'Prüfen' })).toBeDisabled();
    await expect(start).toBeHidden();
    await expect(page.getByText(/Erweiterter Hörverlauf/)).toContainText('95 MB');
    await expect(jobs).toBeInViewport();
    await expect(picker).toBeInViewport();

    const uploads: string[] = [];
    page.on('request', r => { if (r.method() === 'POST') uploads.push(r.url()); });
    await page.getByRole('button', { name: 'Hörverlauf' }).press('Enter');
    await page.keyboard.press('Tab');
    await expect(picker).toBeFocused();
    const dialog = page.waitForEvent('filechooser');
    await page.keyboard.press('Enter');
    const buffer = historyZip(yearChangeHistory);
    await (await dialog).setFiles({ name: 'musik.zip', mimeType: 'application/zip', buffer });
    await expect(page.getByText('musik.zip · ' + buffer.length + ' Byte').filter({ visible: true })).toBeVisible({ timeout: 400 });
    await expect(page.getByText('Datei ändern')).toBeVisible();
    for (const [action, title] of [
      ['Weiter zu den Charts', 'Welche Charts?'],
      ['Weiter zur Ausgabe', 'Was möchtest du mitnehmen?'],
      ['Auswahl prüfen', 'Alles bereit?'],
    ]) {
      const next = page.getByRole('button', { name: action });
      for (let i = 0; i < 20 && !await next.evaluate(el => el === document.activeElement); i++)
        await page.keyboard.press('Tab');
      await expect(next).toBeFocused();
      await page.keyboard.press('Enter');
      await expect(page.getByRole('heading', { name: title })).toBeFocused();
      if (title === 'Welche Charts?') await expect(page.getByRole('checkbox', { name: /Song.*30/ })).toBeChecked();
      if (title.startsWith('Was')) await expect(page.getByLabel(/Gesamtfilm/)).toBeChecked();
      if (title !== 'Alles bereit?') await expect(page.getByRole('checkbox', { checked: true })).toHaveCount(1);
    }
    await expect(page.getByRole('region', { name: 'Zusammenfassung' })).toContainText('Zeitwertung');
    await expect(page.getByText(/Server.*Hörproben/)).toBeVisible();
    await expect(page.getByText(/eine Stunde/).first()).toBeVisible();
    expect(web('cat /media-requests')).toBe('');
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
  await chooseFile(page, historyZip(yearChangeHistory));
  await goToStep(page, 'Charts');
  const settings = page.getByRole('button', { name: /Anpassen.*Song.*30 Tage/ });
  await settings.click();
  const ranking = page.getByRole('combobox', { name: 'Wertung' });
  await ranking.selectOption('plays');
  await page.getByRole('button', { name: 'Übernehmen' }).click();
  await goToStep(page, 'Hörverlauf');
  const posts: string[] = [];
  page.on('request', r => { if (r.method() === 'POST') posts.push(r.url()); });
  const path = join(folder, 'gross.zip');
  writeFileSync(path, '');
  truncateSync(path, 95_000_001);
  const picker = page.getByLabel('Spotify-ZIP');
  await picker.setInputFiles(path);
  await expect(page.getByRole('alert')).toContainText('95 MB', { timeout: 400 });
  await expect(page.getByRole('button', { name: 'Charts', exact: true })).toBeDisabled();
  expect(posts).toEqual([]);

  const response = await upload(page, Buffer.from(zipSync({ 'video.json': new Uint8Array() })));
  expect(response.status()).toBe(400);
  await expect(picker).toBeFocused();
  await expect(picker).toHaveAttribute('aria-invalid', 'true');
  await expect(page.getByRole('alert')).toContainText('Audio');

  await expect(page.getByRole('button', { name: 'Charts', exact: true })).toBeDisabled();
  await expect(page.getByRole('button', { name: 'Prüfen', exact: true })).toBeDisabled();
  await expect(picker).toHaveAttribute('aria-invalid', 'true');
  await expect(picker).toHaveAccessibleDescription(/Audio/);
  await page.getByRole('link', { name: 'Meine Aufträge' }).click();
  await expect(page.getByRole('listitem')).toHaveCount(0);
  await chooseFile(page, historyZip([
    wiedergabe('2024-01-01', 'West', 'Welle', 30000),
    { ...wiedergabe('2024-01-01', 'Ost', 'Flut', 31000), skipped: true },
  ]));
  await goToStep(page, 'Charts');
  await settings.click();
  await expect(ranking).toHaveValue('plays');
  await page.getByRole('button', { name: 'Übernehmen' }).click();
  await goToStep(page, 'Ausgabe');
  await page.getByLabel(/Gesamtfilm/).uncheck();
  await page.getByLabel(/CSV/).check();
  const job = await submitDraft(page);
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

test('Entwurf und Fokus bleiben beim Wechsel zu den Aufträgen erhalten', async ({ page }) => {
  await login(page, 'anna');
  await chooseFile(page, historyZip(yearChangeHistory));
  await goToStep(page, 'Charts');
  const week = page.getByRole('checkbox', { name: /Song.*7/ });
  await week.check();
  await page.getByRole('button', { name: /Weiter zur Ausgabe/ }).click();
  await page.getByLabel(/Jahresfilme/).check();
  await page.getByRole('link', { name: 'Meine Aufträge' }).click();
  await expect(page.getByRole('heading', { name: 'Meine Aufträge' })).toBeFocused();
  await expect(page.getByRole('navigation', { name: 'Schritte' })).toBeHidden();
  await page.getByRole('link', { name: /Zurück zum Entwurf/ }).click();
  await expect(page.getByRole('heading', { name: 'Was möchtest du mitnehmen?' })).toBeFocused();
  await expect(page.getByLabel(/Jahresfilme/)).toBeChecked();
  await page.getByRole('button', { name: /← Zurück/ }).click();
  await expect(week).toBeChecked();
  await goToStep(page, 'Hörverlauf');
  await expect(page.getByText(/spotify.zip ·/).filter({ visible: true })).toBeVisible();
  await goToStep(page, 'Ausgabe');
  await expect(page.getByLabel(/Jahresfilme/)).toBeChecked();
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
    await goToStep(screen, 'Charts');
    await screen.getByRole('checkbox', { name: /Song.*7/ }).check();
    await goToStep(screen, 'Ausgabe');
    await screen.getByLabel(/Jahresfilme/).check();
    await goToStep(screen, 'Prüfen');
    for (const action of [screen.getByRole('button', { name: 'Hörverlauf' }),
      screen.getByRole('button', { name: /starten/ }), screen.getByRole('link', { name: 'Meine Aufträge' })]) {
      await action.scrollIntoViewIfNeeded();
      await expect(action).toBeInViewport({ ratio: 1 });
    }
    expect(await screen.evaluate(() => document.documentElement.scrollWidth)).toBe(screen.viewportSize()!.width);
  }
  await zoom.close();
});
