import { execFileSync } from 'node:child_process';
import { expect, historyZip, wiedergabe } from '../../browser/fixture';
import { advance, chooseFile, download, goToStep, submit, test } from './jobs';
import { login } from './login';
import { web } from './web';

test('Anna erkennt beide Auswertungen und einen Altauftrag nach der Anmeldung wieder', async ({ page }) => {
  test.setTimeout(60_000);
  await login(page, 'anna');
  const history = historyZip([wiedergabe('2023-12-31', 'West', 'Welle', 120000),
    wiedergabe('2024-01-01', 'Ost', 'Flut')]);
  const checkbox = (name: RegExp) => page.getByRole('checkbox', { name });
  await chooseFile(page, history);
  await goToStep(page, 'Charts');
  await checkbox(/Song.*7 Tage/).check();
  await checkbox(/Song.*30 Tage/).uncheck();
  await goToStep(page, 'Ausgabe');
  await checkbox(/CSV/).check();
  await checkbox(/Gesamtfilm/).uncheck();
  const songs = await submit(page, history);
  const songHeading = /Song-Top-10 .*7 Tage.*CSV/;
  const artistHeading = /Linien.*HTML.*CSV/;
  const row = (name: RegExp) => page.getByRole('listitem').filter({ has: page.getByRole('heading', { name }) });
  await expect(row(songHeading)).toContainText('Fertig');

  await chooseFile(page, history);
  await goToStep(page, 'Charts');
  await checkbox(/Linien/).check();
  await checkbox(/Song.*7 Tage/).uncheck();
  await checkbox(/Song.*30 Tage/).uncheck();
  await goToStep(page, 'Ausgabe');
  await checkbox(/Gesamtfilm/).uncheck();
  await checkbox(/HTML/).check();
  await checkbox(/CSV/).check();
  const artists = await submit(page, history);
  await expect(row(artistHeading)).toContainText('Fertig');

  type Job = { url: string; created: string; views?: string[]; outputs?: string[] };
  const jobs = (): Promise<Job[]> => page.evaluate(async () => (await fetch('/jobs')).json());
  const before = await jobs();
  expect(before).toHaveLength(2);
  const song = before.find(item => item.url === songs)!;
  const artist = before.find(item => item.url === artists)!;
  expect(song).toMatchObject({ views: ['songs-7'], outputs: ['csv'], warnings: {} });
  expect(artist).toMatchObject({ views: ['artists-lines'], outputs: ['html', 'csv'], warnings: {} });

  // Simulate a job persisted by a version predating view and output keys.
  const legacy = { owner: 'anna', state: 'cancelled', warnings: {},
    created: new Date(Date.parse(song.created) - 60_000).toISOString(), finished: song.created };
  const path = '/jobs/' + 'a'.repeat(32);
  web(`mkdir ${path} && echo '${JSON.stringify(legacy)}' > ${path}/job.json`);
  execFileSync('docker', ['compose', 'restart', 'web']);
  await expect.poll(() => page.evaluate(async () => (await fetch('/jobs')).status)).toBe(200);
  await page.context().clearCookies();
  await login(page, 'anna');
  await page.getByRole('link', { name: 'Meine Aufträge' }).click();
  const restored = await jobs();
  expect(restored).toHaveLength(3);
  for (const [item, title] of [[song, songHeading], [artist, artistHeading]] as const) {
    const { url, views, outputs, created } = item;
    expect(restored).toContainEqual(expect.objectContaining({ url, views, outputs, created }));
    const time = await page.evaluate(date => new Date(date).toLocaleString('de-DE'), created);
    await expect(row(title)).toContainText(time);
    await expect(row(title).getByRole('link', { name: /ZIP herunterladen/ })).toHaveAttribute('href', url + '/download');
  }
  const time = await page.evaluate(date => new Date(date).toLocaleString('de-DE'), legacy.created);
  await expect(page.getByRole('heading', { name: 'Angenommen am ' + time, exact: true })).toBeVisible();

  const csv = await download(page, songs);
  expect(Object.keys(csv)).toEqual(['songs-7/winners.csv']);
  expect(new TextDecoder().decode(csv['songs-7/winners.csv'])).toContain(';West;Welle;');
  const lines = await download(page, artists);
  expect(Object.keys(lines).sort()).toEqual(['artists-lines/All-Time-Artists-Lines.html', 'artists-lines/Top-30.csv']);
  expect(new TextDecoder().decode(lines['artists-lines/Top-30.csv'])).toContain('1;West;2,00;1;1');

  await page.context().clearCookies();
  const other = await page.context().newPage();
  await login(other, 'ben');
  await other.close();
  // Zwei sichtbare Fenster können den Fokus ohne visibilitychange wechseln.
  await page.evaluate(() => window.dispatchEvent(new Event('focus')));
  await expect(page.getByRole('banner').getByText('ben')).toBeVisible();
  await page.getByRole('link', { name: 'Meine Aufträge', exact: true }).click();
  await expect(page.getByRole('listitem')).toHaveCount(0);
  await expect(page.getByRole('link', { name: /Zurück zum Entwurf/ })).toBeVisible();
  await expect(page.getByText('Keine Aufträge vorhanden.')).toBeVisible();
  await expect(page.getByText(/Die ZIP steht nach Fertigstellung eine Stunde/i)).toBeVisible();
  expect(await jobs()).toEqual([]);
  expect(await page.evaluate(async url => (await fetch(url)).status, songs + '/download')).toBe(404);

  advance(3601);
  await page.context().clearCookies();
  await login(page, 'anna');
  await page.getByRole('link', { name: 'Meine Aufträge' }).click();
  expect(await jobs()).toEqual([]);
  await expect(page.getByRole('listitem')).toHaveCount(0);
});
