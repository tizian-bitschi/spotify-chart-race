import { expect, test } from '@playwright/test';
import { login } from './login';

test('Ein eigener Identitätsheader verschafft keinen Zugang', async ({ page }) => {
  await page.setExtraHTTPHeaders({ 'Remote-User': 'anna' });
  await page.goto('/');
  await expect(page).toHaveURL(/^https:\/\/auth\.charts\.localhost:8443\//);
  await expect(page.locator('input[type=password]')).toBeVisible();
});

for (const [user, width] of [['anna', 1280], ['ben', 360]] as const) {
  test(`Die Startseite zeigt das bestätigte Konto bei ${width}px`, async ({ page }) => {
    await page.setViewportSize({ width, height: 800 });
    await page.setExtraHTTPHeaders({ 'Remote-User': 'fremd' });
    await login(page, user);
    await expect(page.getByText(`Angemeldet als ${user}`)).toBeVisible();
    await expect(page.getByRole('heading', { name: 'Meine Charts' })).toBeVisible();
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(width);
  });
}

test('Ein gesperrtes Konto bleibt trotz richtigem Passwort ausgesperrt', async ({ page }) => {
  await login(page, 'gesperrt');
  await expect(page.getByRole('dialog', { name: 'Incorrect username or password' })).toBeVisible();
  await expect(page).toHaveURL(/^https:\/\/auth\.charts\.localhost:8443\//);
});
