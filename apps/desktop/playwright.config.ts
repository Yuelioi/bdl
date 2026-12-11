import { defineConfig } from '@playwright/test';

const port = Number(process.env.BDL_BROWSER_PORT ?? 4173);
if (!Number.isInteger(port) || port < 1 || port > 65535) throw new Error('Invalid BDL_BROWSER_PORT');
const baseURL = `http://127.0.0.1:${port}`;

const productionPreview = process.env.BDL_BROWSER_PRODUCTION === '1';

export default defineConfig({
  // Functional browser checks; no screenshot baselines or visual acceptance.
  testDir: './tests/browser',
  fullyParallel: false,
  // Bound simultaneous workspaces now that feature suites run in separate files.
  workers: 3,
  retries: process.env.CI ? 1 : 0,
  reporter: process.env.CI ? 'github' : 'list',
  use: {
    baseURL,
    screenshot: 'only-on-failure',
    trace: 'retain-on-failure',
    locale: 'zh-CN',
    timezoneId: 'Asia/Shanghai',
    colorScheme: 'light',
    reducedMotion: 'reduce',
  },
  webServer: {
    command: productionPreview
      ? `pnpm exec vite preview --host 127.0.0.1 --port ${port} --strictPort`
      : `pnpm dev --host 127.0.0.1 --port ${port} --strictPort`,
    url: baseURL,
    reuseExistingServer: !process.env.CI && !productionPreview,
    timeout: 120_000,
  },
});
