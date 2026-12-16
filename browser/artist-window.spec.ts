import { mkdirSync, readFileSync, unlinkSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { test, expect, wiedergabe } from './fixture';

const file = '30-Day-Artists.html';
const options = ['artists', '--window', '30'];

test('Kalender, Wertungsfenster und Tabelle folgen dem gewählten Tag', async ({ generate, openView, page }) => {
  generate([
    wiedergabe('2023-11-29', 'A', 'Alt', 120000),
    wiedergabe('2023-12-31', 'B', 'Neu', 180000),
    wiedergabe('2023-12-31', 'A', 'Alt'),
  ], ...options, '--seconds-per-day', '0.1');
  await page.addInitScript(() => {
    const ctx = CanvasRenderingContext2D.prototype;
    const paint = ctx.fillText;
    ctx.fillText = function (...args) {
      if (args[1] === 720 && args[2] === 271) this.canvas.dataset.day = args[0];
      paint.apply(this, args);
    };
  });
  await openView(file);
  const check = async (start: string, date: string, artists: string[]) => {
    await expect(page.locator('#date')).toHaveText(date);
    await expect(page.locator('#range')).toHaveText(start + ' – ' + date);
    await expect(page.locator('tbody td:nth-child(2)')).toHaveText(artists);
    await expect(page.locator('canvas')).toHaveAttribute('data-day', date.slice(0, 2));
  };
  const end = () => check('02.12.2023', '31.12.2023', ['B', 'A']);
  await end();
  await page.getByRole('combobox').selectOption('4');
  await page.getByRole('button', { name: 'Abspielen' }).click();
  await expect(page.getByRole('button', { name: 'Abspielen' })).toBeVisible();
  await end();
  const slider = page.getByRole('slider');
  await slider.fill('3.15');
  await check('01.12.2023', '30.12.2023', []);
  await slider.press('Home');
  await check('29.11.2023', '29.11.2023', ['A']);
  await slider.press('End');
  await end();
});

test('Die Suche findet auch Platz 11 und folgt dem Wertungsfenster', async ({ generate, openView, page }) => {
  const name = '</script>Öl';
  generate([
    ...Array.from({ length: 10 }, (_, i) => wiedergabe('2024-01-01', 'Band ' + i, 'Song', 120000)),
    wiedergabe('2024-01-01', name, 'Song'),
    wiedergabe('2024-02-01', 'Late', 'Neu', 300000),
  ], ...options);
  await openView(file);
  const cells = page.locator('tbody td');
  await expect(cells).toHaveText(['1', 'Late', '5', '1', '1']);
  await page.getByRole('slider').press('Home');
  await expect(page.locator('tbody tr')).toHaveCount(10);
  await page.getByRole('searchbox').fill('öl');
  await expect(cells).toHaveText(['11', name, '1', '1', '1']);
  await page.getByRole('slider').press('End');
  await expect(cells).toHaveCount(0);
});

test('Ein später ergänztes Porträt bleibt ohne Bilddatei sichtbar', async ({ folder, generate, openView, page }) => {
  const id = 'A'.repeat(22);
  const history = ['invalid','B'.repeat(22),id].map((key,i) => wiedergabe('2024-01-01', 'Nord', 'Wind'+i, 120000, key));
  await page.addInitScript(() => {
    const ctx = CanvasRenderingContext2D.prototype;
    const paint = ctx.drawImage;
    ctx.drawImage = function (this: CanvasRenderingContext2D, ...args: Parameters<typeof paint>) {
      if (args[0] instanceof HTMLImageElement) this.canvas.dataset.portrait = args[0].src;
      paint.apply(this, args);
    } as typeof paint;
  });
  const canvas = page.locator('canvas');
  generate(history, ...options);
  await openView(file);
  await expect(page.getByRole('cell', { name: 'Nord' })).toBeVisible();
  await expect(canvas).not.toHaveAttribute('data-portrait');
  const png = await page.evaluate(() => document.createElement('canvas').toDataURL());
  const path = join(folder, 'out', 'portraits', id + '.png');
  mkdirSync(join(folder, 'out', 'portraits'), { recursive: true });
  const old = path.replace('.png', '.jpg');
  writeFileSync(old, 'old');
  generate(history, ...options);
  unlinkSync(old);
  writeFileSync(path.replace('.png', '.webp'), 'alternate');
  writeFileSync(path, Buffer.from(png.split(',')[1], 'base64'));
  generate(history, ...options);
  unlinkSync(path);
  const charts = JSON.parse(readFileSync(join(folder, 'out', 'charts.json'), 'utf8'));
  const key = Object.keys(charts.tracks)[0];
  const asset = join(folder, 'out', 'film', 'assets', key + '.png');
  expect(readFileSync(asset.replace('.png', '.jpg'), 'utf8')).toBe('old');
  expect(charts.tracks[key].film_portrait_ext).toBe('.png');
  expect(readFileSync(asset).toString('base64')).toBe(png.split(',')[1]);
  await openView(file);
  await expect(canvas).toHaveAttribute('data-portrait', png);
});

test('Neue Artists erscheinen ab ihrem ersten Hörtag', async ({ generate, openView, page }) => {
  generate([
    wiedergabe('2023-01-01', 'Alpha', 'A', 1200000),
    wiedergabe('2023-01-02', 'Bravo', 'B', 600000),
    wiedergabe('2023-01-02', 'Charlie', 'C', 1800000),
  ], ...options, '--seconds-per-day', '1');
  await page.addInitScript(() => {
    const ctx = CanvasRenderingContext2D.prototype;
    const paint = ctx.fillText;
    ctx.fillText = function (...args) {
      if (args[0] === 'TOP 10') this.canvas.dataset.labels = '';
      if (this.globalAlpha > 0) this.canvas.dataset.labels += ' ' + args[0];
      paint.apply(this, args);
    };
  });
  await openView(file);
  for (const t of ['1.5', '0.9']) {
    await page.getByRole('slider').fill(t);
    const labels = await page.locator('canvas').getAttribute('data-labels');
    expect(labels).toContain('Alpha');
    for (const name of ['Bravo', 'Charlie']) expect(labels?.includes(name)).toBe(t === '1.5');
  }
});

test('Exakte Hördauer und Gleichstand bestimmen den Endstand', async ({ generate, openView, page }) => {
  const day = '2024-01-01';
  generate([
    ...['Beta', 'alpha', 'Alpha'].map(name => wiedergabe(day, name, 'Lied', 120000)),
    wiedergabe(day, 'Delta', 'D'), wiedergabe(day, 'Delta', 'D'),
    wiedergabe(day, 'Zulu', 'Z', 135000),
  ], ...options);
  await openView(file);
  await expect(page.locator('tbody td:nth-child(2)')).toHaveText(['Zulu', 'Delta', 'Alpha', 'alpha', 'Beta']);
  await expect(page.locator('tbody td:nth-child(3)')).toHaveText(['2', '2', '2', '2', '2']);
});
