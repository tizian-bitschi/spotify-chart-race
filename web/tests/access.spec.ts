import { execFileSync } from 'node:child_process';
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
    await expect(page.getByRole('banner').getByText(user, { exact: true })).toBeVisible();
    await expect(page.getByRole('heading', { name: 'Dein Hörverlauf', level: 1 })).toBeVisible();
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(width);
  });
}

test('Ein gesperrtes Konto bleibt trotz richtigem Passwort ausgesperrt', async ({ page }) => {
  await login(page, 'gesperrt');
  await expect(page.getByRole('dialog', { name: 'Incorrect username or password' })).toBeVisible();
  await expect(page).toHaveURL(/^https:\/\/auth\.charts\.localhost:8443\//);
});

test('Die Container-IP erlaubt keinen direkten Zugriff auf die Webanwendung', () => {
  execFileSync('docker', ['compose', 'exec', '-T', 'web', 'node', '-e', `
    const socket = require('node:net').connect(8000, require('node:os').hostname());
    socket.setTimeout(2000, () => process.exit(1));
    socket.on('connect', () => process.exit(1));
    socket.on('error', error => {
      if (error.code !== 'ECONNREFUSED') throw error;
    });
  `]);
});
