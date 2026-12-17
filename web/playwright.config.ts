import { defineConfig } from '@playwright/test';

process.env.COMPOSE_PROJECT_NAME ??= 'spotify-charts-test';

export default defineConfig({
  workers: 1,
  testDir: './tests',
  testMatch: '**/*.spec.ts',
  use: {
    baseURL: 'https://charts.localhost:8443',
    ignoreHTTPSErrors: true,
    channel: process.env.BROWSER_CHANNEL,
  },
});
