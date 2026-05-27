import { defineConfig } from "@playwright/test";

const baseURL = "http://127.0.0.1:1420";
const dashboardPort = process.env.CORTEX_DASHBOARD_E2E_PORT ?? "8791";
const dashboardBaseURL = `http://127.0.0.1:${dashboardPort}`;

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
  webServer: [
    {
      command:
        `CORTEX_DATA_DIR=/tmp/cortex-desktop-playwright ` +
        `CORTEX_CONFIG_PATH=../../config/default-providers.json ` +
        `CORTEX_CLI_ENGINE_CONFIG_PATH=../../config/default-cli-engines.json ` +
        `../../scripts/safe-run.sh --label desktop-playwright-dashboard --timeout 3600 --log /tmp/desktop-playwright-dashboard.log -- ` +
        `cargo run --manifest-path ../../Cargo.toml --bin cortex -- dashboard serve --host 127.0.0.1 --port ${dashboardPort}`,
      url: `${dashboardBaseURL}/api/status`,
      reuseExistingServer: false,
      timeout: 300000,
    },
    {
      command: `CORTEX_DASHBOARD_PROXY_TARGET=${dashboardBaseURL} npm run dev`,
      url: baseURL,
      reuseExistingServer: false,
      timeout: 120000,
    },
  ],
  projects: [
    {
      name: "chromium",
      use: { browserName: "chromium" },
    },
  ],
});