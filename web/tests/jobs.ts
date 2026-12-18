import { web } from './web';
import { test as base } from '../../browser/fixture';
import type { Locator, Page, Response } from '@playwright/test';
import { expect } from '@playwright/test';
import { readFileSync } from 'node:fs';
import { unzipSync } from 'fflate';

export function advance(seconds: number) {
  web(`test -f /app/media.mjs
    echo $(($(cat /jobs/clock-offset) + ${seconds})) > /jobs/next-offset
    mv /jobs/next-offset /jobs/clock-offset`);
}

export const test = base.extend({
  page: async ({ page }, use) => {
    advance(3601);
    web('test -f /app/media.mjs && rm -f /media-cache/spotify-* && : > /media-requests');
    await use(page);
  },
});

export async function cancelJob(scope: Page | Locator) {
  await scope.getByRole('button', { name: 'Auftrag abbrechen' }).click();
  await scope.getByRole('button', { name: 'Abbruch bestätigen' }).click();
}

export async function goToStep(page: Page, name: 'Hörverlauf' | 'Charts' | 'Ausgabe' | 'Prüfen') {
  const back = page.getByRole('link', { name: /Zurück zum Entwurf/ });
  if (await back.isVisible()) await back.click();
  const steps = page.getByRole('navigation', { name: 'Schritte' });
  const target = steps.getByRole('button', { name, exact: true });
  for (const step of ['Charts', 'Ausgabe']) {
    if (await target.isEnabled()) break;
    await steps.getByRole('button', { name: step, exact: true }).click();
  }
  await target.click();
}

export async function chooseFile(page: Page, buffer: Buffer) {
  await goToStep(page, 'Hörverlauf');
  await page.getByLabel('Spotify-ZIP').setInputFiles({
    name: 'spotify.zip', mimeType: 'application/zip', buffer,
  });
}

export async function upload(page: Page, buffer: Buffer) {
  await chooseFile(page, buffer);
  return startUpload(page);
}

async function startUpload(page: Page) {
  await goToStep(page, 'Prüfen');
  const response = page.waitForResponse(r => new URL(r.url()).pathname === '/charts');
  await page.getByRole('button', { name: /(Film|Filme|Auswertung) starten/ }).click();
  return response;
}

export async function submit(page: Page, buffer: Buffer) {
  return acceptedLocation(await upload(page, buffer));
}

function acceptedLocation(accepted: Response) {
  expect(accepted.status()).toBe(202);
  return accepted.headers().location;
}

export async function submitData(page: Page, buffer: Buffer) {
  await chooseFile(page, buffer);
  await goToStep(page, 'Ausgabe');
  await page.getByLabel(/Gesamtfilm/).uncheck();
  await page.getByLabel(/HTML/).check();
  await page.getByLabel(/CSV/).check();
  return submitDraft(page);
}

export async function submitDraft(page: Page) {
  return acceptedLocation(await startUpload(page));
}

export async function download(page: Page, job: string, timeout = 5000) {
  const link = page.locator(`a[href="${job}/download"]`);
  await expect(link).toBeVisible({ timeout });
  const result = page.waitForEvent('download');
  await link.click();
  return unzipSync(readFileSync(await (await result).path()));
}
