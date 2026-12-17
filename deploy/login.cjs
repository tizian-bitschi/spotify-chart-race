const { chromium, expect } = require('@playwright/test');
const { readFileSync, mkdtempSync, rmSync } = require('node:fs');

async function signIn(browser, secret, viewport) {
  const page = await browser.newPage({ viewport, extraHTTPHeaders: { 'Remote-User': 'fremd' } });
  await page.goto('https://spotify.bitschi.org/');
  await expect(page).toHaveURL(/^https:\/\/spotify\.bitschi\.org\/auth\//);
  try {
    await page.locator('input[autocomplete=username]').fill('abnahme');
    const password = page.locator('input[type=password]');
    await password.fill(secret);
    await password.press('Enter');
    await expect(page.getByText('Angemeldet als abnahme')).toBeVisible({ timeout: 15000 });
  } catch {
    // Playwright diagnostics for fill() can contain the password.
    throw Error('HTTPS-Anmeldung fehlgeschlagen');
  }
  return page;
}

(async () => {
  const secret = readFileSync(0, 'utf8').trim();
  if (!secret) throw Error('Kein Testzugang');
  const browser = await chromium.launch({ channel: process.env.BROWSER_CHANNEL });
  try {
    if (process.argv[2] !== '--films') {
      await signIn(browser, secret);
      console.log('Anmeldung als abnahme über HTTPS bestätigt.');
      return;
    }
    const { exportFilms, layouts } = require('../target/accept/web/tests/acceptance');
    const folder = mkdtempSync('target/accept/films-');
    try {
      for (const [device, viewport] of Object.entries(layouts)) {
        console.log(device);
        await exportFilms(() => signIn(browser, secret, viewport), folder);
      }
    } finally {
      rmSync(folder, { recursive: true });
    }
  } finally {
    await browser.close();
  }
})();
