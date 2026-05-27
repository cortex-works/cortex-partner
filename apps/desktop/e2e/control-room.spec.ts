import { expect, test } from "@playwright/test";

test.describe("Desktop control room browser preview", () => {
  test("loads the redesigned shell without layout overflow", async ({ page }) => {
    await page.goto("/");

    await expect(page.locator("[data-testid='control-room-root']")).toBeVisible();
    await expect(page.locator("[data-testid='runtime-mode-badge']")).toContainText("Browser preview");
    await expect(page.locator("[data-testid='overview-spotlight']")).toContainText("Operator-ready shell");
    await expect(page.locator("[data-testid='overview-action-queue']")).toBeVisible();
    await expect(page.locator("[data-testid='overview-config-card']")).toContainText("Provider count");
    await expect(page.locator("[data-testid='action-status']")).toContainText("Loaded Browser preview data.");

    const hasHorizontalOverflow = await page.evaluate(() => document.body.scrollWidth > window.innerWidth);
    expect(hasHorizontalOverflow).toBe(false);
  });

  test("uses the providers workspace as a real config review surface", async ({ page }) => {
    await page.goto("/");
    await page.locator("[data-testid='view-providers']").click();

    await expect(page.locator("[data-testid='providers-grid']")).toBeVisible();
    await page.locator("[data-testid='providers-search']").fill("ollama");
    await expect(page.locator("[data-testid='providers-grid']")).toContainText("Ollama (Local)");
    await expect(page.locator("[data-testid='providers-grid']")).not.toContainText("Groq");
    await expect(page.locator("[data-testid='provider-detail-card']")).toContainText("Ollama (Local)");
    await expect(page.locator("[data-testid='provider-detail-card']")).toContainText("local only");
    await expect(page.locator("[data-testid='provider-model-card']")).toContainText("Provider preference");

    const modelSelect = page.locator("[data-testid='provider-model-select']");
    const originalModel = await modelSelect.inputValue();
    const nextModel = originalModel === "llama3.2" ? "qwen3" : "llama3.2";
    await modelSelect.selectOption(nextModel);
    await expect(page.locator("[data-testid='action-status']")).toContainText("Updated provider model for ollama_local.");
    await expect(page.locator("[data-testid='provider-model-card']")).toContainText(nextModel);

    const autoToggle = page.locator("[data-testid='provider-auto-model-toggle']");
    const initialAuto = await autoToggle.isChecked();
    await autoToggle.click();
    await expect(page.locator("[data-testid='action-status']")).toContainText(`Auto model ${initialAuto ? "disabled" : "enabled"} for ollama_local.`);

    await modelSelect.selectOption(originalModel || "");
    await expect(page.locator("[data-testid='action-status']")).toContainText(originalModel ? "Updated provider model for ollama_local." : "Cleared provider model for ollama_local.");

    await page.locator("[data-testid='action-validate']").click();
    await expect(page.locator("[data-testid='action-status']")).toContainText("Config validated from Browser preview.");

    await expect(page.locator("body")).not.toContainText(/sk-[A-Za-z0-9_-]{20,}|ghp_[A-Za-z0-9_]{20,}/);
  });

  test("uses engine, MCP, and diagnostics workspaces with live data", async ({ page }) => {
    await page.goto("/");
    await page.locator("[data-testid='view-engines']").click();
    await expect(page.locator("[data-testid='engines-grid']")).toBeVisible();
    await page.locator("[data-testid='engines-search']").fill("gemini");
    await expect(page.locator("[data-testid='engine-detail-card']")).toContainText("Gemini CLI");
    await expect(page.locator("[data-testid='engine-command-card']")).toContainText("gemini --version");

    await page.locator("[data-testid='view-mcp']").click();
    await page.locator("[data-testid='mcp-client-select']").selectOption("generic_stdio");
    await expect(page.locator("[data-testid='mcp-snippet']")).toContainText('"server"');
    await expect(page.locator("[data-testid='mcp-snippet']")).toContainText("./scripts/run-cortex-mcp.sh");

    await page.locator("[data-testid='action-export-diagnostics']").click();
    await expect(page.locator("[data-testid='diagnostics-json']")).toContainText("browser-preview");
    await expect(page.locator("[data-testid='diagnostics-json']")).toContainText("provider_actions_required");
  });

  test("uses the tools workspace as a live dynamic tool control surface", async ({ page }) => {
    await page.goto("/");
    await page.locator("[data-testid='view-tools']").click();

    await expect(page.locator("[data-testid='tools-grid']")).toBeVisible();
    await expect(page.locator("[data-testid='tool-detail-card']")).toContainText("project.files.list");

    await page.locator("[data-testid='tool-card-project.files.read']").click();
    await expect(page.locator("[data-testid='tool-detail-card']")).toContainText("project.files.read");
    await expect(page.locator("[data-testid='tool-enabled-toggle']")).toBeVisible();
  });
});