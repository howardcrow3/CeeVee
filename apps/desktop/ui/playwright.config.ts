import { defineConfig, devices } from '@playwright/test';

// A local Chromium can be pointed at with CEEVEE_E2E_CHROMIUM when `playwright install` is not available.
const executablePath = process.env.CEEVEE_E2E_CHROMIUM || undefined;

export default defineConfig({
  testDir: 'e2e',
  testMatch: '**/*.spec.ts',
  fullyParallel: true,
  retries: process.env.CI ? 1 : 0,
  reporter: process.env.CI ? [['github'], ['list']] : 'list',
  use: { baseURL: 'http://localhost:4173', trace: 'off', ...devices['Desktop Chrome'], launchOptions: { executablePath } },
  webServer: { command: 'pnpm build && pnpm exec vite preview --port 4173 --strictPort', url: 'http://localhost:4173', reuseExistingServer: !process.env.CI, timeout: 180_000 }
});
