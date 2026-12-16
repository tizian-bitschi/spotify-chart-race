import { defineConfig } from '@playwright/test';

export default defineConfig({
  testDir: './browser',
  use: { offline: true, channel: process.env.BROWSER_CHANNEL },
});
