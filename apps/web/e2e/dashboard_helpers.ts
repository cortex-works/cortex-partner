import type { Page } from "@playwright/test";

export type DashboardWorkspace = "overview" | "partner" | "settings" | "operations";

export async function waitForDashboardReady(page: Page): Promise<void> {
  await page.locator("#global-status").waitFor({ state: "visible" });
  await page
    .locator("#global-status")
    .filter({ hasText: "Dashboard data loaded." })
    .waitFor({ state: "visible", timeout: 15000 });
}

export async function openDashboardWorkspace(page: Page, workspace: DashboardWorkspace): Promise<void> {
  const panel = page.locator(`[data-dashboard-view='${workspace}']`);
  const isVisible = await panel.isVisible().catch(() => false);
  if (!isVisible) {
    await page.locator(`[data-dashboard-view-trigger='${workspace}']`).click();
  }
  await panel.waitFor({ state: "visible", timeout: 15000 });
}

export async function gotoDashboard(page: Page, workspace: DashboardWorkspace = "overview"): Promise<void> {
  await page.goto("/");
  await waitForDashboardReady(page);
  await openDashboardWorkspace(page, workspace);
}