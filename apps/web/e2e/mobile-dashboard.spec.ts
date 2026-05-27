import { expect, test } from "@playwright/test";

import { gotoDashboard, openDashboardWorkspace } from "./dashboard_helpers";

test.describe("Mobile dashboard workspaces", () => {
  test("uses the mobile workspace selector and validates config in Settings", async ({ page }) => {
    await gotoDashboard(page);

    await expect(page.locator("[data-testid='dashboard-view-select']")).toBeVisible();
    await expect(page.locator(".dashboard-sidebar")).toBeHidden();

    await openDashboardWorkspace(page, "settings");

    const config = page.locator("#config");
    await expect(page.locator("[data-testid='settings-shortcuts']")).toBeVisible();
    await expect(page.locator("[data-testid='settings-shortcuts']")).toContainText("Settings Hub");
    await expect(page.locator("[data-testid='settings-shortcuts']")).toContainText("Dynamic Tools");
    await expect(config).toBeVisible();
    await expect(config).toContainText("Settings Hub");
    await expect(config).toContainText("web config UI");

    await page.getByRole("button", { name: "Validate Config" }).click();
    await expect(config).toContainText("Validate result: status=ok", { timeout: 15000 });
  });

  test("keeps partner and ops workspaces reachable on small screens", async ({ page }) => {
    await gotoDashboard(page, "partner");

    await expect(page.locator("#partner-planner-readiness")).toBeVisible();
    await expect(page.locator("#partner-routing")).toBeVisible();
    await expect(page.locator("#partner-routing")).toContainText("Partner Routing");

    await openDashboardWorkspace(page, "operations");

    await expect(page.locator("#safety")).toBeVisible();
    await expect(page.locator("#safety")).toContainText("Safety");
    await expect(page.locator("#exec-status")).toBeVisible();
  });

  test("shows provider models and dynamic tools without leaking secrets on mobile", async ({ page }) => {
    await gotoDashboard(page, "settings");

    await expect(page.locator("#provider-models")).toBeVisible();
    await expect(page.locator("#provider-models")).toContainText("Provider Models");
    await expect(page.locator("#dynamic-tools-panel")).toBeVisible();
    await expect(page.locator("#dynamic-tools-panel")).toContainText("Dynamic Tools");
    await expect(page.locator("body")).not.toContainText(/sk-[A-Za-z0-9]{20,}|ghp_[A-Za-z0-9]{20,}/);
  });
});