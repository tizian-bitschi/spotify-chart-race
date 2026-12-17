import { execFileSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readFileSync, unlinkSync, writeFileSync } from 'node:fs';
import { delimiter, dirname, join } from 'node:path';
import type { Page } from '@playwright/test';
import { test, expect, overallLeaderRows, wiedergabe } from './fixture';

// Mount the project's template as HyperFrames does and seek the paused timeline.
async function mount(page: Page, folder: string, open: (path:string)=>Promise<void>, name: string) {
  await open(name + '/index.html');
  await page.evaluate(({ html, leaderRows }) => {
    const host = document.createElement('div');
    host.innerHTML = html;
    const scene = host.querySelector('template')!.content;
    const script = document.createElement('script');
    script.textContent = scene.querySelector('script')!.textContent;
    scene.querySelector('script')!.remove();
    const ctx = CanvasRenderingContext2D.prototype;
    const paint = ctx.fillText;
    ctx.fillText = function (...args) {
      const [text,x,y] = args;
      const d = this.canvas.dataset;
      if (text === 'TOP 10') d.labels = '';
      if (this.globalAlpha > 0) d.labels += ' ' + text;
      if (x === 720 && y === 271) d.day = text;
      if (x === 505 || leaderRows.includes(y)) d.leader = text;
      paint.apply(this,args);
    };
    document.querySelector('#race')!.append(scene,script);
  }, {
    html: readFileSync(join(folder, 'out', name, 'compositions/race.html'), 'utf8'),
    leaderRows: overallLeaderRows,
  });
  return (time:number)=>page.evaluate(t=>{
    const {race} = (window as any).__timelines;
    race.seek(t,false);
    const {day,leader,labels} = document.querySelector<HTMLCanvasElement>('#board')!.dataset;
    return {day,leader,labels:labels!,duration:race.duration()};
  },time);
}

test('Vorschau und Jahresprojekte behalten Kalender und Wertung', async ({page,folder,generate,openView})=>{
  generate([wiedergabe('2023-12-27','A','Alt',120000),wiedergabe('2024-01-05','B','Neu',180000)],
    'songs','--mode','all','--step','7');
  for(const name of ['preview','full']){
    const frame=await mount(page,folder,openView,name);
    expect(await frame(4.99)).toMatchObject({day:'31',leader:'Alt',duration:10});
    expect(await frame(5)).toMatchObject({day:'01',leader:'Alt'});
    expect(await frame(9.9)).toMatchObject({day:'05',leader:'Neu'});
  }
  const january=await mount(page,folder,openView,'2024');
  expect(await january(0)).toMatchObject({day:'01',leader:'Alt',duration:5});
  const december=await mount(page,folder,openView,'2023');
  expect(await december(4.9)).toMatchObject({day:'31',duration:5});
});

test('Neue Artists erscheinen ab ihrem ersten Hörtag im Film',async({page,folder,generate,openView})=>{
  generate([wiedergabe('2023-01-01','Alpha','A',1200000),wiedergabe('2023-01-02','Bravo','B',600000),
    wiedergabe('2023-01-02','Charlie','C',1800000)],'artists','--window','30','--seconds-per-day','1');
  const frame=await mount(page,folder,openView,'film');
  for(const time of [1.5,0.9]){
    const {labels}=await frame(time);
    expect(labels).toContain('Alpha');
    for(const name of ['Bravo','Charlie']) expect(labels.includes(name)).toBe(time===1.5);
  }
});

for(const mode of [[],['--lines']]){
  test('Gesamtwertung wechselt bei 0,3 s die Führung '+mode.join(''),async({page,folder,generate,openView})=>{
    generate([wiedergabe('2023-01-01','Alpha','A',120000),wiedergabe('2023-01-04','Bravo','B',180000)],
      'artists','--seconds-per-day','0.1',...mode);
    const frame=await mount(page,folder,openView,'film');
    expect((await frame(0.299)).leader).toBe('Alpha');
    expect((await frame(0.3)).leader).toBe('Bravo');
  });
}


test('Die Vorschau endet nach 60 Sekunden und enthält nur die verwendeten Songs', async ({page,folder,generate,openView}) => {
  generate([wiedergabe('2024-01-01','A','Alt'),wiedergabe('2024-03-01','B','Neu')], 'songs','--step','7');
  const frame = await mount(page,folder,openView,'preview');
  expect(await frame(59.99)).toMatchObject({day:'29',duration:60});
  expect(readFileSync(join(folder,'out','preview','compositions','race.html'),'utf8')).not.toContain('"title":"Neu"');
});

test('Leere Tage zeigen weiterhin die Artist-Wertung', async ({page,folder,generate,openView}) => {
  generate([wiedergabe('2023-11-29','A','Alt'),wiedergabe('2024-01-02','B','Neu')], 'artists','--window','30','--seconds-per-day','0.1');
  const frame = await mount(page,folder,openView,'film');
  const snapshot = await frame(3.35);
  expect(snapshot.day).toBe('01');
  expect(snapshot.labels).toContain('No listening');
  expect(snapshot.labels).toContain('SPOTIFY  /  ARTISTS');
});

function exportArtists(folder: string) {
  const script = join(folder, 'node_modules', 'hyperframes', 'bin', 'hyperframes.mjs');
  mkdirSync(dirname(script), { recursive: true });
  copyFileSync('tests/blank.mjs', script);
  const win = process.platform === 'win32';
  if (!win) {
    writeFileSync(join(folder, 'hyperframes'), '#!/bin/sh\nexec node "' + script + '" "$@"\n', { mode: 0o755 });
  }
  execFileSync(join(folder, win ? 'chart-race.exe' : 'chart-race'),
    ['export', 'out/charts.json', '--out', 'out/export', '--media', '.'],
    { cwd: folder, env: { ...process.env, PATH: folder + delimiter + process.env.PATH } });
}

function recording(folder: string, id: string) {
  execFileSync('ffmpeg', ['-v', 'error', '-f', 'lavfi', '-i', 'sine=duration=4', id + '.wav'], { cwd: folder });
}

test('Der Artist-Export beginnt im Januar am ersten Tag', async ({ generate, page, folder, openView }) => {
  const id = 'a'.repeat(22);
  recording(folder, id);
  generate([wiedergabe('2023-12-27', 'A', 'Song', 120000, id), wiedergabe('2024-01-05', 'A', 'Song', 60000, id)],
    'artists', '--window', '30', '--seconds-per-day', '0.1', '--media', '.');
  exportArtists(folder);
  const january = await mount(page, folder, openView, 'export/build/2024');
  expect((await january(0)).day).toBe('01');
});

test('Nur das aktuelle Porträt gelangt ins Jahresprojekt', async ({ generate, page, folder, openView }) => {
  const id = 'X'.repeat(22);
  const history = [
    ...['invalid', ...['A', 'B', 'C'].map(c => c.repeat(22)), id].map(
      key => wiedergabe('2024-01-01', 'A', 'Song', 60000, key)),
    wiedergabe('2024-01-01', 'B', 'Andere', 31000),
  ];
  recording(folder, id);
  const build = () => generate(history, 'artists', '--window', '30', '--seconds-per-day', '1', '--media', '.');
  const out = join(folder, 'out');
  const portraits = join(out, 'portraits');
  const film = join(out, 'film/assets');
  mkdirSync(portraits, { recursive: true });
  const png = await page.evaluate(() => document.createElement('canvas').toDataURL());
  const bytes = Buffer.from(png.split(',')[1], 'base64');
  writeFileSync(join(portraits, 'invalid.jpg'), 'invalid');
  writeFileSync(join(portraits, id + '.png'), bytes);
  build();
  const [a, b] = JSON.parse(readFileSync(join(out, 'charts.json'), 'utf8')).weeks[0].rows.map((row: { k: string }) => row.k);
  expect(readFileSync(join(film, a + '.png'))).toEqual(bytes);
  for (const key of [a, b]) writeFileSync(join(portraits, key + '.jpg'), 'old');
  build();
  for (const key of [a, b]) unlinkSync(join(portraits, key + '.jpg'));
  unlinkSync(join(portraits, id + '.png'));
  writeFileSync(join(portraits, id + '.jpg'), 'fallback');
  writeFileSync(join(portraits, a + '.webp'), 'alternate');
  writeFileSync(join(portraits, a + '.png'), bytes);
  build();
  await openView('30-Day-Artists.html');
  expect(await page.content()).toContain(png);
  expect(readFileSync(join(film, a + '.png'))).toEqual(bytes);
  writeFileSync(join(film, a + '.webp'), 'alternate');
  exportArtists(folder);
  const year = join(out, 'export/build/2024/assets');
  expect(readFileSync(join(year, a + '.png'))).toEqual(bytes);
  expect(existsSync(join(year, b + '.jpg'))).toBe(false);
  expect(readFileSync(join(film, b + '.jpg'), 'utf8')).toBe('old');
});
