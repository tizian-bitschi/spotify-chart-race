import { defineConfig } from '@playwright/test';

export default defineConfig({
  workers: 1,
  testDir: './tests',
  use: {
    baseURL: 'https://charts.localhost:8443',
    ignoreHTTPSErrors: true,
    channel: process.env.BROWSER_CHANNEL,
  },
});
