import type { Page } from '@playwright/test';

export async function login(page: Page, user: 'anna' | 'ben' | 'gesperrt') {
  await page.goto('/');
  await page.locator('input[autocomplete=username]').fill(user);
  const password = page.locator('input[type=password]');
  await password.fill('test-charts');
  await password.press('Enter');
  if (user !== 'gesperrt') await page.waitForURL('/');
}
