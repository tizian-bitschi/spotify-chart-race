import { test, expect, historyZip, wiedergabe } from '../../browser/fixture';
import { login } from './login';
import { tabTo } from './acceptance';

test.use({ deviceScaleFactor: 1, timezoneId: 'Europe/Berlin', reducedMotion: 'reduce' });

const history = historyZip(['Android', 'Web'].map(platform => ({
  ...wiedergabe('2025-01-01', 'West', 'Welle'), platform,
})));

const file = { name: 'Hörverlauf.zip', mimeType: 'application/zip', buffer: history };

for (const width of [1366, 360]) {
  test(`V2 bei ${width} px`, async ({ page, channel }) => {
    test.skip(process.platform !== 'win32' || channel !== 'chrome', 'Referenzumgebung mit Segoe UI');
    await page.setViewportSize({ width, height: 900 });
    // Frühere Aufträge dürfen auch beim ersten Abruf nicht in die Ansicht gelangen.
    await page.route('**/jobs', route => route.fulfill({ json: [] }));
    await login(page, 'anna');
    await page.clock.setFixedTime(new Date('2025-01-31T13:04:00Z'));
    const button = (name: string | RegExp) => page.getByRole('button', { name, exact: typeof name === 'string' });
    async function snapshot(view: string, fullPage = true) {
      await page.mouse.move(0, 0);
      await page.evaluate(() => document.fonts.ready);
      await expect.soft(page).toHaveScreenshot(`${view}-${width}.png`, { fullPage });
    }

    await expect(page.getByRole('slider')).toHaveValue('24');
    await expect(button('Abspielen')).toBeVisible();
    await snapshot('start');
    await page.getByLabel('Spotify-ZIP').setInputFiles(file);
    await button('Charts').click();
    await snapshot('charts');
    await page.getByRole('slider').press('ArrowRight');
    await page.getByRole('checkbox', { name: /Linien/ }).check();
    await expect(page.getByRole('slider')).toHaveValue('25');
    await expect(button('Abspielen')).toBeVisible();
    await snapshot('linien');
    await button('Ausgabe').click();
    await snapshot('ausgabe');
    await button('Nur CSV').click();
    await snapshot('csv');
    await button('Charts').click();
    await button(/Anpassen.*Song.*30/).click();
    await button('Plattformen erkennen').click();
    await page.getByRole('checkbox', { name: 'Android' }).check();
    await snapshot('plattformen', false);
    await button('Übernehmen').click();
    await button('Ausgabe').click();
    await button('Prüfen').click();
    await snapshot('pruefen');

    await button('Hörverlauf').click();
    await page.getByLabel('Spotify-ZIP').setInputFiles({ ...file, buffer: historyZip([{}]) });
    await button('Charts').click();
    await button(/Anpassen.*Song.*30/).click();
    await button('Plattformen erkennen').click();
    await expect(page.getByText(/Keine Plattformen erkannt/)).toBeVisible();
    await snapshot('manuelle-eingabe', false);
    await page.keyboard.press('Escape');

    // Nur für das Statusbild alle drei Zustände zur selben Zeit bereitstellen.
    const job = (time: string) => ({ created: `2025-01-31T${time}:00Z`, warnings: {} });
    await page.route('**/jobs', route => route.fulfill({ json: [
      { ...job('13:04'), url: '/jobs/a', views: ['songs-30', 'artists-lines'], outputs: ['csv'], state: 'running' },
      { ...job('12:48'), url: '/jobs/b', views: ['artists-30'], outputs: ['html', 'csv'], state: 'done', expiresInMs: 2700000 },
      { ...job('12:15'), url: '/jobs/c', views: ['songs-7'], outputs: ['film'], state: 'failed', timedOut: true, expiresInMs: 1500000 },
    ] }));
    await page.getByRole('link', { name: 'Meine Aufträge' }).click();
    await expect(page.getByRole('progressbar')).toBeVisible();
    await snapshot('auftraege');
  });
}

for (const [width, height, scale] of [
  [1280, 720, 1], [360, 800, 1], [320, 800, 1],
  [640, 360, 2], // 1280 × 720 bei 200 % Zoom
]) {
  test.describe(`${width} × ${height} CSS-Pixel`, () => {
    test.use({ viewport: { width, height }, deviceScaleFactor: scale });

    test('Vorschau und Hauptaktionen bleiben per Tastatur erreichbar', async ({ page }) => {
      await login(page, 'anna');
      const button = (name: string | RegExp) => page.getByRole('button', { name });

      const heading = page.getByRole('heading', { level: 1 });
      const example = page.getByRole('region', { name: /Erfundenes Beispiel/ });
      const fifth = example.getByRole('listitem').last();
      const play = button(/Abspielen/);
      const slider = example.getByRole('slider');
      await slider.press('ArrowRight');
      await expect(fifth).toContainText('5 Tau', { timeout: 400 });
      const row = await fifth.boundingBox();
      expect(row!.y + row!.height).toBeLessThanOrEqual((await play.boundingBox())!.y);

      await page.getByLabel('Spotify-ZIP').setInputFiles(file);
      for (const action of ['Weiter zu den Charts', 'Weiter zur Ausgabe', 'Auswahl prüfen', 'Film starten']) {
        expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(width);
        if (width <= 900) {
          await tabTo(button(/^(Zur Vorschau|Beispiel ansehen) ↓$/));
          await page.keyboard.press('Enter');
          const preview = page.getByRole('complementary', { name: 'Vorschau' });
          await expect(preview).toBeFocused();
          await expect(preview).toBeInViewport();
          await tabTo(button(/Zurück zur Auswahl/));
          await page.keyboard.press('Enter');
          await expect(heading).toBeFocused();
          await expect(heading).toBeInViewport();
        }
        await tabTo(button(action));
        if (action === 'Film starten') break;
        await page.keyboard.press('Enter');
        await expect(heading).toBeFocused({ timeout: 400 });
      }
    });
  });
}
