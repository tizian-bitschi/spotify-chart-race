import { expect, historyZip, wiedergabe } from '../../browser/fixture';
import { download, submit, test, upload } from './jobs';
import { login } from './login';
import { web } from './web';

const html = ['artists-lines/All-Time-Artists-Lines.html', 'songs-7/Songs.html'];
const csv = ['artists-lines/Top-30.csv', 'songs-7/winners.csv'];

for (const [extra, expected] of [
  ['keine', html],
  ['CSV', csv],
  ['HTML', html],
  ['HTML und CSV', [...html, ...csv]],
] as const) {
  test('Ohne Film neu erstellen nach MP4 und weiteren Ausgaben · ' + extra, async ({ page }) => {
    test.setTimeout(90_000);
    const history = historyZip([
      wiedergabe('2024-01-01', 'Nord', 'Schnee', 60_000, 'n'.repeat(22)),
      wiedergabe('2024-01-03', 'Nord', 'Schnee', 60_000, 'n'.repeat(22)),
    ]);
    await login(page, 'anna');
    const box = (name: RegExp) => page.getByRole('checkbox', { name });
    await box(/Song.*30 Tage/).uncheck();
    await box(/Song.*7 Tage/).check();
    await box(/Linien/).check();
    const settings = page.getByRole('button', { name: /Anpassen.*7 Tage/ });
    await settings.click();
    const ranking = page.getByRole('combobox', { name: 'Wertung' });
    await ranking.selectOption('plays');
    await box(/Jahresfilme/).check();
    if (extra.includes('CSV')) await box(/CSV/).check();
    if (extra.includes('HTML')) await box(/HTML/).check();
    const original = await submit(page, history);
    const failed = page.getByRole('listitem').filter({ hasText: 'Die gesamte Tonspur fehlt' });
    await expect(failed).toBeVisible({ timeout: 30_000 });
    await expect(failed.getByRole('link')).toHaveCount(0);
    expect(await page.evaluate(async url => (await fetch(url)).status, original + '/download')).toBe(404);

    await page.context().clearCookies();
    await login(page, 'anna');
    await page.getByRole('link', { name: 'Meine Aufträge', exact: true }).click();
    let starts = 0;
    page.on('request', request => {
      if (new URL(request.url()).pathname === '/charts') starts++;
    });
    web('test -f /app/media.mjs && rm -f /media-cache/spotify-* && : > /media-requests');
    await failed.getByRole('button', { name: 'Ohne Film neu erstellen' }).click();
    await expect(page.getByText(/zurückgesetzt/)).toBeVisible();
    const picker = page.getByLabel('Spotify-ZIP auswählen');
    await expect(picker).toBeFocused();
    await expect(picker).toHaveValue('');
    await expect(box(/Song.*7 Tage/)).toBeChecked();
    await expect(box(/Linien/)).toBeChecked();
    await expect(box(/Gesamtfilm/)).not.toBeChecked();
    await expect(box(/Jahresfilme/)).not.toBeChecked();
    await expect(box(/HTML/)).toBeChecked({ checked: extra !== 'CSV' });
    await expect(box(/CSV/)).toBeChecked({ checked: extra.includes('CSV') });
    await settings.click();
    await expect(ranking).toHaveValue('minutes');
    await expect(page.getByRole('spinbutton')).toHaveValue('');
    await expect(page.getByRole('combobox', { name: 'Zeitzone' })).toHaveValue('Europe/Berlin');
    await expect(page.getByRole('textbox', { name: /Plattformen/ })).toHaveValue('');
    await expect(page.getByRole('listitem')).toHaveCount(1);
    expect(starts).toBe(0);
    await picker.setInputFiles({ name: 'spotify.zip', mimeType: 'application/zip', buffer: history });
    await expect(page.getByLabel('Spotify-ZIP ändern')).toBeVisible();
    expect(starts).toBe(0);
    const response = page.waitForResponse(r => new URL(r.url()).pathname === '/charts');
    await page.getByRole('button', { name: 'Auswertung starten' }).click();
    const files = await download(page, (await response).headers().location, 15_000);
    expect(starts).toBe(1);
    expect(Object.keys(files).sort()).toEqual([...expected].sort());
    expect(web('cat /media-requests')).toBe('');
    await expect(failed).toBeVisible();

    if (extra === 'keine') {
      for (let i = 0; i < 3; i++) await download(page, await submit(page, history));
      expect((await upload(page, history)).status()).toBe(429);
      await expect(page.getByRole('listitem')).toHaveCount(5);
      await expect(failed).toBeVisible();
    }
  });
}
