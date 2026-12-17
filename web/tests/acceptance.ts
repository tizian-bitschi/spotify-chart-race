import type { Page } from '@playwright/test';
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, historyZip, wiedergabe } from '../../browser/fixture';
import { submit, download } from './jobs';
import { expectFilm, expectLeader } from './leader';

export const layouts = {
  Desktop: { width: 1280, height: 720 },
  Smartphone: { width: 360, height: 800 },
};

export async function exportFilms(signIn: () => Promise<Page>, folder: string) {
  const page = await signIn();
  await expect(page.getByLabel(/Gesamtfilm/)).toBeChecked();
  await page.getByLabel(/Jahresfilme/).check();
  await page.getByRole('checkbox', { name: /Song.*7/ }).check();
  const history = [
    wiedergabe('2023-12-31', 'West', 'Welle', 60000, 'a'.repeat(22)),
    wiedergabe('2024-01-01', 'Ost', 'Flut', 120000, 'b'.repeat(22)),
  ];
  const zip = historyZip(history);
  console.log(zip.length, 'Byte ZIP,', Buffer.byteLength(JSON.stringify(history)), 'Byte entpackt');
  const start = Date.now();
  const job = await submit(page, zip);
  await expect(page.getByRole('listitem').first()).toContainText('Rendering', { timeout: 30000 });
  await page.close();
  const again = await signIn();
  const row = again.getByRole('listitem').first();
  await expect(row).toContainText(/Fertig|fehlgeschlagen/, { timeout: 600000 });
  await expect(row).toContainText('Fertig');
  console.log(Date.now() - start, 'ms vom Upload bis Fertig');
  const files = await download(again, job);
  await again.close();
  expect(Object.keys(files)).toHaveLength(6);
  for (const days of [7, 30]) {
    for (const name of ['Gesamtfilm', '2023', '2024']) {
      const file = 'songs-' + days + '/' + name + '.mp4';
      const path = join(folder, name + '.mp4');
      writeFileSync(path, files[file]);
      expectFilm(path, name === 'Gesamtfilm' ? 26 : 13);
      expectLeader(path, '0.2', '260:520', name === '2024' ? 'Ost' : 'West');
      if (name === 'Gesamtfilm') expectLeader(path, '0.65', '260:520', 'Ost');
      console.log(file, 'OK');
    }
  }
  return job;
}
