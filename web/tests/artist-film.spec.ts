import { execFileSync } from 'node:child_process';
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, historyZip, test, wiedergabe } from '../../browser/fixture';
import { submit, download } from './jobs';
import { expectLeader } from './leader';
import { login } from './login';

test('Artist-Filme behalten die Dezemberwertung bis zum Führungswechsel im Januar', async ({ page, folder }) => {
  test.setTimeout(480_000);
  execFileSync('docker', ['compose', 'exec', '-T', 'web', 'test', '-f', '/app/media.py']);
  await login(page, 'anna');
  page.setDefaultTimeout(15000);
  await page.locator('[value=songs-30]').uncheck();
  for (const label of [/Artist-Top-10/, /Balken/, /Linien/, /MP4/]) await page.getByLabel(label).check();
  const job = await submit(page, historyZip([
    wiedergabe('2023-12-31', 'West', 'Welle', 120000, 'a'.repeat(22)),
    wiedergabe('2024-01-01', 'Ost', 'Flut', 60000, 'b'.repeat(22)),
    wiedergabe('2024-01-10', 'Ost', 'Flut', 120000, 'b'.repeat(22)),
  ]));
  await expect(page.getByRole('listitem').first()).toContainText(/Fertig|fehlgeschlagen/, { timeout: 450_000 });
  const files = await download(page, job);
  for (const view of ['artists-30', 'artists-bars', 'artists-lines']) {
    const path = join(folder, view + '.mp4');
    writeFileSync(path, files[view + '/Gesamtfilm.mp4']);
    const rolling = view === 'artists-30';
    const crop = rolling ? '260:520' : '142:1820';
    expectLeader(path, rolling ? '2' : '0.2', crop, 'West');
    expectLeader(path, rolling ? '4.55' : '1', crop, 'Ost');
  }
});
