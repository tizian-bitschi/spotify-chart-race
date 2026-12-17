import type { Page } from '@playwright/test';
import { expect } from '@playwright/test';
import { readFileSync } from 'node:fs';
import { unzipSync } from 'fflate';

export async function upload(page: Page, buffer: Buffer) {
  await page.getByLabel('Spotify-ZIP').setInputFiles({
    name: 'spotify.zip', mimeType: 'application/zip', buffer,
  });
  const response = page.waitForResponse(r => new URL(r.url()).pathname === '/charts');
  await page.getByRole('button', { name: 'Auswertung starten' }).click();
  return response;
}

export async function submit(page: Page, buffer: Buffer) {
  const accepted = await upload(page, buffer);
  expect(accepted.status()).toBe(202);
  return accepted.headers().location;
}

export async function download(page: Page, job: string) {
  const link = page.locator(`a[href="${job}/download"]`);
  await expect(link).toBeVisible();
  const result = page.waitForEvent('download');
  await link.click();
  return unzipSync(readFileSync(await (await result).path()));
}
