import { exportFilms, layouts } from './acceptance';
import { test } from './jobs';
import { expect } from '../../browser/fixture';
import { login } from './login';
import { web } from './web';

for (const [device, viewport] of Object.entries(layouts)) {
  test(device + ' · mehrere Filme nach erneuter Anmeldung nur für Anna', async ({ browser, page, folder }) => {
    test.setTimeout(660000);
    web('test -f /app/media.mjs');
    const job = await exportFilms(async () => {
      const anna = await browser.newPage({ viewport });
      await login(anna, 'anna');
      return anna;
    }, folder);
    await page.setViewportSize(viewport);
    await login(page, 'ben');
    await page.getByRole('link', { name: 'Meine Aufträge' }).click();
    const orders = page.getByRole('region', { name: 'Meine Aufträge' });
    await expect(orders).toBeVisible();
    await expect(orders.getByRole('listitem')).toHaveCount(0);
    expect(await page.evaluate(async url => (await fetch(url + '/download')).status, job)).toBe(404);
  });
}
