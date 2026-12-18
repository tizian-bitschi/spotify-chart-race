import { readFileSync } from 'node:fs';
import { test, expect } from '@playwright/test';

const failed = {
  state: 'failed', url: '/jobs/' + 'a'.repeat(32),
  created: '2025-01-31T12:25:00Z', expiresInMs: 200_000, warnings: {},
};

test.beforeEach(async ({ page }) => {
  await page.route('https://charts.localhost:8443/', route => route.fulfill({
    contentType: 'text/html',
    body: readFileSync('web/index.html', 'utf8').replace('{{zones}}', '<option>Europe/Berlin</option><option>UTC</option>'),
  }));
});

test('Altauftrag ohne Tonspur öffnet eine gekennzeichnete Standardauswahl ohne Datei', async ({ page }) => {
  await page.route('**/jobs', route => route.fulfill({ json: [{ ...failed, missingSoundtrack: true }] }));
  await page.goto('/');
  await page.getByLabel('Spotify-ZIP').setInputFiles({
    name: 'anderer.zip', mimeType: 'application/zip', buffer: Buffer.from('zip'),
  });
  await page.getByRole('checkbox', { name: /CSV/ }).check();
  await page.getByRole('checkbox', { name: /Linien/ }).check();
  const retry = page.getByRole('button', { name: 'Ohne Film neu erstellen' });
  await expect(retry).toBeVisible();
  await retry.click();
  await expect(page.getByText(/Standardauswahl/)).toBeVisible();
  await expect(page.getByLabel('Spotify-ZIP auswählen')).toBeFocused();
  await expect(page.getByText(/anderer.zip/)).toHaveCount(0);
  await expect(page.getByRole('checkbox', { checked: true })).toHaveCount(2);
  await expect(page.getByRole('checkbox', { name: /Song.*30 Tage/ })).toBeChecked();
  await expect(page.getByRole('checkbox', { name: /HTML/ })).toBeChecked();
});

test('Bekannte Ansichten und CSV bleiben erhalten, individuelle Regeln entfallen', async ({ page }) => {
  await page.route('**/jobs', route => route.fulfill({ json: [{
    ...failed, missingSoundtrack: true, views: ['songs-7', 'artists-lines'], outputs: ['film', 'years', 'csv'],
  }] }));
  await page.goto('/');
  const week = page.getByRole('checkbox', { name: /Song.*7 Tage/ });
  await week.check();
  const settings = page.getByRole('button', { name: /Anpassen.*7 Tage/ });
  await settings.click();
  await page.getByRole('spinbutton').fill('5');
  await page.getByRole('combobox', { name: 'Wertung' }).selectOption('plays');
  await page.getByRole('combobox', { name: 'Zeitzone' }).fill('UTC');
  await page.getByRole('textbox', { name: /Plattformen/ }).fill('web');
  await week.uncheck();
  await page.getByRole('button', { name: 'Ohne Film neu erstellen' }).click();
  await expect(week).toBeChecked();
  await expect(page.getByRole('checkbox', { name: /Linien/ })).toBeChecked();
  await expect(page.getByRole('checkbox', { name: /CSV/ })).toBeChecked();
  await expect(page.getByRole('checkbox', { checked: true })).toHaveCount(3);
  await expect(page.getByText(/zurückgesetzt/)).toBeVisible();
  await settings.click();
  await expect(page.getByRole('combobox', { name: 'Wertung' })).toHaveValue('minutes');
  await expect(page.getByRole('spinbutton')).toHaveValue('');
  await expect(page.getByRole('combobox', { name: 'Zeitzone' })).toHaveValue('Europe/Berlin');
  await expect(page.getByRole('textbox', { name: /Plattformen/ })).toHaveValue('');
});

for (const [result, reason] of [
  [{ timedOut: true }, /Zeitlimit.*weniger Ansichten/],
  [{}, /ZIP.*Wertung/],
  [{ state: 'cancelled' }, /Abgebrochen/],
] as const) {
  test('Erneute Dateiauswahl nach ' + reason, async ({ page }) => {
    const job = { ...failed, views: ['songs-30'], outputs: ['film'], ...result };
    await page.route('**/jobs', route => route.fulfill({ json: [] }));
    await page.goto('/');
    await page.route('**/jobs', route => route.fulfill({ json: [job] }));
    await page.route('**/charts?**', route => route.fulfill({ status: 202, headers: { Location: job.url } }));
    await page.getByLabel('Spotify-ZIP').setInputFiles({
      name: 'spotify.zip', mimeType: 'application/zip', buffer: Buffer.from('zip'),
    });
    await page.getByRole('button', { name: 'Film starten' }).click();
    const row = page.getByRole('listitem');
    await expect(row).toContainText(reason);
    await expect(row).toContainText(/ZIP erneut/);
    await expect(row.getByRole('link')).toHaveCount(0);
    await expect(page.getByLabel('Spotify-ZIP auswählen')).toHaveValue('');
  });
}
