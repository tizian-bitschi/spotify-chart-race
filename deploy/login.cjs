const { chromium, expect } = require('@playwright/test');
const { readFileSync } = require('node:fs');

(async () => {
  const secret = readFileSync(0, 'utf8').trim();
  if (!secret) throw new Error('Kein Testzugang');
  const browser = await chromium.launch({ channel: process.env.BROWSER_CHANNEL });
  try {
    const page = await browser.newPage({ extraHTTPHeaders: { 'Remote-User': 'fremd' } });
    await page.goto('https://spotify.bitschi.org/');
    await expect(page).toHaveURL(/^https:\/\/spotify\.bitschi\.org\/auth\//);
    await page.locator('input[autocomplete=username]').fill('abnahme');
    const password = page.locator('input[type=password]');
    await password.fill(secret);
    await password.press('Enter');
    await expect(page.getByText('Angemeldet als abnahme')).toBeVisible({ timeout: 15000 });
    console.log('Anmeldung als abnahme über HTTPS bestätigt.');
  } finally {
    await browser.close();
  }
})().catch(error => {
  console.error(error.name, 'HTTPS-Anmeldung fehlgeschlagen');
  process.exitCode = 1;
});
