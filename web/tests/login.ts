import type { Page } from '@playwright/test';

type User = 'anna' | 'ben' | 'gesperrt';

export async function login(page: Page, user: User) {
  await page.goto('/');
  await completeLogin(page, user);
}

export async function completeLogin(page: Page, user: User) {
  await page.locator('input[autocomplete=username]').fill(user);
  const password = page.locator('input[type=password]');
  await password.fill('test-charts');
  await password.press('Enter');
  if (user !== 'gesperrt') await page.waitForURL('/');
}
