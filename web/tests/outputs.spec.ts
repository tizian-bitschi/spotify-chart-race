import { expect, historyZip } from '../../browser/fixture';
import { layouts } from './acceptance';
import { web } from './web';
import { chooseFile, download, goToStep, submitDraft, test } from './jobs';
import { yearChangeHistory } from './leader';
import { login } from './login';

for (const [device, viewport] of Object.entries(layouts)) {
  for (const [group, last, error] of [
    ['Ansichten', /Song.*30/, 'Wähle mindestens eine Ansicht.'],
    ['Ausgaben', /Gesamtfilm/, 'Wähle mindestens eine Ausgabe.'],
  ] as const) {
    test(device + ' · ' + group + ' per Tastatur korrigieren', async ({ page }) => {
      await page.setViewportSize(viewport);
      await login(page, 'anna');
      const uploads: string[] = [];
      page.on('request', r => { if (r.method() === 'POST') uploads.push(r.url()); });
      await page.getByLabel('Spotify-ZIP').setInputFiles({
        name: 'auswahl.zip', mimeType: 'application/zip', buffer: historyZip(yearChangeHistory),
      });
      await goToStep(page, group === 'Ansichten' ? 'Charts' : 'Ausgabe');
      const fieldset = page.getByRole('group', { name: group });
      const choice = fieldset.getByRole('checkbox', { name: last });
      const start = page.getByRole('button', { name: /Weiter zur Ausgabe|Auswahl prüfen/ });
      await choice.press('Space');
      await expect(fieldset.getByRole('alert')).toHaveText(error, { timeout: 400 });
      await expect(start).toBeDisabled();
      await expect(choice).toBeFocused();
      await page.keyboard.press('Space');
      await expect(fieldset.getByRole('alert')).toBeHidden();

      await expect(start).toBeEnabled();
      await goToStep(page, 'Prüfen');
      await expect(page.getByRole('region', { name: 'Zusammenfassung' }).getByText(/auswahl\.zip/)).toBeVisible();
      const summary = page.getByRole('region', { name: 'Zusammenfassung' });
      await expect(summary).toContainText('Songs · 30 Tage');
      await expect(summary).toContainText('Gesamtfilm');
      expect(uploads).toEqual([]);
    });
  }

  test(device + ' · Die Zusammenfassung nennt die Ausgaben je Ansicht und den passenden Start', async ({ page }) => {
    await page.setViewportSize(viewport);
    await login(page, 'anna');
    const summary = page.getByRole('region', { name: 'Zusammenfassung' });
    await chooseFile(page, historyZip(yearChangeHistory));
    await goToStep(page, 'Prüfen');
    const start = page.getByRole('button', { name: /starten/ });
    await start.scrollIntoViewIfNeeded();
    if (device === 'Desktop') await expect(start).toBeInViewport({ ratio: 1 });
    await expect(start).toContainText('Film starten', { timeout: 400 });
    await expect(summary).toContainText('1 Gesamtfilm');
    await goToStep(page, 'Charts');
    await page.getByRole('checkbox', { name: /Song.*7/ }).press('Space');
    await goToStep(page, 'Ausgabe');
    await page.getByLabel(/Jahresfilme/).press('Space');
    await goToStep(page, 'Prüfen');
    await expect(summary).toContainText('2 Gesamtfilme', { timeout: 400 });
    await expect(summary).toContainText('Je ein Film pro enthaltenem Jahr und Ansicht');
    const archive = page.getByRole('complementary', { name: 'Vorschau' });
    await expect(archive).toContainText('Ein Ordner pro Ansicht');
    await expect(start).toContainText('Filme starten');
    await goToStep(page, 'Ausgabe');
    await page.getByLabel(/Gesamtfilm/).press('Space');
    await goToStep(page, 'Prüfen');
    await expect(summary).not.toContainText('Gesamtfilm');
    await expect(start).toContainText('Filme starten');
    await goToStep(page, 'Ausgabe');
    await page.getByLabel(/Jahresfilme/).press('Space');
    await page.getByLabel(/HTML/).press('Space');
    await page.getByLabel(/CSV/).press('Space');
    await goToStep(page, 'Prüfen');
    await expect(summary).toContainText('Offline-HTML');
    await expect(summary).toContainText('CSV');
    await expect(archive).toContainText('Spitzenreiter');
    await expect(archive).not.toContainText('Endstand');
    await goToStep(page, 'Charts');
    await page.getByRole('checkbox', { name: /Balken/ }).press('Space');
    await goToStep(page, 'Prüfen');
    await expect(archive).toContainText('Endstand');
    await expect(summary).toContainText('Ohne Medienabruf und Filmproduktion');
    await expect(start).toContainText('Auswertung starten');
    await goToStep(page, 'Ausgabe');
    await page.getByLabel(/Gesamtfilm/).press('Space');
    await page.getByLabel(/Jahresfilme/).press('Space');
    await goToStep(page, 'Prüfen');
    await expect(summary).toContainText('3 Gesamtfilme');
    await expect(summary).toContainText('Je ein Film pro enthaltenem Jahr und Ansicht');
    await expect(summary).toContainText('Offline-HTML');
    await expect(summary).toContainText('CSV');
    await expect(start).toContainText('Filme starten');
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(viewport.width);
  });
}

test('Nur CSV zeigt beide Tabellen und erstellt sie ohne Spotify-Abruf', async ({ page }) => {
  await login(page, 'anna');
  const zip = historyZip(yearChangeHistory);
  await chooseFile(page, zip);
  await goToStep(page, 'Charts');
  await page.getByRole('checkbox', { name: /Linien/ }).check();
  await goToStep(page, 'Ausgabe');
  await page.getByLabel(/Jahresfilme/).check();
  await page.getByLabel(/HTML/).check();
  await expect(page.getByText('Gesamtfilm · Jahresfilme · Offline-HTML', { exact: true })).toBeVisible();
  const slider = page.getByRole('slider', { name: 'Tag im Januar' });
  await slider.press('ArrowRight');
  await page.clock.install({ time: new Date('2026-01-01T10:00:00Z') });
  await page.clock.pauseAt(new Date('2026-01-01T10:00:10Z'));
  await page.getByRole('button', { name: 'Abspielen' }).click();
  await page.getByRole('button', { name: 'Nur CSV' }).click();
  await page.clock.runFor(1400);
  const preview = page.getByRole('complementary', { name: 'Vorschau' });
  await expect(preview.getByRole('table', { name: /Songs.*30/ })).toContainText('Spitzenreiter');
  await expect(preview.getByRole('table', { name: /Artists.*Linien/ })).toContainText('Rang');
  await page.getByLabel(/HTML/).check();
  await expect(preview.getByText('Deine Tabellen')).toBeHidden();
  await expect(preview.getByRole('button', { name: 'Abspielen' })).toBeVisible();
  await expect(slider).toHaveValue('25');
  await page.clock.resume();
  await page.getByLabel(/HTML/).uncheck();
  await goToStep(page, 'Charts');
  await goToStep(page, 'Ausgabe');
  await expect(page.getByLabel(/CSV/)).toBeChecked();
  const files = await download(page, await submitDraft(page));
  expect(Object.keys(files).sort()).toEqual(['artists-lines/Top-30.csv', 'songs-30/winners.csv']);
  expect(Buffer.from(files['songs-30/winners.csv']).toString()).toContain('Welle');
  expect(Buffer.from(files['artists-lines/Top-30.csv']).toString()).toContain('Ost');
  expect(web('cat /media-requests')).toBe('');
});
