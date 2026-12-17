import { test, expect, overallLeaderRows, wiedergabe } from './fixture';
import type { Page } from '@playwright/test';

const bars = 'All-Time-Artists.html';
const lines = 'All-Time-Artists-Lines.html';

function januarWiedergabe(day: number, artist: string, minutes: number, song = 'Song') {
  return wiedergabe('2023-01-' + String(day).padStart(2, '0'), artist, song, minutes * 60000);
}

for (const file of [bars, lines]) {
  const options = file === lines ? ['artists', '--lines'] : ['artists'];

  test(file + ' behält die Führung vor einer Hörpause im Endstand', async ({ generate, openView, page }) => {
    generate([januarWiedergabe(1, 'Early', 7), januarWiedergabe(1, 'Early', 7), januarWiedergabe(1, 'Early', 6, 'Other'),
      wiedergabe('2023-02-02', 'Late', 'Song', 300000)], ...options);
    await openView(file);
    await expect(page.locator('#results td')).toHaveText(['1', 'Early', '20', '3', '2', '2', 'Late', '5', '1', '1']);
  });

  test(file + ' sortiert vor dem Runden', async ({ generate, openView, page }) => {
    generate([januarWiedergabe(1, 'Zulu', 2.25), januarWiedergabe(1, 'Delta', 1), januarWiedergabe(1, 'Delta', 1),
      ...['Beta', 'alpha', 'Alpha'].map(name => januarWiedergabe(1, name, 2))], ...options);
    await openView(file);
    await expect(page.locator('#results td:nth-child(2)')).toHaveText(['Zulu', 'Delta', 'Alpha', 'alpha', 'Beta']);
    await expect(page.locator('#results td:nth-child(3)')).toHaveText(Array(5).fill('2'));
  });

  test(file + ' findet auch Platz 31 und behandelt Namen als Text', async ({ generate, openView, page }) => {
    const name = '</script><b>Öl</b>';
    generate([...Array.from({ length: 30 }, (_, i) => januarWiedergabe(1, 'Artist ' + i, 2)), januarWiedergabe(1, name, 1)], ...options);
    await openView(file);
    await expect(page.locator('#results tr')).toHaveCount(30);
    await page.getByRole('searchbox').fill('öl');
    await expect(page.locator('#results td')).toHaveText(['31', name, '1', '1', '1']);
  });
}

type Frame = {
  bars: Record<string, number>;
  leader: string;
  ticks: [number, number][];
  points: number[];
  names: Record<string, number>;
};

async function watchCanvas(page: Page) {
  await page.addInitScript((leaderRows: number[]) => {
    const ctx = CanvasRenderingContext2D.prototype;
    const paint = ctx.fillText, arc = ctx.arc;
    let frame: Frame, artist: string;
    ctx.fillText = function (...args) {
      const [text, x, y] = args;
      if (text === 'ALL-TIME' && (x === 72 || x === 98)) {
        frame = { bars: {}, leader: '', ticks: [], points: [], names: {} };
        Object.assign(window, { chartFrame: frame });
      }
      if (x === 149) artist = text;
      if (x === 956) frame.bars[artist] = Number(text);
      if (leaderRows.includes(y)) frame.leader = text;
      if (x === 97 && this.textAlign === 'right') frame.ticks.push([Number(text), y]);
      if (x === 776) frame.names[text] = y;
      paint.apply(this, args);
    };
    ctx.arc = function (...args) {
      const [x, y] = args;
      if (frame && x >= 112 && x <= 710 && y < 1032) frame.points.push(y);
      arc.apply(this, args);
    };
  }, overallLeaderRows);

  return async (seconds: number) => {
    await page.getByRole('slider').fill(String(seconds));
    return page.evaluate(() => (window as Window & typeof globalThis & { chartFrame: Frame }).chartFrame);
  };
}

for (const file of [bars, lines]) {
  test(file + ' wechselt Datum und Führung nach genau drei Tagen', async ({ generate, openView, page }) => {
    generate([januarWiedergabe(1, 'A', 2), januarWiedergabe(4, 'B', 3)], 'artists', '--seconds-per-day', '0.1',
      ...(file === lines ? ['--lines'] : []));
    const seek = await watchCanvas(page);
    await openView(file);
    expect((await seek(0.299)).leader).toBe('A');
    await expect(page.locator('#date')).toHaveText('03.01.2023');
    expect((await seek(0.3)).leader).toBe('B');
    await expect(page.locator('#date')).toHaveText('04.01.2023');
  });
}

test('Balken erscheinen ab der ersten Wiedergabe', async ({ generate, openView, page }) => {
  generate([januarWiedergabe(1, 'A', 2), januarWiedergabe(2, 'B', 3)], 'artists', '--seconds-per-day', '1');
  const seek = await watchCanvas(page);
  await openView(bars);
  expect((await seek(0.5)).bars).toEqual({ A: 2 });
  expect((await seek(1)).bars).toEqual({ A: 2, B: 3 });
});

function checkLines(frame: Frame, minutes: number[], names: string[]) {
  // Read the minute scale from the two lowest ticks in this frame.
  const [[, zero], [tick, level]] = frame.ticks;
  expect(frame.points).toHaveLength(minutes.length);
  frame.points.sort((a, b) => a - b).forEach((y, i) => {
    expect((zero - y) * tick / (zero - level)).toBeCloseTo(minutes[i], 7);
  });
  for (const y of [...frame.points, ...names.map(name => frame.names[name])]) {
    expect(y).toBeGreaterThanOrEqual(288);
    expect(y).toBeLessThanOrEqual(960);
  }
}

test('Linien zeigen den Rangwechsel auch zwischen zwei Tagen', async ({ generate, openView, page }) => {
  generate([januarWiedergabe(1, 'A', 2), januarWiedergabe(1, 'B', 1), januarWiedergabe(2, 'B', 19)], 'artists', '--lines', '--seconds-per-day', '1');
  const seek = await watchCanvas(page);
  await openView(lines);
  checkLines(await seek(0), [2, 1], ['A', 'B']);
  checkLines(await seek(0.5), [10.5, 2], ['A', 'B']);
  checkLines(await seek(1), [20, 2], ['A', 'B']);
});

test('Die ausgewählte Linie bleibt außerhalb der Top 30 sichtbar', async ({ generate, openView, page }) => {
  generate([januarWiedergabe(1, 'A', 2), januarWiedergabe(2, 'C', 1),
    ...Array.from({ length: 30 }, (_, i) => januarWiedergabe(3, 'Other ' + i, 3)),
    januarWiedergabe(4, 'C', 19)], 'artists', '--lines', '--seconds-per-day', '1');
  const seek = await watchCanvas(page);
  await openView(lines);
  checkLines(await seek(2.5), Array(30).fill(3), []);
  await page.getByRole('cell', { name: 'C', exact: true }).click();
  const focus = page.locator('#focusvalue');
  await expect(focus).toHaveText('C · 03.01.2023 · 1 Min.');
  checkLines(await seek(2.5), [10.5, ...Array(30).fill(3)], ['C']);
  checkLines(await seek(0.5), [2], ['A']);
  await expect(focus).toHaveText('C · 01.01.2023 · 0 Min.');
  checkLines(await seek(1), [2, 1], ['A', 'C']);
  checkLines(await seek(3), [20, ...Array(29).fill(3)], ['C']);
  await expect(focus).toHaveText('C · 04.01.2023 · 20 Min.');
  await page.getByRole('button', { name: 'Zurücksetzen' }).click();
  checkLines(await seek(3), [20, ...Array(29).fill(3)], ['C']);
});

test('Die Linie beginnt vor dem ersten Eintritt in die Top 30', async ({ generate, openView, page }) => {
  generate([januarWiedergabe(1, 'C', 1), ...Array.from({ length: 30 }, (_, i) => januarWiedergabe(1, 'Other ' + i, 3)),
    januarWiedergabe(2, 'C', 19)], 'artists', '--lines', '--seconds-per-day', '1');
  const seek = await watchCanvas(page);
  await openView(lines);
  await page.getByRole('cell', { name: 'C', exact: true }).click();
  checkLines(await seek(0), [...Array(30).fill(3), 1], ['C']);
  checkLines(await seek(1), [20, ...Array(29).fill(3)], ['C']);
});
