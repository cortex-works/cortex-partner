import { defineConfig, devices } from "@playwright/test";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const repoRoot = resolve(here, "../..");
const baseURL = process.env.CORTEX_DASHBOARD_TEST_URL || "http://127.0.0.1:8791";

export default defineConfig({
  testDir: "./e2e",
  timeout: 30000,
  retries: 0,
  reporter: "list",
  use: {
    baseURL,
    screenshot: "off",
    trace: "off",
    video: "off",
  },
  webServer: {
    command: `cd ${repoRoot} && cargo build --release --bin cortex >/dev/null 2>&1 && (cd apps/web && npm run build >/dev/null 2>&1) && export CORTEX_DATA_DIR=$(mktemp -d) && export CORTEX_CONFIG_PATH=${repoRoot}/config/default-providers.json && ./target/release/cortex dashboard serve --host 127.0.0.1 --port 8791`,
    url: baseURL,
    reuseExistingServer: true,
    timeout: 120000,
  },
  projects: [
    {
      name: "chromium",
      testIgnore: /.*mobile-dashboard\.spec\.ts/,
      use: { browserName: "chromium" },
    },
    {
      name: "mobile-chromium",
      testMatch: /.*mobile-dashboard\.spec\.ts/,
      use: {
        browserName: "chromium",
        ...devices["Pixel 7"],
      },
    },
  ],
});
