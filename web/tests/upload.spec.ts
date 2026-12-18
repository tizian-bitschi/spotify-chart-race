import { writeFileSync } from 'node:fs';
import { once } from 'node:events';
import { request } from 'node:https';
import type { IncomingMessage } from 'node:http';
import type { Page } from '@playwright/test';
import { web } from './web';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';
import { zipSync } from 'fflate';
import { chooseFile, goToStep, submitDraft, download, submit, submitData, upload, test } from './jobs';
import { expect, historyZip, overallLeaderRows, songLabels, wiedergabe } from '../../browser/fixture';
import { login } from './login';

const smartphone = { width: 360, height: 800 };

async function chunkedUpload(page: Page) {
  const url = new URL('/charts?view=songs-30&output=csv', page.url());
  const cookies = await page.context().cookies(url.href);
  return request(url, {
    method: 'POST', hostname: '127.0.0.1', servername: url.hostname, rejectUnauthorized: false,
    headers: {
      Host: url.host, 'Content-Type': 'application/zip', 'Transfer-Encoding': 'chunked',
      Cookie: cookies.map(c => c.name + '=' + c.value).join('; '),
    },
  });
}

const uploads = () => web('find /jobs -maxdepth 1 -name "upload-*"').trim();

test('Während des Uploads gilt die Kontosperre, nach dem Abbruch ist der Platz frei', async ({ page }) => {
  await login(page, 'anna');
  const pending = await chunkedUpload(page);
  pending.on('error', () => {}); // The client aborts before receiving a response.
  try {
    pending.write(Buffer.alloc(65536));
    await expect.poll(uploads).not.toBe('');
    expect((await upload(page, Buffer.from('kaputt'))).status()).toBe(429);
    await expect(page.getByText(/Dein Upload läuft noch/)).toBeVisible();
  } finally {
    pending.destroy();
  }
  await expect.poll(uploads).toBe('');
  expect((await upload(page, Buffer.from('kaputt'))).status()).toBe(400);
});

test('Caddy überträgt 95.000.001 Byte ohne Content-Length und der nächste Auftrag gelingt', async ({ page }) => {
  await login(page, 'anna');
  const stream = await chunkedUpload(page);
  const response = once(stream, 'response');
  const block = Buffer.alloc(1_000_000);
  for (let i = 0; i < 95; i++) {
    if (!stream.write(block)) await once(stream, 'drain');
  }
  stream.end(Buffer.alloc(1));
  const [result] = await response as [IncomingMessage];
  result.setEncoding('utf8');
  let message = '';
  for await (const chunk of result) message += chunk;
  expect(result.statusCode).toBe(413);
  expect(result.headers['x-chart-error-field']).toBe('file');
  expect(message).toContain('95 MB');
  await expect.poll(uploads).toBe('');
  await download(page, await submitData(page, historyZip([wiedergabe('2024-01-01', 'West', 'Welle')])));
});

for (const [device, viewport] of [
  ['Desktop', { width: 1280, height: 720 }],
  ['Smartphone', smartphone],
] as const) {
  test(`Song-Top-10 offline mit 30 Tagen Zeitwertung auf dem ${device}`, async ({ page, folder }) => {
    await page.setViewportSize(viewport);
    await login(page, 'anna');
    await expect(page.getByLabel('Spotify-ZIP')).toBeVisible();
    const history = [
      wiedergabe('2024-01-01', 'West', 'Welle', 120000),
      wiedergabe('2024-01-02', 'Ost', 'Flut'),
      wiedergabe('2024-01-31', 'Ost', 'Flut', 90000),
    ];
    const files = await download(page, await submitData(page, historyZip(history)));
    expect(Object.keys(files)).toEqual(['songs-30/Songs.html', 'songs-30/winners.csv']);

    writeFileSync(join(folder, 'Songs.html'), files['songs-30/Songs.html']);
    const labels = await songLabels(page);
    await page.context().setOffline(true);
    await page.goto(pathToFileURL(join(folder, 'Songs.html')).href);
    await expect(page.locator('output')).toHaveText('2024-01-01');
    expect(await labels()).toEqual(expect.arrayContaining(['LAST 30 DAYS', 'Welle', '2.0 MIN']));
    await page.getByRole('slider').fill('1');
    await expect(page.locator('output')).toHaveText('2024-01-02');
    const secondDay = (await labels()).join('|');
    expect(secondDay).toContain('#1|2.0 MIN|Welle|West');
    expect(secondDay).toContain('Flut|Ost|1.0');
    await page.getByRole('slider').press('End');
    await expect(page.locator('output')).toHaveText('2024-01-31');
    expect((await labels()).join('|')).toContain('#1|2.5 MIN|Flut|Ost');
  });
}

test('Ein ungültiges ZIP erklärt den Fehler auf dem Smartphone', async ({ page }) => {
  await page.setViewportSize(smartphone);
  await login(page, 'ben');
  await page.getByLabel('Spotify-ZIP').setInputFiles({
    name: 'defekt.zip', mimeType: 'application/zip', buffer: Buffer.from('kaputt'),
  });
  await goToStep(page, 'Prüfen');
  const button = page.getByRole('button', { name: /starten/ });
  await button.click();
  await expect(page.getByRole('alert')).toContainText('erweiterten Hörverlauf');
  await expect(page.getByLabel('Spotify-ZIP ändern')).toBeFocused();
  await expect(page.getByLabel('Spotify-ZIP ändern')).toBeEnabled();
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(360);
});

test('Nach einem abgewiesenen ZIP gelingt die nächste Auswertung', async ({ page }) => {
  await login(page, 'anna');
  await upload(page, Buffer.from(zipSync({ 'video.json': new Uint8Array() })));
  await expect(page.getByRole('alert')).toContainText('Audio');
  await chooseFile(page, historyZip([wiedergabe('2024-01-01', 'West', 'Welle')]));
  await goToStep(page, 'Ausgabe');
  await page.getByLabel(/Gesamtfilm/).uncheck();
  await page.getByLabel(/HTML/).check();
  const job = await submitDraft(page);
  expect(Object.keys(await download(page, job))).toEqual(['songs-30/Songs.html']);
});

async function submitHtmlAndCsv(page: Page) {
  await goToStep(page, 'Ausgabe');
  await page.getByRole('button', { name: 'Nur CSV' }).click();
  await page.getByLabel(/HTML/).check();
  return submitDraft(page);
}

test('Alle fünf Ansichten liefern HTML und CSV getrennt im selben ZIP', async ({ page, folder }) => {
  await login(page, 'anna');
  const history = historyZip([wiedergabe('2023-12-31', 'West', 'Welle', 120000),
      wiedergabe('2024-01-01', 'Ost', 'Flut')]);
  await chooseFile(page, history);
  await goToStep(page, 'Charts');
  await expect(page.getByRole('checkbox', { name: /Song.*30/ })).toBeChecked();
  for (const name of [/Song.*7/, /Artist.*30 Tage/, /Balken/, /Linien/]) {
    await page.getByRole('checkbox', { name }).check();
  }
  const files = await download(page, await submitHtmlAndCsv(page));
  expect(web('cat /media-requests')).toBe('');
  await expect(page.getByRole('listitem').first()).not.toContainText('Tonspur');
  expect(Object.keys(files).sort()).toEqual([
    'songs-7/Songs.html', 'songs-7/winners.csv', 'songs-30/Songs.html', 'songs-30/winners.csv',
    'artists-30/30-Day-Artists.html', 'artists-30/Top-10.csv',
    'artists-bars/All-Time-Artists.html', 'artists-bars/Top-30.csv',
    'artists-lines/All-Time-Artists-Lines.html', 'artists-lines/Top-30.csv',
  ].sort());
  await page.addInitScript((leaderRows: number[]) => {
    const draw = CanvasRenderingContext2D.prototype.fillText;
    CanvasRenderingContext2D.prototype.fillText = function (...args) {
      if (leaderRows.includes(args[2])) this.canvas.dataset.leader = args[0];
      draw.apply(this, args);
    };
  }, overallLeaderRows);
  for (const [name, html] of [
    ['artists-bars', 'All-Time-Artists.html'], ['artists-lines', 'All-Time-Artists-Lines.html'],
  ]) {
    expect(new TextDecoder().decode(files[name + '/Top-30.csv'])).toContain('1;West;2,00;1;1');
    const file = join(folder, html);
    writeFileSync(file, files[name + '/' + html]);
    await page.goto(pathToFileURL(file).href);
    await page.getByRole('slider').fill('0');
    await expect(page.locator('#date')).toHaveText('31.12.2023');
    await expect(page.locator('canvas')).toHaveAttribute('data-leader', 'West');
    await page.getByRole('slider').press('End');
    await expect(page.locator('#date')).toHaveText('01.01.2024');
    await expect(page.locator('canvas')).toHaveAttribute('data-leader', 'West');
  }
});

test('Songfilter gelten nur für die gewählte Ansicht', async ({ page }) => {
  await page.setViewportSize(smartphone);
  await login(page, 'ben');
  const short = { ...wiedergabe('2024-01-01', 'West', 'Welle', 30000), ts: '2023-12-31T23:30:00Z' };
  const long = wiedergabe('2024-01-01', 'Ost', 'Flut', 240000);
  const history = historyZip([short, short, long, ...Array(3).fill({
      ...wiedergabe('2024-01-01', 'Nord', 'Wind'), platform: 'web',
    })]);
  await chooseFile(page, history);
  await goToStep(page, 'Charts');
  const settings = page.getByRole('button', { name: /Anpassen.*Song/ });
  await settings.click();
  await expect(page.getByLabel('Zeitzone').first()).toHaveValue('Europe/Berlin');
  await page.getByRole('combobox', { name: 'Wertung' }).first().selectOption('plays');
  await expect(page.getByLabel('Höchstens')).toBeDisabled();
  await page.getByRole('button', { name: 'Plattformen erkennen' }).click();
  await page.getByRole('checkbox', { name: 'web', exact: true }).check();
  await page.getByRole('button', { name: 'Übernehmen' }).click();
  await page.getByRole('checkbox', { name: /Song.*7/ }).check();
  await page.getByRole('button', { name: /Anpassen.*Song.*7 Tage/ }).click();
  await page.getByLabel('Höchstens').last().fill('1');
  await page.getByRole('button', { name: 'Übernehmen' }).click();
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(360);
  const files = await download(page, await submitHtmlAndCsv(page));
  const winners = (name: string) => new TextDecoder().decode(files[name + '/winners.csv']);
  expect(winners('songs-30')).toContain(';West;Welle;');
  expect(winners('songs-30')).not.toContain(';Nord;Wind;');
  expect(winners('songs-7')).toContain(';Nord;Wind;');
});

test('Eine unbekannte Zeitzone wird vor der Auftragsannahme erklärt', async ({ page }) => {
  await login(page, 'anna');
  const history = historyZip([wiedergabe('2024-01-01', 'West', 'Welle')]);
  await chooseFile(page, history);
  await goToStep(page, 'Charts');
  await page.getByRole('button', { name: /Anpassen.*Song/ }).click();
  const zone = page.getByLabel('Zeitzone');
  await zone.fill('Europe/Atlantis');
  await page.getByRole('button', { name: 'Übernehmen' }).click();
  await expect(zone).toBeFocused();
  await expect(page.getByText(/Unbekannte Zeitzone/)).toBeVisible();
  await zone.fill('America/New_York');
  await page.getByRole('button', { name: 'Übernehmen' }).click();
  await submitHtmlAndCsv(page);
});

test('Ohne Ansicht ist kein Upload möglich', async ({ page }) => {
  await login(page, 'anna');
  const history = historyZip([wiedergabe('2024-01-01', 'West', 'Welle')]);
  await chooseFile(page, history);
  await goToStep(page, 'Charts');
  await page.getByRole('checkbox', { name: /Song.*30/ }).uncheck();
  await expect(page.getByRole('button', { name: /Weiter zur Ausgabe/ })).toBeDisabled();
  await expect(page.getByRole('group', { name: 'Ansichten' })).toContainText('mindestens eine Ansicht');
  await page.getByRole('checkbox', { name: /Linien/ }).check();
  await expect(page.getByRole('button', { name: /Weiter zur Ausgabe/ })).toBeEnabled();
});

test('Der Server lehnt unzulässige Kombinationen ab', async ({ page }) => {
  await login(page, 'ben');
  for (const query of ['view=songs-7&output=csv&songs-7.zone=Europe/Atlantis', 'output=csv', 'view=songs-7', 'view=songs-7&output=unknown',
    'view=artists-7&output=csv', 'view=toString&output=csv', 'view=songs-7&view=songs-7&output=csv',
    'view=artists-bars&output=csv&artists-bars.ranking=plays', 'view=songs-7&output=csv&songs-7.ranking=plays&songs-7.cap=1']) {
    const data = [...historyZip([wiedergabe('2024-01-01', 'West', 'Welle')])];
    const status = await page.evaluate(async ({ query, data }) => {
      const response = await fetch('/charts?' + query, {
        method: 'POST', headers: { 'Content-Type': 'application/zip' }, body: new Uint8Array(data),
      });
      return response.status;
    }, { query, data });
    expect(status, query).toBe(400);
  }
});

test('Nur der Gesamtfilm ist vorausgewählt und mindestens eine Ausgabe ist Pflicht', async ({ page }) => {
  await login(page, 'anna');
  const history = historyZip([wiedergabe('2024-01-01', 'West', 'Welle')]);
  await chooseFile(page, history);
  await goToStep(page, 'Ausgabe');
  const film = page.getByLabel(/Gesamtfilm/);
  await expect(film).toBeChecked();
  await film.uncheck();
  const start = page.getByRole('button', { name: /Auswahl prüfen/ });
  await expect(start).toBeDisabled();
  await expect(page.getByRole('group', { name: 'Ausgaben' })).toContainText('mindestens eine Ausgabe');
  await page.getByLabel(/CSV/).check();
  await expect(start).toBeEnabled();
  const job = await submitDraft(page);
  expect(Object.keys(await download(page, job))).toEqual(['songs-30/winners.csv']);
  expect(web('cat /media-requests')).toBe('');
});

test('Song-Tagesstände am 31. Januar und Hörpause im kurzen Fenster', async ({ page, folder }) => {
  await login(page, 'anna');
  const history = historyZip([
    wiedergabe('2024-01-02', 'Ost', 'Schnee', 2160000),
    wiedergabe('2024-01-02', 'West', 'Flut', 240000),
    wiedergabe('2024-01-31', 'Ost', 'Schnee', 360000),
    wiedergabe('2024-01-31', 'West', 'Flut', 1200000),
  ]);
  await chooseFile(page, history);
  await goToStep(page, 'Charts');
  await page.getByRole('button', { name: /Beispiel ansehen.*Song.*7 Tage/ }).press('Enter');
  await page.getByRole('checkbox', { name: /Song.*7/ }).press('Space');
  const files = await download(page, await submitHtmlAndCsv(page));
  const labels = await songLabels(page);
  for (const days of [7, 30]) {
    const csv = new TextDecoder().decode(files['songs-' + days + '/winners.csv']);
    const titles = csv.trim().split(/\r?\n/).slice(1).map(row => row.split(';')[2]);
    expect(titles).toEqual(days === 7 ? ['Schnee', 'Flut'] : ['Schnee']);
    const file = join(folder, days + '.html');
    writeFileSync(file, files['songs-' + days + '/Songs.html']);
    await page.goto(pathToFileURL(file).href);
    const day = page.getByRole('slider');
    if (days === 7) {
      await day.fill('7');
      await expect(page.locator('output')).toHaveText('2024-01-09');
      expect(await labels()).toContain('No listening');
    }
    await day.press('End');
    await expect(page.locator('output')).toHaveText('2024-01-31');
    const chart = (await labels()).join('|');
    expect(chart).toMatch(days === 7
      ? /20\.0 MIN\|Flut\|West.*\|Schnee\|Ost\|6\.0/
      : /42\.0 MIN\|Schnee\|Ost.*\|Flut\|West\|24\.0/);
  }
});

test('Artist-Endstände zählen beide Songs von Ost und nur insgesamt auch West', async ({ page, folder }) => {
  await login(page, 'anna');
  const history = historyZip([
    wiedergabe('2024-01-01', 'West', 'Tau', 1200000),
    wiedergabe('2024-01-31', 'Ost', 'Schnee', 180000),
    wiedergabe('2024-01-31', 'Ost', 'Eis', 240000),
  ]);
  await chooseFile(page, history);
  await goToStep(page, 'Charts');
  for (const name of [/Song.*7/, /Artist-Top/, /Balken/, /Linien/]) {
    await page.getByRole('checkbox', { name }).press('Space');
  }
  const files = await download(page, await submitHtmlAndCsv(page));
  expect(Object.keys(files)).toHaveLength(10);
  for (const artist of ['artists-30', 'artists-bars', 'artists-lines']) {
    const windowed = artist === 'artists-30';
    const csv = new TextDecoder().decode(files[artist + (windowed ? '/Top-10.csv' : '/Top-30.csv')]);
    expect(csv.trim().split(/\r?\n/).slice(1)).toEqual(windowed
      ? ['1;Ost;7,00;2;2'] : ['1;West;20,00;1;1', '2;Ost;7,00;2;2']);
    const html = Object.keys(files).find(key => key.startsWith(artist + '/') && key.endsWith('.html'))!;
    const file = join(folder, artist + '.html');
    writeFileSync(file, files[html]);
    await page.goto(pathToFileURL(file).href);
    await page.getByRole('slider').press('End');
    await expect(page.getByRole('cell')).toHaveText(windowed
      ? ['1', 'Ost', '7', '2', '2']
      : ['1', 'West', '20', '1', '1', '2', 'Ost', '7', '2', '2']);
  }
});
