import type { PartnerBudget, PartnerPlan, PartnerRoute } from "./types";

type PlannerTone = "neutral" | "accent" | "success" | "warning" | "danger";

type PlannerBadge = {
  label: string;
  tone: PlannerTone;
  chip?: boolean;
};

export type PlannerSectionState<T> = {
  status: "loading" | "success" | "error";
  data?: T;
  error?: string;
};

export interface PartnerPlannerViewHelpers {
  renderCard(title: string, body: HTMLElement[]): HTMLElement;
  createText(tagName: string, text: string, className?: string): HTMLElement;
  createBadgeRow(items: PlannerBadge[]): HTMLElement;
  createInfoGrid(pairs: Array<[string, string]>): HTMLElement;
  createMetricCard(
    label: string,
    value: string,
    detail?: string,
    tone?: PlannerTone,
  ): HTMLElement;
  createChipSection(title: string, items: string[], emptyText: string): HTMLElement;
  createListSection(title: string, items: string[], emptyText: string): HTMLElement;
  createReasonCallout(title: string, value: string): HTMLElement;
  createCandidateSection(
    title: string,
    candidates: Array<{
      provider: string;
      model: string;
      quality?: string;
      reason?: string;
    }>,
    emptyText: string,
  ): HTMLElement;
  humanizeWorkflowId(workflow: string): string;
  yesNo(value: boolean): string;
  formatRatio(value: number): string;
  formatPercent(value: number): string;
}

function withTestId<T extends HTMLElement>(element: T, testId: string): T {
  element.setAttribute("data-testid", testId);
  return element;
}

function renderSectionErrorCard(
  title: string,
  error: string,
  testId: string,
  helpers: PartnerPlannerViewHelpers,
): HTMLElement {
  return withTestId(
    helpers.renderCard(title, [
      helpers.createBadgeRow([{ label: "error", tone: "danger", chip: true }]),
      helpers.createText("p", `${title} error: ${error}`, "callout"),
    ]),
    testId,
  );
}

function renderSectionLoadingCard(
  title: string,
  testId: string,
  helpers: PartnerPlannerViewHelpers,
): HTMLElement {
  return withTestId(
    helpers.renderCard(title, [
      helpers.createBadgeRow([{ label: "loading", tone: "neutral", chip: true }]),
      helpers.createText("p", `${title} loading...`, "callout"),
    ]),
    testId,
  );
}

export function renderPartnerPlannerPlanCard(
  state: PlannerSectionState<PartnerPlan>,
  helpers: PartnerPlannerViewHelpers,
): HTMLElement {
  const testId = "partner-planner-plan-card";
  if (state.status === "loading") {
    return renderSectionLoadingCard("Plan", testId, helpers);
  }
  if (state.error) {
    return renderSectionErrorCard("Plan", state.error, testId, helpers);
  }

  const plan = state.data;
  if (!plan) {
    return renderSectionErrorCard(
      "Plan",
      "Plan endpoint returned no data.",
      testId,
      helpers,
    );
  }

  const metrics = document.createElement("div");
  metrics.className = "metric-grid";
  metrics.appendChild(
    helpers.createMetricCard(
      "Context budget",
      String(plan.context_budget_tokens),
      "Planner token cap",
      "accent",
    ),
  );
  metrics.appendChild(
    helpers.createMetricCard(
      "Estimated input",
      String(plan.estimated_input_tokens),
      "Compact prompt estimate",
      "neutral",
    ),
  );
  metrics.appendChild(
    helpers.createMetricCard(
      "Expected savings",
      String(plan.expected_savings_tokens),
      "Tokens avoided before routing",
      plan.expected_savings_tokens > 0 ? "success" : "neutral",
    ),
  );

  return withTestId(
    helpers.renderCard("Plan", [
      helpers.createInfoGrid([
        ["workflow_id", plan.workflow_id],
        ["task_classification", plan.task_classification],
        ["mode", plan.mode],
        ["provider_recommendation", plan.provider_recommendation ?? "none"],
        ["model_recommendation", plan.model_recommendation ?? "none"],
      ]),
      metrics,
      helpers.createChipSection(
        "Selected tools",
        plan.selected_tools ?? [],
        "No tools selected.",
      ),
      helpers.createChipSection(
        "Skipped tools",
        plan.skipped_tools ?? [],
        "No tools skipped.",
      ),
      helpers.createListSection(
        "Safety notes",
        plan.safety_notes ?? [],
        "No safety notes recorded.",
      ),
      helpers.createListSection(
        "Next actions",
        plan.next_actions ?? [],
        "No next actions recorded.",
      ),
      helpers.createReasonCallout(
        "Reason",
        plan.reason || "No planner rationale recorded.",
      ),
    ]),
    testId,
  );
}

export function renderPartnerPlannerBudgetCard(
  state: PlannerSectionState<PartnerBudget>,
  helpers: PartnerPlannerViewHelpers,
): HTMLElement {
  const testId = "partner-planner-budget-card";
  if (state.status === "loading") {
    return renderSectionLoadingCard("Budget", testId, helpers);
  }
  if (state.error) {
    return renderSectionErrorCard("Budget", state.error, testId, helpers);
  }

  const budget = state.data;
  if (!budget) {
    return renderSectionErrorCard(
      "Budget",
      "Budget endpoint returned no data.",
      testId,
      helpers,
    );
  }

  const decision = budget.budget_decision;
  const metrics = document.createElement("div");
  metrics.className = "metric-grid";
  metrics.appendChild(
    helpers.createMetricCard(
      "Max input",
      String(budget.context_budget.max_input_tokens),
      "Requested workflow input cap",
      "accent",
    ),
  );
  metrics.appendChild(
    helpers.createMetricCard(
      "Reserved output",
      String(budget.context_budget.reserved_output_tokens),
      "Reserved completion budget",
      "neutral",
    ),
  );
  metrics.appendChild(
    helpers.createMetricCard(
      "Tool context budget",
      String(budget.context_budget.tool_context_budget),
      "Tool-result budget",
      "neutral",
    ),
  );
  metrics.appendChild(
    helpers.createMetricCard(
      "Used tokens",
      String(decision.used_tokens),
      "Selected compact context",
      decision.used_tokens <= decision.tool_context_budget ? "success" : "warning",
    ),
  );
  metrics.appendChild(
    helpers.createMetricCard(
      "Omitted tokens",
      String(decision.omitted_tokens),
      "Tokens removed from raw context",
      decision.omitted_tokens > 0 ? "warning" : "neutral",
    ),
  );
  metrics.appendChild(
    helpers.createMetricCard(
      "Compression ratio",
      helpers.formatRatio(decision.compression_ratio),
      "Lower is smaller context",
      "success",
    ),
  );

  return withTestId(
    helpers.renderCard("Budget", [
      helpers.createInfoGrid([
        ["workflow_id", budget.workflow_id],
        ["safety_status", budget.compact_context_pack.safety_status],
        [
          "workflow_ready_for_model",
          helpers.yesNo(budget.compact_context_pack.workflow_ready_for_model),
        ],
        [
          "compact_context_tokens",
          String(budget.compact_context_pack.compact_context_tokens),
        ],
        [
          "final_prompt_estimate_tokens",
          String(budget.compact_context_pack.final_prompt_estimate_tokens),
        ],
        [
          "savings_estimate_percent",
          helpers.formatPercent(
            budget.compact_context_pack.savings_estimate_percent,
          ),
        ],
      ]),
      metrics,
      helpers.createListSection(
        "Selected items",
        decision.selected_items ?? [],
        "No compact items selected.",
      ),
      helpers.createListSection(
        "Omitted items",
        decision.omitted_items ?? [],
        "No compact items omitted.",
      ),
      helpers.createReasonCallout(
        "Budget decision",
        decision.reason || "No budget rationale recorded.",
      ),
    ]),
    testId,
  );
}

export function renderPartnerPlannerRouteCard(
  state: PlannerSectionState<PartnerRoute>,
  helpers: PartnerPlannerViewHelpers,
): HTMLElement {
  const testId = "partner-planner-route-card";
  if (state.status === "loading") {
    return renderSectionLoadingCard("Route", testId, helpers);
  }
  if (state.error) {
    return renderSectionErrorCard("Route", state.error, testId, helpers);
  }

  const route = state.data;
  if (!route) {
    return renderSectionErrorCard(
      "Route",
      "Route endpoint returned no data.",
      testId,
      helpers,
    );
  }

  const decision = route.budget_decision;
  const metrics = document.createElement("div");
  metrics.className = "metric-grid";
  metrics.appendChild(
    helpers.createMetricCard(
      "Selected provider",
      route.selected_provider,
      "Chosen provider route",
      "accent",
    ),
  );
  metrics.appendChild(
    helpers.createMetricCard(
      "Selected model",
      route.selected_model,
      "Chosen model route",
      "success",
    ),
  );
  metrics.appendChild(
    helpers.createMetricCard(
      "Selected mode",
      route.selected_mode,
      helpers.humanizeWorkflowId(route.workflow_id),
      "neutral",
    ),
  );
  metrics.appendChild(
    helpers.createMetricCard(
      "Tools first",
      helpers.yesNo(route.tools_first),
      route.tools_first
        ? "Compact tools precede model routing"
        : "Direct route first",
      route.tools_first ? "success" : "warning",
    ),
  );
  metrics.appendChild(
    helpers.createMetricCard(
      "Fallback chain",
      String((route.fallback_chain ?? []).length),
      "Additional candidate routes",
      (route.fallback_chain ?? []).length > 0 ? "success" : "neutral",
    ),
  );
  metrics.appendChild(
    helpers.createMetricCard(
      "Rejected candidates",
      String((route.rejected_candidates ?? []).length),
      "Candidates excluded by policy or readiness",
      (route.rejected_candidates ?? []).length > 0 ? "warning" : "neutral",
    ),
  );

  return withTestId(
    helpers.renderCard("Route", [
      helpers.createInfoGrid([
        ["workflow_id", route.workflow_id],
        ["selected_provider", route.selected_provider],
        ["selected_model", route.selected_model],
        ["selected_mode", route.selected_mode],
        ["tools_first", helpers.yesNo(route.tools_first)],
      ]),
      metrics,
      helpers.createReasonCallout(
        "Route reason",
        route.reason || "No route rationale recorded.",
      ),
      helpers.createCandidateSection(
        "Fallback chain",
        route.fallback_chain ?? [],
        "No fallback candidates recorded.",
      ),
      helpers.createCandidateSection(
        "Rejected candidates",
        route.rejected_candidates ?? [],
        "No rejected candidates recorded.",
      ),
      helpers.createInfoGrid([
        ["budget.used_tokens", String(decision.used_tokens)],
        ["budget.omitted_tokens", String(decision.omitted_tokens)],
        ["budget.tool_context_budget", String(decision.tool_context_budget)],
        [
          "budget.compression_ratio",
          helpers.formatRatio(decision.compression_ratio),
        ],
      ]),
    ]),
    testId,
  );
}