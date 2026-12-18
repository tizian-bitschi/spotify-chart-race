import type { Locator, Page } from '@playwright/test';
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, historyZip } from '../../browser/fixture';
import { chooseFile, goToStep, submitDraft, download } from './jobs';
import { expectYearChangeFilm, yearChangeHistory } from './leader';

export const layouts = {
  Desktop: { width: 1280, height: 720 },
  Smartphone: { width: 360, height: 800 },
};

export async function tabTo(target: Locator) {
  for (let i = 0; i < 20 && !await target.evaluate(el => el === document.activeElement); i++)
    await target.page().keyboard.press('Tab');
  await expect(target).toBeFocused();
  await expect(target).toBeInViewport({ ratio: 1 });
}

export async function exportFilms(signIn: () => Promise<Page>, folder: string) {
  const page = await signIn();
  const zip = historyZip(yearChangeHistory);
  await chooseFile(page, zip);
  await goToStep(page, 'Charts');
  await page.getByRole('checkbox', { name: /Song.*7/ }).check();
  await goToStep(page, 'Ausgabe');
  await expect(page.getByLabel(/Gesamtfilm/)).toBeChecked();
  await page.getByLabel(/Jahresfilme/).check();
  await page.getByLabel(/HTML/).check();
  await page.getByLabel(/CSV/).check();
  await goToStep(page, 'Prüfen');
  const summary = page.getByRole('region', { name: 'Zusammenfassung' });
  await expect(summary).toContainText('2 Gesamtfilme');
  await expect(summary).toContainText('Je ein Film pro enthaltenem Jahr und Ansicht');
  console.log(zip.length, 'Byte ZIP,', Buffer.byteLength(JSON.stringify(yearChangeHistory)), 'Byte entpackt');
  const start = Date.now();
  const job = await submitDraft(page);
  const orders = page.getByRole('region', { name: 'Meine Aufträge' });
  await expect(orders.getByRole('listitem').first()).toContainText('Filmproduktion · Rendering läuft', { timeout: 30000 });
  await page.close();
  const again = await signIn();
  await again.getByRole('link', { name: 'Meine Aufträge' }).click();
  const row = again.getByRole('region', { name: 'Meine Aufträge' }).getByRole('listitem').first();
  await expect(row).toContainText(/Fertig|fehlgeschlagen/, { timeout: 600000 });
  await expect(row).toContainText('Fertig');
  console.log(Date.now() - start, 'ms vom Upload bis Fertig');
  const files = await download(again, job);
  await again.close();
  expect(Object.keys(files)).toHaveLength(10);
  for (const days of [7, 30]) {
    expect(files['songs-' + days + '/Songs.html'].length).toBeGreaterThan(0);
    expect(Buffer.from(files['songs-' + days + '/winners.csv']).toString()).toContain('Flut');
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
