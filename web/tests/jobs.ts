import { web } from './web';
import { test as base } from '../../browser/fixture';
import type { Locator, Page } from '@playwright/test';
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

export async function upload(page: Page, buffer: Buffer) {
  await page.getByLabel('Spotify-ZIP').setInputFiles({
    name: 'spotify.zip', mimeType: 'application/zip', buffer,
  });
  const response = page.waitForResponse(r => new URL(r.url()).pathname === '/charts');
  await page.getByRole('button', { name: /^(Film|Filme|Auswertung) starten$/ }).click();
  return response;
}

export async function submit(page: Page, buffer: Buffer) {
  const accepted = await upload(page, buffer);
  expect(accepted.status()).toBe(202);
  return accepted.headers().location;
}

export async function submitData(page: Page, buffer: Buffer) {
  await page.getByLabel(/Gesamtfilm/).uncheck();
  await page.getByLabel(/HTML/).check();
  await page.getByLabel(/CSV/).check();
  return submit(page, buffer);
}

export async function download(page: Page, job: string, timeout = 5000) {
  const link = page.locator(`a[href="${job}/download"]`);
  await expect(link).toBeVisible({ timeout });
  const result = page.waitForEvent('download');
  await link.click();
  return unzipSync(readFileSync(await (await result).path()));
}
