import { test, expect, wiedergabe } from './fixture';

const a = 'A'.repeat(22), b = 'B'.repeat(22);
const url = 'https://open.spotify.com/track/';
const options = ['songs', '--mode', 'data', '--window', '7'];

test('Die häufigste Spotify-ID steht vor V2', async ({ generate, openView, page }) => {
  generate([a, b, b].map(id => wiedergabe('2024-01-01', 'Nord', 'Wind', 60000, id)), ...options);
  await openView('links.html');
  await expect(page.getByRole('link')).toHaveCount(2);
  await expect(page.getByRole('link', { name: 'Spotify ↗' })).toHaveAttribute('href', url + b);
  await expect(page.getByRole('link', { name: 'V2' })).toHaveAttribute('href', url + a);
});

test('Die Suche findet jeden Spitzenreiter einmal in Reihenfolge der ersten Führung', async ({ generate, openView, page }) => {
  generate([
    wiedergabe('2024-01-01', 'West', 'Welle', 60000, 'invalid'),
    wiedergabe('2024-01-02', 'Ost', 'Flut', 120000, b),
    wiedergabe('2024-01-03', 'West', 'Welle', 180000),
  ], ...options);
  await openView('links.html');
  const entries = page.getByRole('listitem');
  await expect(entries.locator('strong')).toHaveText(['Welle', 'Flut']);
  await expect(entries.first().getByRole('link')).toHaveCount(0);
  await expect(entries.last().getByRole('link')).toHaveAttribute('href', url + b);
  for (const [query, title] of [['west', 'Welle'], ['FLUT', 'Flut']]) {
    await page.getByRole('searchbox').fill(query);
    await expect(entries.locator('strong')).toHaveText([title]);
  }
});

test('Metadaten bleiben Text', async ({ generate, openView, page }) => {
  const title = '</script><a href="x">Öl & Eis</a>';
  generate([wiedergabe('2024-01-01', '<b>Nord</b>', title, 60000, '" onclick="')], ...options);
  await openView('links.html');
  await expect(page.getByRole('listitem')).toHaveText(title + '<b>Nord</b>');
  await expect(page.getByRole('link')).toHaveCount(0);
  await openView('Songs.html');
  await expect(page.getByRole('link')).toHaveCount(0);
});

for (const [ranking, days, label] of [['minutes', '7', '2.0 MIN'], ['plays', '30', '2 PLAYS']]) {
  test('Kalender und Hörpause bei ' + ranking, async ({ generate, openView, page }) => {
    generate([
      wiedergabe('2023-12-31', 'West', 'Welle'),
      wiedergabe('2023-12-31', 'West', 'Welle'),
      wiedergabe('2024-02-01', 'Ost', 'Flut'),
    ], 'songs', '--mode', 'data', '--window', days, '--ranking', ranking);
    await page.addInitScript(() => {
      const ctx = CanvasRenderingContext2D.prototype;
      const draw = ctx.fillText;
      const labels: string[] = [];
      Object.assign(window, { labels });
      ctx.fillText = function (...args) {
        if (args[0] === 'TOP 10') labels.length = 0;
        if (this.globalAlpha > 0) labels.push(args[0]);
        draw.apply(this, args);
      };
    });
    await openView('Songs.html');
    const labels = () => page.evaluate(() => (window as Window & typeof globalThis & { labels: string[] }).labels);
    expect(await labels()).toEqual(expect.arrayContaining(['LAST ' + days + ' DAYS', 'DEC 2023', label, 'Welle']));
    const day = page.getByRole('slider');
    await day.fill(days);
    await expect(page.locator('output')).toHaveText(days === '7' ? '2024-01-07' : '2024-01-30');
    expect(await labels()).toContain('No listening');
    await day.press('End');
    await expect(page.locator('output')).toHaveText('2024-02-01');
    expect(await labels()).toContain('Flut');
  });
}

test('--step 3 zeigt in drei Sekunden sieben Tage', async ({ generate, openView, page }) => {
  generate([
    wiedergabe('2024-01-01', 'West', 'Welle'),
    wiedergabe('2024-01-10', 'Ost', 'Flut'),
  ], ...options, '--step', '3');
  await page.clock.install({ time: new Date('2024-01-01T12:00:00Z') });
  await page.clock.pauseAt(new Date('2024-01-01T12:01:00Z'));
  await openView('Songs.html');
  await page.getByRole('button', { name: 'Start' }).click();
  await page.clock.runFor(2900);
  await expect(page.locator('output')).toHaveText('2024-01-07');
  await page.clock.runFor(200);
  await expect(page.locator('output')).toHaveText('2024-01-08');
});
