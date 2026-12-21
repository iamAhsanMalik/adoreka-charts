import path from "node:path";
import { fileURLToPath } from "node:url";
import { defineConfig, devices } from "@playwright/test";

const configDir = path.dirname(fileURLToPath(import.meta.url));
const staticDir = process.env.PLAYWRIGHT_STATIC_DIR;
const port = Number(process.env.PORT || 8080);
const host = process.env.HOST || "127.0.0.1";

export default defineConfig({
  testDir: ".",
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  retries: process.env.CI ? 1 : 0,
  workers: process.env.CI ? 2 : undefined,
  reporter: process.env.CI ? [["list"], ["html"]] : "html",
  use: {
    baseURL: `http://${host}:${port}`,
    trace: "on-first-retry",
  },
  timeout: 30 * 1000,
  projects: [
    {
      name: "chromium",
      use: { ...devices["Desktop Chrome"] },
    },
    {
      name: "firefox",
      use: { ...devices["Desktop Firefox"] },
    },
    {
      name: "webkit",
      use: { ...devices["Desktop Safari"] },
      expect: {
        timeout: 15 * 1000,
      },
    },
  ],
  webServer: staticDir
    ? {
        cwd: configDir,
        command: "node serve-static.mjs",
        port,
        timeout: 30 * 1000,
        reuseExistingServer: !process.env.CI,
        stdout: "pipe",
      }
    : {
        cwd: path.join(configDir, "../preview"),
        command: "dx run --web --release",
        port,
        timeout: 10 * 60 * 1000,
        reuseExistingServer: !process.env.CI,
        stdout: "pipe",
      },
});
