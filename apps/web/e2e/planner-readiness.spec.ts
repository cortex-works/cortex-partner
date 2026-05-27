import { expect, test, type Page } from "@playwright/test";

import { gotoDashboard } from "./dashboard_helpers";

const pageSecretPattern = /SECRET_SHOULD_NOT_APPEAR|sk-[A-Za-z0-9]{20,}|ghp_[A-Za-z0-9]{20,}|AIza[0-9A-Za-z_-]{20,}/;
const copiedSecretPattern = /SECRET|API_KEY|sk-|ghp_|AIza/;

function humanWorkflow(workflow: string): string {
  return workflow.replace(/_/g, " ");
}

function budgetDecision(workflow: string) {
  return {
    max_input_tokens: 8000,
    reserved_output_tokens: 1200,
    tool_context_budget: 6800,
    used_tokens: 1280,
    omitted_tokens: 420,
    selected_items: [`${workflow}:diff-summary`, `${workflow}:risk-notes`],
    omitted_items: [`${workflow}:raw-search-output`],
    omitted_count: 1,
    compression_ratio: 0.24,
    reason: `Mock ${humanWorkflow(workflow)} budget for browser proof`,
  };
}

async function mockPlannerReadinessEndpoints(page: Page): Promise<void> {
  await page.route("**/api/partner/plan?**", async (route) => {
    const workflow = new URL(route.request().url()).searchParams.get("workflow") ?? "repo_summary";
    await route.fulfill({
      contentType: "application/json",
      body: JSON.stringify({
        ok: true,
        plan: {
          workflow_id: workflow,
          task_classification: `browser-proof-${workflow}`,
          mode: "hybrid",
          selected_tools: ["project.git.status", "project.search_text"],
          skipped_tools: ["project.read_file.full"],
          provider_recommendation: "MockProvider",
          model_recommendation: "mock-model",
          context_budget_tokens: 6800,
          estimated_input_tokens: 1280,
          expected_savings_tokens: 420,
          safety_notes: ["read-only browser proof", "no live provider calls"],
          reason: `Mock planner proof for ${humanWorkflow(workflow)}`,
          next_actions: ["Review plan", "Review budget", "Review route"],
        },
      }),
    });
  });

  await page.route("**/api/partner/budget?**", async (route) => {
    const workflow = new URL(route.request().url()).searchParams.get("workflow") ?? "repo_summary";
    const decision = budgetDecision(workflow);
    await route.fulfill({
      contentType: "application/json",
      body: JSON.stringify({
        ok: true,
        budget: {
          workflow_id: workflow,
          context_budget: {
            max_input_tokens: 8000,
            reserved_output_tokens: 1200,
            tool_context_budget: 6800,
          },
          budget_decision: decision,
          compact_context_pack: {
            workflow_id: workflow,
            budget: {
              max_input_tokens: 8000,
              reserved_output_tokens: 1200,
              tool_context_budget: 6800,
            },
            decision,
            items: [],
            safety_status: "read_only",
            raw_context_avoided_tokens: 420,
            compact_context_tokens: 1280,
            final_prompt_estimate_tokens: 2480,
            savings_estimate_percent: 38,
            workflow_ready_for_model: true,
          },
        },
      }),
    });
  });

  await page.route("**/api/partner/route?**", async (route) => {
    const workflow = new URL(route.request().url()).searchParams.get("workflow") ?? "repo_summary";
    await route.fulfill({
      contentType: "application/json",
      body: JSON.stringify({
        ok: true,
        route: {
          workflow_id: workflow,
          selected_provider: "MockProvider",
          selected_model: "mock-model",
          selected_mode: "hybrid",
          tools_first: true,
          reason: `Mock route proof for ${humanWorkflow(workflow)}`,
          fallback_chain: [
            { provider: "MockFallback", model: "mock-fallback-model", quality: "good", reason: "browser proof fallback" },
          ],
          rejected_candidates: [],
          budget_decision: budgetDecision(workflow),
        },
      }),
    });
  });
}

test.describe("Partner Planner Readiness browser proof", () => {
  test("clicks through planner workflow, refresh, and summary controls", async ({ page }) => {
    await mockPlannerReadinessEndpoints(page);

    await gotoDashboard(page, "partner");

    const panel = page.locator("#partner-planner-readiness");
    await expect(panel).toBeVisible();
    await expect(panel).toContainText("Partner Planner Readiness");
    await expect(panel).toContainText("read-only");
    await expect(panel).toContainText("no live provider calls");

    const workflowSelector = page.locator("[data-testid='partner-planner-workflow']");
    await expect(workflowSelector).toBeVisible();
    await workflowSelector.selectOption("diff_triage");

    const routeAfterRefresh = page.waitForResponse((response) =>
      response.url().includes("/api/partner/route?workflow=diff_triage") && response.ok(),
    );
    await page.locator("[data-testid='partner-planner-refresh']").click();
    await routeAfterRefresh;

    await expect(page.locator("[data-testid='partner-planner-plan-card']")).toBeVisible();
    await expect(page.locator("[data-testid='partner-planner-budget-card']")).toBeVisible();
    await expect(page.locator("[data-testid='partner-planner-route-card']")).toBeVisible();
    await expect(page.locator("[data-testid='partner-planner-summary-card']")).toBeVisible();
    const proofCard = page.locator("[data-testid='partner-planner-proof-status-card']");
    await expect(proofCard).toBeVisible();
    await expect(proofCard).toContainText("Planner Proof Status");
    await expect(proofCard).toContainText("mocked browser proof");
    await expect(proofCard).toContainText("Normal verify");
    await expect(proofCard).toContainText("./scripts/normal-proof-meta-audit.sh");
    await expect(proofCard).toContainText("./scripts/normal-verify.sh --fast --serial-rust");
    await expect(proofCard).toContainText("CORTEX_BIN=target/debug/cortex ./scripts/dashboard-context-api-proof.sh");
    await expect(proofCard).toContainText("CORTEX_BIN=target/debug/cortex ./scripts/dashboard-snapshot-api-proof.sh");
    await expect(proofCard).toContainText("CORTEX_BIN=target/debug/cortex ./scripts/mcp-resource-read-proof.sh");
    await expect(page.locator("[data-testid='partner-planner-copy-summary']")).toHaveText("Copy Compact Summary");
    await expect(panel).toContainText("Planner readiness loaded for diff triage.");

    const buttonTexts = await page.getByRole("button").allTextContents();
    expect(buttonTexts.join("\n")).not.toMatch(/execute real|start real/i);
    expect(await page.locator("body").textContent()).not.toMatch(pageSecretPattern);
  });

  test("copies compact summary and shows copied feedback", async ({ page }) => {
    await page.addInitScript(() => {
      Object.defineProperty(navigator, "clipboard", {
        configurable: true,
        value: {
          writeText: async (text: string) => {
            (globalThis as { __plannerCopiedText?: string }).__plannerCopiedText = text;
          },
        },
      });
    });

    await mockPlannerReadinessEndpoints(page);
    await gotoDashboard(page, "partner");

    const workflowSelector = page.locator("[data-testid='partner-planner-workflow']");
    await workflowSelector.selectOption("diff_triage");

    const routeAfterRefresh = page.waitForResponse((response) =>
      response.url().includes("/api/partner/route?workflow=diff_triage") && response.ok(),
    );
    await page.locator("[data-testid='partner-planner-refresh']").click();
    await routeAfterRefresh;

    await expect(page.locator("[data-testid='partner-planner-summary-card']")).toBeVisible();
    await page.locator("[data-testid='partner-planner-copy-summary']").click();
    await expect(page.locator("[data-testid='partner-planner-copy-feedback']")).toContainText("Copied compact summary.");

    const copiedText = await page.evaluate(() => (globalThis as { __plannerCopiedText?: string }).__plannerCopiedText ?? "");
    expect(copiedText).toContain("workflow: diff triage");
    expect(copiedText).toContain("mode: hybrid");
    expect(copiedText).toContain("selected provider / model: MockProvider / mock-model");
    expect(copiedText).toContain("budget used / cap: 1280 / 6800");
    expect(copiedText).toContain("fallback count: 1");
    expect(copiedText).not.toMatch(copiedSecretPattern);
  });

  test("stores and queries memory context against the real dashboard backend", async ({ page }) => {
    await gotoDashboard(page, "partner");

    const panel = page.locator("#partner-planner-readiness");
    await expect(panel).toBeVisible();
    await expect(panel).toContainText("Planner readiness loaded for repo summary.");

    const projectInput = page.locator("[data-testid='partner-planner-context-project']");
    const queryInput = page.locator("[data-testid='partner-planner-context-query']");
    const limitSelect = page.locator("[data-testid='partner-planner-context-limit']");
    const ingestButton = page.locator("[data-testid='partner-planner-context-ingest']");
    const queryButton = page.locator("[data-testid='partner-planner-context-query-run']");
    const results = page.locator("[data-testid='partner-planner-context-results']");
    const status = page.locator("[data-testid='partner-planner-context-status']");

    await projectInput.fill("browser-proof");
    await queryInput.fill("project");
    await limitSelect.selectOption("3");

    const ingestResponse = page.waitForResponse((response) =>
      response.url().includes("/api/context/ingest")
      && response.request().method() === "POST"
      && response.ok(),
    );
    await ingestButton.click();
    await ingestResponse;

    await expect(status).toContainText("Stored");
    await expect(results).toContainText("Stored Pack");
    await expect(results).toContainText("Selected capsules");

    const queryResponse = page.waitForResponse((response) =>
      response.url().includes("/api/context/query?") && response.ok(),
    );
    await queryButton.click();
    const queryPayload = await (await queryResponse).json();

    expect(queryPayload.hit_count).toBeGreaterThan(0);
    await expect(status).toContainText("Found");
    await expect(results).toContainText("Query Results");
    await expect(results).toContainText("score=");
    expect(await page.locator("body").textContent()).not.toMatch(pageSecretPattern);
  });
});
