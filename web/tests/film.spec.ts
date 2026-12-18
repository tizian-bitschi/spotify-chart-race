import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, historyZip, wiedergabe } from '../../browser/fixture';
import { cancelJob, chooseFile, goToStep, submitDraft, download, test } from './jobs';
import { expectYearChangeFilm, yearChangeHistory } from './leader';
import { login } from './login';
import { web } from './web';

test('Abbruch beim Rendering entfernt Film, Arbeitsdateien und Renderprozesse', async ({ page }) => {
  test.setTimeout(90_000);
  web('test -f /app/media.mjs');
  await login(page, 'anna');
  const resources = () => web('cat /proc/[0-9]*/comm; find /tmp /root /dev/shm').trim().split('\n').sort();
  const before = resources();
  await chooseFile(page, historyZip([
    wiedergabe('2024-01-01', 'West', 'Welle', 60000, 'a'.repeat(22)),
    wiedergabe('2024-01-31', 'Ost', 'Flut', 120000, 'b'.repeat(22)),
  ]));
  const job = await submitDraft(page);
  const row = page.getByRole('region', { name: 'Meine Aufträge' }).getByRole('listitem').first();
  await expect(row).toContainText('Rendering', { timeout: 15000 });
  await expect(row).toContainText('Film 1 von 1');
  await expect.poll(() => web(
    'grep -al -- "--type=[r]enderer" /proc/[0-9]*/cmdline 2>/dev/null || true'
  ), { timeout: 45000 }).not.toBe('');
  await cancelJob(row);
  await expect(row).toContainText('Abgebrochen');
  expect(web(`ls -A ${job}`)).toBe('job.json\n');
  expect(resources()).toEqual(before);
});

for (const output of ['Gesamtfilm', 'Jahresfilme']) {
  test(output + ' · Songfilm wechselt Cover und Hörprobe zum Jahreswechsel', async ({ page, folder }) => {
    test.setTimeout(300_000);
    // Never send synthetic requests to Spotify.
    web('test -f /app/media.mjs');
    await login(page, 'anna');
    await chooseFile(page, historyZip(yearChangeHistory));
    const views = output === 'Jahresfilme' ? ['songs-30', 'songs-7'] : ['songs-30'];
    if (output === 'Jahresfilme') {
      await goToStep(page, 'Charts');
      await page.getByRole('checkbox', { name: /Song.*7/ }).check();
      await goToStep(page, 'Ausgabe');
      await page.getByLabel(/Jahresfilme/).check();
      await page.getByLabel(/Gesamtfilm/).uncheck();
      await goToStep(page, 'Prüfen');
      const summary = page.getByRole('region', { name: 'Zusammenfassung' });
      await expect(summary).not.toContainText('Gesamtfilm');
      await expect(summary).toContainText('Je ein Film pro enthaltenem Jahr und Ansicht');
    }
    const job = await submitDraft(page);
    const row = page.getByRole('region', { name: 'Meine Aufträge' }).getByRole('listitem').first();
    await expect(row).toContainText('Medien', { timeout: 15000 });
    await expect(row).toContainText('Rendering', { timeout: 15000 });
    await expect(row).toContainText(/Fertig|fehlgeschlagen/, { timeout: 240_000 });
    const files = await download(page, job);
    const names = output === 'Gesamtfilm' ? ['Gesamtfilm'] as const : ['2023', '2024'] as const;
    expect(Object.keys(files).sort()).toEqual(views.flatMap(view =>
      names.map(name => view + '/' + name + '.mp4')).sort());
    for (const view of views) {
      for (const name of names) {
        const path = join(folder, view + '-' + name + '.mp4');
        writeFileSync(path, files[view + '/' + name + '.mp4']);
        expectYearChangeFilm(path, name);
      }
    }
  });
}
