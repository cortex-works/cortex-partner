import { expect, test } from "@playwright/test";

test.describe("Browser Controls Behavior", () => {
  test("Provider Models: mock API renders custom provider", async ({ page }) => {
    await page.route("**/api/models", (route) =>
      route.fulfill({
        contentType: "application/json",
        body: JSON.stringify({
          ok: true,
          providers: [
            {
              provider_id: "mock-provider",
              display_name: "MockProviderZ",
              key_present: true,
              auto_model_enabled: false,
              recommended_model: "mock-model",
              recommendation_reason: "test only",
              models: [
                { provider: "mock-provider", model: "mock-model", status: "available", quality: "good", notes: "test model" },
              ],
            },
          ],
        }),
      }),
    );
    await page.goto("/");
    await expect(page.locator("#provider-models")).toContainText("MockProviderZ");
  });

  test("Dynamic Tools: mock API renders custom tool", async ({ page }) => {
    await page.route("**/api/tools/dynamic", (route) =>
      route.fulfill({
        contentType: "application/json",
        body: JSON.stringify({
          ok: true,
          tools: [
            { tool_id: "mock.tool.read", display_name: "Mock Read Tool", safety_level: "readonly", enabled: true, mcp_exposed: true, provider_native_compatible: true },
            { tool_id: "mock.tool.mutate", display_name: "Mock Mutate", safety_level: "mutating_disabled", enabled: false, mcp_exposed: false, provider_native_compatible: false },
          ],
        }),
      }),
    );
    await page.goto("/");
    await expect(page.locator("#dynamic-tools-panel")).toContainText("mock.tool.read");
  });

  test("Partner Routing: mocked auto plan renders", async ({ page }) => {
    await page.route("**/api/partner/auto-select**", (route) =>
      route.fulfill({
        contentType: "application/json",
        body: JSON.stringify({
          ok: true,
          plan: { mode: "auto", use_case: "repo_summary", selected_provider: "MockAutoProvider", selected_model: "mock-model", reason: "mock test" },
        }),
      }),
    );
    await page.goto("/");
    await expect(page.locator("#partner-routing")).toContainText("MockAutoProvider");
  });

  test("Token Reduction: mocked 999→111 renders", async ({ page }) => {
    await page.route("**/api/partner/token-report", (route) =>
      route.fulfill({
        contentType: "application/json",
        body: JSON.stringify({
          ok: true,
          report: {
            scenarios: [{ scenario: "test", baseline_total_tokens: 999, optimized_total_tokens: 111, total_reduction_percent: 88, tool_count: 2, target_met: true }],
            avg_total_reduction: 88,
          },
        }),
      }),
    );
    await page.goto("/");
    await expect(page.locator("#token-reduction")).toContainText("999");
    await expect(page.locator("#token-reduction")).toContainText("111");
    await expect(page.locator("#token-reduction")).not.toContainText("773");
  });

  test("Provider Parity: mocked provider renders", async ({ page }) => {
    await page.route("**/api/partner/provider-parity", (route) =>
      route.fulfill({
        contentType: "application/json",
        body: JSON.stringify({
          ok: true,
          entries: [{ provider: "MockParityProvider", model: "mock", live_loop: "implemented", quality: "good", key_present: true, recommendation: "test" }],
        }),
      }),
    );
    await page.goto("/");
    await expect(page.locator("#provider-parity")).toContainText("MockParityProvider");
  });

  test("Security: SECRET_SHOULD_NOT_APPEAR not rendered", async ({ page }) => {
    await page.route("**/api/models", (route) =>
      route.fulfill({
        contentType: "application/json",
        body: JSON.stringify({
          ok: true,
          providers: [{ provider_id: "test", display_name: "Test", key_present: false, models: [{ provider: "test", model: "test", status: "available", quality: "good", notes: "SECRET_SHOULD_NOT_APPEAR" }] }],
        }),
      }),
    );
    await page.goto("/");
    await expect(page.locator("body")).not.toContainText("SECRET_SHOULD_NOT_APPEAR");
  });

  test("Security: no Execute Real button", async ({ page }) => {
    await page.goto("/");
    const buttons = page.getByRole("button");
    const count = await buttons.count();
    for (let i = 0; i < count; i++) {
      const text = await buttons.nth(i).textContent();
      expect(text).not.toMatch(/execute real|start real/i);
    }
  });
});
