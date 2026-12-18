import { expect } from '../../browser/fixture';
import { test } from './jobs';
import { login } from './login';

for (const width of [1280, 320]) {
  test(width + ' · Beispiel per Tastatur vergleichen, ohne die Auswahl zu ändern', async ({ page }) => {
    await page.setViewportSize({ width, height: 720 });
    await login(page, 'anna');
    if (width === 1280) await expect(page.getByRole('button', { name: 'Film starten' })).toBeInViewport({ ratio: 1 });
    const button = page.getByRole('button', { name: /Beispiel ansehen.*Song.*7 Tage/ });
    await button.press('Enter');
    const example = page.getByRole('region', { name: /Erfundenes Beispiel/ });
    await expect(example).toBeVisible({ timeout: 400 });
    await expect(page.getByText('Erfundenes Beispiel · 31. Januar')).toBeFocused();
    await expect(example).toContainText('Ohne persönliche Filter und Minutengrenzen.');
    await expect(example.getByRole('heading')).toHaveText(['7 Tage · 25.–31. Januar', '30 Tage · 2.–31. Januar']);
    await expect(example.getByRole('row')).toHaveText([
      '1 Flut 20 Minuten', '2 Schnee 6 Minuten', '1 Schnee 42 Minuten', '2 Flut 24 Minuten',
    ]);
    await expect(page.getByRole('group', { name: 'Ansichten' }).getByRole('checkbox', { checked: true }))
      .toHaveAccessibleName(/Song.*30 Tage/);
    if (width === 320) {
      const next = page.getByRole('checkbox', { name: /Artist-Top/ });
      expect((await example.boundingBox())!.y).toBeGreaterThan((await button.boundingBox())!.y);
      expect((await example.boundingBox())!.y).toBeLessThan((await next.boundingBox())!.y);
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(width);
    }
    await page.getByRole('button', { name: /Anpassen.*Song.*30 Tage/ }).click();
    await page.getByRole('combobox', { name: 'Wertung' }).selectOption('plays');
    await expect(example.getByRole('heading').first()).toHaveText('30 Tage · 2.–31. Januar');
    await expect(example.getByRole('row').first()).toContainText('Wiedergaben');
  });
}

test('Artists summieren ihre Songs im Wertungsfenster und über den gesamten Hörverlauf', async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 800 });
  await login(page, 'anna');
  const example = page.getByRole('region', { name: /Erfundenes Beispiel/ });
  await page.getByRole('button', { name: /Beispiel ansehen.*Artist-Top/ }).click();
  await expect(example.getByRole('row')).toHaveText(['1 Ost 42 Minuten', '2 West 24 Minuten']);
  await page.getByRole('checkbox', { name: /Balken/ }).press('Space');
  await expect(example.getByRole('row')).toHaveText(['1 West 60 Minuten', '2 Ost 42 Minuten']);
  await expect(example).toContainText('Tau 36 + Flut 24');
  await page.getByRole('button', { name: /Beispiel ansehen.*Linien/ }).press('Enter');
  const chart = example.getByRole('img');
  await expect(chart).toHaveAccessibleName(/1\. West.*36.*40.*60 Minuten.*2\. Ost.*0.*36.*42 Minuten/);
  await expect(chart).toContainText('1 West 60 Min.');
  await expect(chart).toContainText('2 Ost 42 Min.');
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(320);
});
