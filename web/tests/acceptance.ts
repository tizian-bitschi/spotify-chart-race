import type { Page } from '@playwright/test';
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, historyZip } from '../../browser/fixture';
import { submit, download } from './jobs';
import { expectYearChangeFilm, yearChangeHistory } from './leader';

export const layouts = {
  Desktop: { width: 1280, height: 720 },
  Smartphone: { width: 360, height: 800 },
};

export async function exportFilms(signIn: () => Promise<Page>, folder: string) {
  const page = await signIn();
  await expect(page.getByLabel(/Gesamtfilm/)).toBeChecked();
  await page.getByLabel(/Jahresfilme/).check();
  await page.getByRole('checkbox', { name: /Song.*7/ }).check();
  const summary = page.getByRole('region', { name: 'Zusammenfassung' });
  await expect(summary).toContainText('2 Gesamtfilme');
  await expect(summary).toContainText('Je ein Film pro enthaltenem Jahr und Ansicht');
  const zip = historyZip(yearChangeHistory);
  console.log(zip.length, 'Byte ZIP,', Buffer.byteLength(JSON.stringify(yearChangeHistory)), 'Byte entpackt');
  const start = Date.now();
  const job = await submit(page, zip);
  await expect(page.getByRole('listitem').first()).toContainText('Filmproduktion · Rendering läuft', { timeout: 30000 });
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
    for (const name of ['Gesamtfilm', '2023', '2024'] as const) {
      const file = 'songs-' + days + '/' + name + '.mp4';
      const path = join(folder, name + '.mp4');
      writeFileSync(path, files[file]);
      expectYearChangeFilm(path, name);
      console.log(file, 'OK');
    }
  }
  return job;
}
