import { expect, historyZip, wiedergabe } from '../../browser/fixture';
import { submit, test } from './jobs';
import { login } from './login';
import { web } from './web';

test('Ben nutzt Annas Cover, Porträt und Hörprobe nach dem Abbruch erneut', async ({ browser, page }) => {
  test.setTimeout(90_000);
  const id = 'a'.repeat(22);
  const zip = historyZip([wiedergabe('2024-01-01', 'West', 'Welle', 60000, id)]);
  const ben = await browser.newPage();
  await login(page, 'anna');
  await login(ben, 'ben');
  for (const account of [page, ben]) {
    for (const artist of [false, true]) {
      if (artist) {
        await account.getByRole('checkbox', { name: /Artist-Top-10/ }).check();
        await account.locator('[value=songs-30]').uncheck();
      }
      await submit(account, zip);
      const row = account.getByRole('listitem').first();
      await expect(row).toContainText('Rendering', { timeout: 15000 });
      await row.getByRole('button', { name: 'Auftrag abbrechen' }).click();
      await row.getByRole('button', { name: 'Abbruch bestätigen' }).click();
      await expect(row).toContainText('Abgebrochen');
    }
    expect(web('cat /media-requests').trim().split('\n').sort()).toEqual([
      `/embed/track/${id}`, `/embed/track/${id}`, `/embed/track/${id}`,
      `/embed/artist/${id}`, `/mp3-preview/${id}`, `/${id}`, `/${id}`,
    ].sort());
  }
  await ben.close();
});
