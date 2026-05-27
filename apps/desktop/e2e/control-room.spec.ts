import { expect, test } from "@playwright/test";

test.describe("Desktop control room browser preview", () => {
  test("loads overview with browser-preview runtime and config posture", async ({ page }) => {
    await page.goto("/");

    await expect(page.locator("[data-testid='control-room-root']")).toBeVisible();
    await expect(page.locator("[data-testid='runtime-mode-badge']")).toContainText("Browser preview");
    await expect(page.locator("[data-testid='overview-spotlight']")).toContainText("React shell");
    await expect(page.locator("[data-testid='overview-config-card']")).toContainText("Provider count");
    await expect(page.locator("[data-testid='action-status']")).toContainText("Loaded Browser preview data.");
  });

  test("validates config and keeps provider secrets redacted", async ({ page }) => {
    await page.goto("/");
    await page.locator("[data-testid='view-providers']").click();

    await expect(page.locator("[data-testid='providers-grid']")).toBeVisible();
    await page.locator("[data-testid='action-validate']").click();
    await expect(page.locator("[data-testid='action-status']")).toContainText("Config validated from Browser preview.");

    await expect(page.locator("body")).not.toContainText(/sk-[A-Za-z0-9_-]{20,}|ghp_[A-Za-z0-9_]{20,}/);
  });

  test("shows CLI engine posture, MCP launcher guidance, and diagnostics", async ({ page }) => {
    await page.goto("/");
    await page.locator("[data-testid='view-engines']").click();
    await expect(page.locator("[data-testid='engines-grid']")).toBeVisible();

    await page.locator("[data-testid='view-mcp']").click();
    await expect(page.locator("[data-testid='mcp-snippet']")).toContainText("./scripts/run-cortex-mcp.sh");

    await page.locator("[data-testid='action-export-diagnostics']").click();
    await expect(page.locator("[data-testid='diagnostics-json']")).toContainText("browser-preview");
  });
});