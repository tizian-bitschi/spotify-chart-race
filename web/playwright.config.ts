import { defineConfig } from '@playwright/test';

export default defineConfig({
  testDir: './tests',
  use: {
    baseURL: 'https://charts.localhost:8443',
    ignoreHTTPSErrors: true,
    channel: process.env.BROWSER_CHANNEL,
  },
});
