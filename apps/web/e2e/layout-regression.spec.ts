import { expect, test, type Page } from "@playwright/test";

import { gotoDashboard } from "./dashboard_helpers";

async function expectBoundedDashboardLayout(page: Page): Promise<void> {
  const metrics = await page.evaluate(() => {
    const activeView = document.querySelector<HTMLElement>("[data-dashboard-view].is-active");
    const scrollArea = activeView?.querySelector<HTMLElement>(".workspace-scroll");
    return {
      bodyScrollHeight: document.body.scrollHeight,
      documentScrollHeight: document.documentElement.scrollHeight,
      documentScrollWidth: document.documentElement.scrollWidth,
      viewportHeight: window.innerHeight,
      viewportWidth: window.innerWidth,
      scrollAreaClientHeight: scrollArea?.clientHeight ?? 0,
      scrollAreaScrollHeight: scrollArea?.scrollHeight ?? 0,
    };
  });

  expect(metrics.bodyScrollHeight).toBeLessThanOrEqual(metrics.viewportHeight + 4);
  expect(metrics.documentScrollHeight).toBeLessThanOrEqual(metrics.viewportHeight + 4);
  expect(metrics.documentScrollWidth).toBeLessThanOrEqual(metrics.viewportWidth + 4);
  expect(metrics.scrollAreaClientHeight).toBeGreaterThan(240);
  expect(metrics.scrollAreaScrollHeight).toBeLessThan(3600);
}

test.describe("Dashboard layout regression", () => {
  test("settings workspace stays inside a bounded admin shell", async ({ page }) => {
    await gotoDashboard(page, "settings");
    await expectBoundedDashboardLayout(page);
  });

  test("partner workspace keeps long planner content inside panels", async ({ page }) => {
    await gotoDashboard(page, "partner");
    await expectBoundedDashboardLayout(page);
  });
});
