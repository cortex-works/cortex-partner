import { expect, test } from "@playwright/test";

import { gotoDashboard } from "./dashboard_helpers";

test.describe("Browser Controls Behavior", () => {
  test("Provider Models: selection POST and DELETE requests are correct", async ({ page }) => {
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
              recommended_model: "mock-model-a",
              recommendation_reason: "test only",
              models: [
                { provider: "mock-provider", model: "mock-model-a", status: "available", quality: "good", notes: "test model" },
                { provider: "mock-provider", model: "mock-model-b", status: "available", quality: "good", notes: "test model" },
              ],
            },
          ],
        }),
      }),
    );

    await page.route("**/api/models/mock-provider/selected", (route) =>
      route.fulfill({
        contentType: "application/json",
        body: JSON.stringify({ ok: true }),
      }),
    );

    await gotoDashboard(page, "settings");
    await expect(page.locator("#provider-models")).toContainText("MockProviderZ");

    const selector = page.locator("[data-testid='model-select-mock-provider']");
    const postRequest = page.waitForRequest((request) =>
      request.method() === "POST" && request.url().includes("/api/models/mock-provider/selected"),
    );
    await selector.selectOption("mock-model-b");
    const selectedRequest = await postRequest;
    expect(selectedRequest.postDataJSON()).toEqual({ model_id: "mock-model-b" });

    const deleteRequestPromise = page.waitForRequest((request) =>
      request.method() === "DELETE" && request.url().includes("/api/models/mock-provider/selected"),
    );
    await selector.selectOption("");
    const deleteRequest = await deleteRequestPromise;
    expect(deleteRequest.postData()).toBeNull();
  });

  test("Provider Models: auto toggle POST body is correct", async ({ page }) => {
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
              recommended_model: "mock-model-a",
              recommendation_reason: "test only",
              models: [
                { provider: "mock-provider", model: "mock-model-a", status: "available", quality: "good", notes: "test model" },
              ],
            },
          ],
        }),
      }),
    );

    await page.route("**/api/models/mock-provider/auto", (route) =>
      route.fulfill({
        contentType: "application/json",
        body: JSON.stringify({ ok: true }),
      }),
    );

    await gotoDashboard(page, "settings");
    const toggle = page.locator("[data-testid='auto-toggle-mock-provider']");
    const requestPromise = page.waitForRequest((request) =>
      request.method() === "POST" && request.url().includes("/api/models/mock-provider/auto"),
    );
    await toggle.check();
    const request = await requestPromise;
    expect(request.postDataJSON()).toEqual({ enabled: true });
  });

  test("Dynamic Tools: toggle POST body is correct", async ({ page }) => {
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

    await page.route("**/api/tools/dynamic/mock.tool.read/enabled", (route) =>
      route.fulfill({
        contentType: "application/json",
        body: JSON.stringify({ ok: true }),
      }),
    );

    await gotoDashboard(page, "settings");
    await expect(page.locator("#dynamic-tools-panel")).toContainText("mock.tool.read");

    const toggle = page.locator("[data-testid='tool-toggle-mock-tool-read']");
    const requestPromise = page.waitForRequest((request) =>
      request.method() === "POST" && request.url().includes("/api/tools/dynamic/mock.tool.read/enabled"),
    );
    await toggle.uncheck();
    const request = await requestPromise;
    expect(request.postDataJSON()).toEqual({ enabled: false });
  });

  test("Partner Routing: hybrid plan request is issued", async ({ page }) => {
    await page.route("**/api/partner/auto-select**", (route) =>
      route.fulfill({
        contentType: "application/json",
        body: JSON.stringify({
          ok: true,
          plan: { mode: "auto", use_case: "repo_summary", selected_provider: "AutoProvider", selected_model: "auto-model", reason: "auto mock" },
        }),
      }),
    );

    await page.route("**/api/partner/hybrid-plan**", (route) =>
      route.fulfill({
        contentType: "application/json",
        body: JSON.stringify({
          ok: true,
          plan: { mode: "hybrid", use_case: "provider_report", selected_provider: "MockHybridProvider", selected_model: "mock-model", reason: "mock test" },
        }),
      }),
    );
    await gotoDashboard(page, "partner");
    await page.locator("[data-testid='routing-mode']").selectOption("hybrid");
    await page.locator("[data-testid='routing-use-case']").selectOption("provider_report");

    const requestPromise = page.waitForRequest((request) =>
      request.method() === "GET" && request.url().includes("/api/partner/hybrid-plan"),
    );
    await page.locator("[data-testid='routing-refresh']").click();
    const request = await requestPromise;
    expect(request.url()).toContain("use_case=provider_report");
    await expect(page.locator("#partner-routing")).toContainText("MockHybridProvider");
  });

  test("Token Reduction: refresh issues report request", async ({ page }) => {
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
    await gotoDashboard(page, "partner");

    const requestPromise = page.waitForRequest((request) =>
      request.method() === "GET" && request.url().includes("/api/partner/token-report"),
    );
    await page.locator("[data-testid='token-refresh']").click();
    await requestPromise;

    await expect(page.locator("#token-reduction")).toContainText("999");
    await expect(page.locator("#token-reduction")).toContainText("111");
    await expect(page.locator("#token-reduction")).not.toContainText("773");
  });

  test("Provider Parity: refresh issues parity request", async ({ page }) => {
    await page.route("**/api/partner/provider-parity", (route) =>
      route.fulfill({
        contentType: "application/json",
        body: JSON.stringify({
          ok: true,
          entries: [{ provider: "MockParityProvider", model: "mock", live_loop: "implemented", quality: "good", key_present: true, recommendation: "test" }],
        }),
      }),
    );
    await gotoDashboard(page, "partner");

    const requestPromise = page.waitForRequest((request) =>
      request.method() === "GET" && request.url().includes("/api/partner/provider-parity"),
    );
    await page.locator("[data-testid='parity-refresh']").click();
    await requestPromise;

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
    await gotoDashboard(page, "settings");
    await expect(page.locator("body")).not.toContainText("SECRET_SHOULD_NOT_APPEAR");
  });

  test("Security: no Execute Real button", async ({ page }) => {
    await gotoDashboard(page);
    const buttons = page.getByRole("button");
    const count = await buttons.count();
    for (let i = 0; i < count; i++) {
      const text = await buttons.nth(i).textContent();
      expect(text).not.toMatch(/execute real|start real/i);
    }
  });
});
