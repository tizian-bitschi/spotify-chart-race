import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, historyZip, wiedergabe } from '../../browser/fixture';
import { submit, download, test } from './jobs';
import { expectFilm, expectLeader } from './leader';
import { login } from './login';
import { web } from './web';

test('Abbruch beim Rendering entfernt Film, Arbeitsdateien und Renderprozesse', async ({ page }) => {
  test.setTimeout(90_000);
  web('test -f /app/media.py');
  await login(page, 'anna');
  const resources = () => web('cat /proc/[0-9]*/comm; find /tmp /root /dev/shm').trim().split('\n').sort();
  const before = resources();
  const job = await submit(page, historyZip([
    wiedergabe('2024-01-01', 'West', 'Welle', 60000, 'a'.repeat(22)),
    wiedergabe('2024-01-31', 'Ost', 'Flut', 120000, 'b'.repeat(22)),
  ]));
  const row = page.getByRole('listitem').first();
  await expect(row).toContainText('Rendering', { timeout: 15000 });
  await expect.poll(() => web(
    'grep -al -- "--type=[r]enderer" /proc/[0-9]*/cmdline 2>/dev/null || true'
  ), { timeout: 45000 }).not.toBe('');
  await row.getByRole('button', { name: 'Abbrechen' }).click();
  await expect(row).toContainText('Abgebrochen');
  expect(web(`ls -A ${job}`)).toBe('job.json\n');
  expect(resources()).toEqual(before);
});

for (const output of ['Gesamtfilm', 'Jahresfilme']) {
  test(output + ' · Songfilm wechselt Cover und Hörprobe zum Jahreswechsel', async ({ page, folder }) => {
    test.setTimeout(300_000);
    // Never send synthetic requests to Spotify.
    web('test -f /app/media.py');
    await login(page, 'anna');
    if (output === 'Jahresfilme') {
      await page.getByLabel(/Gesamtfilm/).uncheck();
      await page.getByLabel(/Jahresfilme/).check();
    }
    const job = await submit(page, historyZip([
      wiedergabe('2023-12-31', 'West', 'Welle', 60000, 'a'.repeat(22)),
      wiedergabe('2024-01-01', 'Ost', 'Flut', 120000, 'b'.repeat(22)),
    ]));
    const row = page.getByRole('listitem').first();
    await expect(row).toContainText('Medien', { timeout: 15000 });
    await expect(row).toContainText('Rendering', { timeout: 15000 });
    await expect(row).toContainText(/Fertig|fehlgeschlagen/, { timeout: 240_000 });
    const files = await download(page, job);
    if (output === 'Gesamtfilm') {
      expect(Object.keys(files)).toEqual(['songs-30/Gesamtfilm.mp4']);
      const path = join(folder, 'film.mp4');
      writeFileSync(path, files['songs-30/Gesamtfilm.mp4']);
      expectFilm(path, 26);
      expectLeader(path, '0.2', '260:520', 'West');
      expectLeader(path, '0.65', '260:520', 'Ost');
      return;
    }
    expect(Object.keys(files).sort()).toEqual(['songs-30/2023.mp4', 'songs-30/2024.mp4']);
    for (const [year, leader] of [['2023', 'West'], ['2024', 'Ost']] as const) {
      const path = join(folder, year + '.mp4');
      writeFileSync(path, files['songs-30/' + year + '.mp4']);
      expectFilm(path, 13);
      expectLeader(path, '0.2', '260:520', leader);
    }
  });
}
