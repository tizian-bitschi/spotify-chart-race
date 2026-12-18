import { expect, historyZip } from '../../browser/fixture';
import { layouts } from './acceptance';
import { test } from './jobs';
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
      const fieldset = page.getByRole('group', { name: group });
      const choice = fieldset.getByRole('checkbox', { name: last });
      const start = page.getByRole('button', { name: /starten/ });
      await choice.press('Space');
      await expect(fieldset.getByRole('alert')).toHaveText(error, { timeout: 400 });
      await expect(start).toBeDisabled();
      await expect(choice).toBeFocused();
      await page.keyboard.press('Space');
      await expect(fieldset.getByRole('alert')).toBeHidden();
      await expect(page.getByText(/auswahl\.zip/)).toBeVisible();
      await expect(start).toBeEnabled();
      const summary = page.getByRole('region', { name: 'Zusammenfassung' });
      await expect(summary).toContainText('Song-Top-10 · 30 Tage');
      await expect(summary).toContainText('Gesamtfilm');
      expect(uploads).toEqual([]);
    });
  }

  test(device + ' · Die Zusammenfassung nennt die Ausgaben je Ansicht und den passenden Start', async ({ page }) => {
    await page.setViewportSize(viewport);
    await login(page, 'anna');
    const summary = page.getByRole('region', { name: 'Zusammenfassung' });
    const start = summary.getByRole('button', { name: /starten/ });
    if (device === 'Desktop') await expect(start).toBeInViewport({ ratio: 1 });
    await expect(start).toHaveText('Film starten', { timeout: 400 });
    await expect(summary).toContainText('1 Gesamtfilm');
    await page.getByRole('checkbox', { name: /Song.*7/ }).press('Space');
    await page.getByLabel(/Jahresfilme/).press('Space');
    await expect(summary).toContainText('2 Gesamtfilme', { timeout: 400 });
    await expect(summary).toContainText('Je ein Film pro enthaltenem Jahr und Ansicht');
    await expect(summary).toContainText('Ein Ordner pro Ansicht');
    await expect(start).toHaveText('Filme starten');
    await page.getByLabel(/Gesamtfilm/).press('Space');
    await expect(summary).not.toContainText('Gesamtfilm');
    await expect(start).toHaveText('Filme starten');
    await page.getByLabel(/Jahresfilme/).press('Space');
    await page.getByLabel(/HTML/).press('Space');
    await page.getByLabel(/CSV/).press('Space');
    await expect(summary).toContainText('Offline-HTML');
    await expect(summary).toContainText('CSV');
    await expect(summary).toContainText('Spitzenreiter');
    await expect(summary).not.toContainText('Endstand');
    await page.getByRole('checkbox', { name: /Balken/ }).press('Space');
    await expect(summary).toContainText('Endstand');
    await expect(summary).toContainText('Ohne Medienabruf und Filmproduktion');
    await expect(start).toHaveText('Auswertung starten');
    await page.getByLabel(/Gesamtfilm/).press('Space');
    await page.getByLabel(/Jahresfilme/).press('Space');
    await expect(summary).toContainText('3 Gesamtfilme');
    await expect(summary).toContainText('Je ein Film pro enthaltenem Jahr und Ansicht');
    await expect(summary).toContainText('Offline-HTML');
    await expect(summary).toContainText('CSV');
    await expect(start).toHaveText('Filme starten');
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(viewport.width);
  });
}
