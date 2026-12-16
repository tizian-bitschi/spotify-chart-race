import { test, expect, wiedergabe } from './fixture';

for (const { file, options, limit, hits } of [
  { file: '30-Day-Artists.html', options: ['--window', '30'], limit: 10, hits: 32 },
  { file: 'All-Time-Artists.html', options: [], limit: 30, hits: 33 },
  { file: 'All-Time-Artists-Lines.html', options: ['--lines'], limit: 30, hits: 33 },
]) {
  for (const width of [375, 1280]) {
    test(file + ' behält die Ränge bei der Suche mit ' + width + ' px', async ({ generate, openView, page }) => {
      const day = '2023-12-31';
      const history = [
        wiedergabe('2023-11-30', 'Band Alt', 'Intro'),
        wiedergabe(day, 'Solo', 'Intro', 50 * 60000),
      ];
      for (let i = 1; i <= 32; i++) {
        const name = 'Band ' + String(i).padStart(2, '0');
        history.push(wiedergabe(day, name, 'A', (33 - i) * 60000),
          wiedergabe(day, name, 'A'), wiedergabe(day, name, 'B'));
      }
      generate(history, 'artists', ...options);
      await page.setViewportSize({ width, height: 800 });
      await openView(file);
      await expect(page).toHaveTitle(new RegExp('Top ' + limit));
      await expect(page.locator('#summary + p')).toContainText('Top ' + limit);
      await expect(page.locator('#results tr')).toHaveCount(limit);
      await page.getByRole('searchbox').fill('band');
      const ranks = page.locator('#results td:first-child');
      const songs = page.locator('#results td:last-child');
      const expected = Array.from({ length: limit }, (_, i) => String(i + 2));
      await expect(ranks).toHaveText(expected);
      await expect(page.locator('#more')).toHaveText(hits + ' Treffer · ' + limit + ' angezeigt');
      await expect(songs).toHaveText(Array(limit).fill('2'));
      expect(await songs.evaluateAll(cells => cells.every(cell => {
        const rect = cell.getBoundingClientRect();
        return rect.width > 0 && rect.right <= window.innerWidth;
      }))).toBe(true);
      await page.getByRole('slider').press('Home');
      await expect(ranks).toHaveText(limit === 10 ? ['1'] : expected);
      await page.getByRole('slider').press('End');
      await expect(ranks).toHaveText(expected);
    });
  }
}
