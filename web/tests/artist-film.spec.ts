import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, historyZip, wiedergabe } from '../../browser/fixture';
import { chooseFile, goToStep, submitDraft, download, test } from './jobs';
import { expectFilm, expectLeader } from './leader';
import { login } from './login';
import { web } from './web';

test('Artist-Filme behalten die Dezemberwertung bis zum Führungswechsel im Januar', async ({ page, folder }) => {
  test.setTimeout(480_000);
  web('test -f /app/media.mjs');
  await login(page, 'anna');
  page.setDefaultTimeout(15000);
  await chooseFile(page, historyZip([
    wiedergabe('2023-12-29', 'West', 'Welle', 120000, 'a'.repeat(22)),
    wiedergabe('2024-01-01', 'Ost', 'Flut', 60000, 'b'.repeat(22)),
    wiedergabe('2024-01-10', 'Ost', 'Flut', 120000, 'b'.repeat(22)),
  ]));
  await goToStep(page, 'Charts');
  await page.getByRole('checkbox', { name: /Song.*30 Tage/ }).uncheck();
  for (const label of [/Artist-Top-10/, /Balken/, /Linien/]) await page.getByRole('checkbox', { name: label }).check();
  await goToStep(page, 'Ausgabe');
  for (const label of [/Jahresfilme/, /CSV/]) await page.getByRole('checkbox', { name: label }).check();
  const job = await submitDraft(page);
  const files = await download(page, job, 450_000);
  await expect(page.getByRole('region', { name: /Medienhinweise/ })).toHaveCount(0);
  const views = ['artists-30', 'artists-bars', 'artists-lines'];
  expect(Object.keys(files).sort()).toEqual(views.flatMap(view =>
    ['Gesamtfilm.mp4', '2023.mp4', '2024.mp4', view === 'artists-30' ? 'Top-10.csv' : 'Top-30.csv']
      .map(file => view + '/' + file)).sort());
  for (const view of views) {
    const path = join(folder, view + '.mp4');
    writeFileSync(path, files[view + '/Gesamtfilm.mp4']);
    const rolling = view === 'artists-30';
    const crop = rolling ? '260:520' : '142:1820';
    expectLeader(path, rolling ? '2' : '0.2', crop, 'West');
    expectLeader(path, rolling ? '5.4' : '1', crop, 'Ost');
    // Rolling: 13 days at 3/7 s, first 3 days round up, total rounds to nearest.
    // Overall: 13 days plus 67 for the final standings at 0.06 s.
    expectFilm(path, rolling ? 167 : 144);
    for (const year of ['2023', '2024']) {
      const part = join(folder, view + year + '.mp4');
      writeFileSync(part, files[view + '/' + year + '.mp4']);
      if (year === '2023') {
        expectFilm(part, rolling ? 39 : 6);
      } else {
        expectFilm(part, rolling ? 128 : 138);
        expectLeader(part, rolling ? '0.7' : '0.2', crop, 'West');
        expectLeader(part, rolling ? '4.1' : '1', crop, 'Ost');
      }
    }
  }
});
