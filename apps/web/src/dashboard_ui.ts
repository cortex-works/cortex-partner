import type {
  AlphaDemoDataStatusResponse,
  AlphaReportResponse,
  AlphaStatusResponse,
  BenchmarkCompareResponse,
  BenchmarkPartnersResponse,
  BenchmarkRecommendResponse,
  CacheRefreshResponse,
  CliEngineValidation,
  ConfigValidateResponse,
  MatchmakerPlanResponse,
  MixedModeCreatePlanResponse,
  MixedModePlanSummary,
  MixedModePlansResponse,
  PlanExecuteResponse,
  SetupActionResponse,
  SetupCliEnginesResponse,
  SetupProvidersResponse,
  StatusResponse,
} from "./types";
import type * as apiModule from "./api";
import { escapeHtml, formatStatus } from "./safety";
import {
  appendText,
  clearAndAppend,
  createText,
  renderCard,
  renderKeyValue,
  renderList,
  safeSetText,
} from "./render_helpers";

export type DashboardApi = Pick<
  typeof apiModule,
  | "getStatus"
  | "getConfigStatus"
  | "getProviders"
  | "getCliEngines"
  | "getCliEngineValidations"
  | "getTools"
  | "getCacheStatus"
  | "postConfigValidate"
  | "postCacheRefresh"
  | "getSetupProviders"
  | "getSetupCliEngines"
  | "postSetupCacheRefresh"
  | "getBenchmarkPartners"
  | "getBenchmarkCompare"
  | "postBenchmarkRecommend"
  | "postMatchmakerPlan"
  | "postMatchmakerCreatePlan"
  | "getMatchmakerPlans"
  | "getMatchmakerPlan"
  | "postMatchmakerPlanCancel"
  | "postMatchmakerPlanExecute"
  | "getAlphaStatus"
  | "getAlphaReport"
  | "getAlphaDemoDataStatus"
  | "postAlphaSeedDemoData"
  | "postAlphaClearDemoData"
  | "postAlphaDemoFlowPreview"
  | "postAlphaDemoFlowCreatePlan"
  | "postAlphaDemoFlowExecuteMock"
>;

interface DashboardElements {
  globalStatus: HTMLElement;
  overview: HTMLElement;
  config: HTMLElement;
  providers: HTMLElement;
  cliEngines: HTMLElement;
  tools: HTMLElement;
  cache: HTMLElement;
  setup: HTMLElement;
  benchmark: HTMLElement;
  matchmaker: HTMLElement;
  mixedModePlans: HTMLElement;
  safety: HTMLElement;
  gettingStarted: HTMLElement;
  protoStatus: HTMLElement;
  alphaDemoPanel: HTMLElement;
}

interface FlowState {
  previewGenerated: boolean;
  planCreated: boolean;
  mockExecuted: boolean;
}

export function mountDashboard(root: HTMLElement, api: DashboardApi): Promise<void> {
  const elements = renderStaticShell(root);
  return refreshDashboard(elements, api);
}

function renderStaticShell(root: HTMLElement): DashboardElements {
  // Static-only template: no user/API values are interpolated here.
  root.innerHTML = `
    <main class="shell">
      <header class="hero">
        <h1>Cortex Partner Dashboard</h1>
        <p class="subtitle">Phase 1.25 Mixed Mode / Matchmaker UX</p>
        <p class="hint">Local API at /api/*, browser UI at /</p>
      </header>
      <section id="global-status" class="notice">Loading dashboard data...</section>
      <section id="getting-started" class="card"></section>
      <section id="proto-status" class="card"></section>
      <section id="overview" class="card"></section>
      <section id="config" class="card"></section>
      <section id="providers" class="card"></section>
      <section id="cli-engines" class="card"></section>
      <section id="tools" class="card"></section>
      <section id="cache" class="card"></section>
      <section id="setup" class="card"></section>
      <section id="benchmark" class="card"></section>
      <section id="matchmaker" class="card"></section>
      <section id="mixed-mode-plans" class="card"></section>
      <section id="safety" class="card"></section>
      <section id="alpha-demo" class="card"></section>
    </main>
  `;

  const get = (id: string): HTMLElement => {
    const el = root.querySelector<HTMLElement>(`#${id}`);
    if (!el) {
      throw new Error(`missing dashboard section: ${id}`);
    }
    return el;
  };

  return {
    globalStatus: get("global-status"),
    gettingStarted: get("getting-started"),
    protoStatus: get("proto-status"),
    overview: get("overview"),
    config: get("config"),
    providers: get("providers"),
    cliEngines: get("cli-engines"),
    tools: get("tools"),
    cache: get("cache"),
    setup: get("setup"),
    benchmark: get("benchmark"),
    matchmaker: get("matchmaker"),
    mixedModePlans: get("mixed-mode-plans"),
    safety: get("safety"),
    alphaDemoPanel: get("alpha-demo"),
  };
}

function setNotice(target: HTMLElement, message: string, isError = false): void {
  safeSetText(target, message);
  target.classList.toggle("error", isError);
}

function renderProtoStatus(target: HTMLElement): void {
  const features: Array<{ name: string; status: string }> = [
    { name: "Local API", status: "ready" },
    { name: "Browser Dashboard", status: "ready" },
    { name: "Cache Layer (memory + SQLite KV)", status: "ready" },
    { name: "Setup Flow", status: "ready" },
    { name: "Benchmark UX", status: "ready" },
    { name: "Matchmaker Preview", status: "ready" },
    { name: "Mock Execution", status: "ready" },
    { name: "Real Provider Execution", status: "not implemented" },
    { name: "CLI Prompt Execution", status: "not implemented" },
    { name: "LanceDB Semantic Memory", status: "optional future" },
  ];

  clearAndAppend(target, createText("h2", "Prototype Status"));

  const list = document.createElement("ul");
  list.setAttribute("data-testid", "proto-status-list");

  for (const feature of features) {
    const li = document.createElement("li");
    li.setAttribute("data-testid", "proto-status-item");
    safeSetText(li, `${feature.name}: ${feature.status}`);
    list.appendChild(li);
  }

  target.appendChild(list);
}

function renderGettingStarted(
  target: HTMLElement,
  setupActionsRequired: number,
  hasPartners: boolean,
  flowState: FlowState,
): void {
  const steps: Array<{
    label: string;
    status: string;
    description: string;
    anchor: string | null;
    safeNote: string | null;
  }> = [
    {
      label: "1. Setup",
      status: setupActionsRequired === 0 ? "ready" : "needs_attention",
      description: "Check providers and CLI engines. Set API key env vars to enable providers.",
      anchor: "#setup",
      safeNote: null,
    },
    {
      label: "2. Benchmark",
      status: hasPartners ? "ready" : "needs_attention",
      description: "Review partner benchmark scorecards. Compare and recommend partners.",
      anchor: "#benchmark",
      safeNote: "No provider calls made.",
    },
    {
      label: "3. Matchmaker Preview",
      status: flowState.previewGenerated ? "ready" : "not_started",
      description: "Try a dry-run plan. Describes routing without executing any jobs.",
      anchor: "#matchmaker",
      safeNote: "Preview only — no partner jobs executed.",
    },
    {
      label: "4. Create Plan",
      status: flowState.planCreated ? "ready" : "not_started",
      description: "Persist a safe execution plan. Requires confirmation checkbox.",
      anchor: "#mixed-mode-plans",
      safeNote: "No execution until Execute Mock is clicked.",
    },
    {
      label: "5. Execute Mock",
      status: flowState.mockExecuted ? "ready" : "not_started",
      description: "Run mock-only execution. Updates status locally. No real provider calls.",
      anchor: "#mixed-mode-plans",
      safeNote: "Mock execution only — no real provider calls.",
    },
    {
      label: "6. Next Steps",
      status: "unavailable",
      description: "Real provider execution and CLI prompt execution are not enabled by default.",
      anchor: null,
      safeNote: "Set CORTEX_ENABLE_REAL_PROVIDERS=true to unlock configured mode.",
    },
  ];

  clearAndAppend(target, createText("h2", "Getting Started"));

  const stepsContainer = document.createElement("div");
  stepsContainer.className = "grid three-col";
  stepsContainer.setAttribute("data-testid", "getting-started-steps");

  for (const step of steps) {
    const card = document.createElement("div");
    card.setAttribute("data-testid", "getting-started-step");

    card.appendChild(createText("h3", step.label));

    const statusEl = document.createElement("p");
    statusEl.setAttribute("data-testid", "step-status");
    safeSetText(statusEl, `Status: ${step.status}`);
    card.appendChild(statusEl);

    const descEl = document.createElement("p");
    safeSetText(descEl, step.description);
    card.appendChild(descEl);

    if (step.safeNote) {
      const safeEl = document.createElement("p");
      safeEl.className = "muted";
      safeSetText(safeEl, step.safeNote);
      card.appendChild(safeEl);
    }

    if (step.anchor) {
      const link = document.createElement("a");
      link.href = step.anchor;
      safeSetText(link, "Go to section →");
      card.appendChild(link);
    }

    stepsContainer.appendChild(card);
  }

  target.appendChild(stepsContainer);
}

function renderOverview(target: HTMLElement, status: StatusResponse): void {
  const grid = document.createElement("div");
  grid.className = "grid two-col";
  grid.appendChild(renderKeyValue("API status", status.status));
  grid.appendChild(renderKeyValue("App version", status.version));
  grid.appendChild(renderKeyValue("Uptime", `${status.uptime_seconds}s`));
  grid.appendChild(renderKeyValue("Timestamp", status.timestamp));

  const flagsTitle = createText("h3", "Feature Flags");
  const flags = renderList(
    Object.entries(status.feature_flags).map(
      ([name, value]) => `${name}: ${formatStatus(value)}`,
    ),
    { emptyText: "No flags found" },
  );

  clearAndAppend(target, createText("h2", "Overview"), grid, flagsTitle, flags);
}

function renderSafety(target: HTMLElement): void {
  const items = [
    "No secrets are displayed in this UI.",
    "No provider completion execution by default.",
    "No CLI prompt execution by default.",
    "Localhost-only default binding remains enforced.",
    "Desktop/Tauri path is frozen in this phase.",
  ];

  clearAndAppend(
    target,
    createText("h2", "Safety"),
    renderList(items, { emptyText: "No safety statements" }),
  );
}

function renderConfig(
  target: HTMLElement,
  config: Awaited<ReturnType<DashboardApi["getConfigStatus"]>>,
  onValidate: (resultEl: HTMLElement, button: HTMLButtonElement) => Promise<void>,
): void {
  const container = document.createElement("div");
  container.appendChild(renderKeyValue("Provider config loaded", formatStatus(config.provider_config.loaded)));
  container.appendChild(renderKeyValue("CLI config loaded", formatStatus(config.cli_engine_config.loaded)));
  container.appendChild(renderKeyValue("Provider count", config.provider_config.provider_count));
  container.appendChild(renderKeyValue("CLI engine count", config.cli_engine_config.engine_count));

  appendText(container, "p", "Warnings:");
  container.appendChild(renderList(config.warnings, { emptyText: "None" }));

  const button = document.createElement("button");
  button.type = "button";
  safeSetText(button, "Validate Config");
  const result = document.createElement("div");
  result.className = "muted";

  button.addEventListener("click", () => {
    void onValidate(result, button);
  });

  clearAndAppend(target, createText("h2", "Config"), container, button, result);
}

function renderProviders(
  target: HTMLElement,
  providers: Awaited<ReturnType<DashboardApi["getProviders"]>>,
): void {
  const grid = document.createElement("div");
  grid.className = "grid three-col";

  for (const provider of providers.providers) {
    grid.appendChild(
      renderCard(provider.display_name, [
        renderKeyValue("ID", provider.provider_id),
        renderKeyValue("api_key_env", provider.api_key_env ?? "none"),
        renderKeyValue("api_key_present", formatStatus(provider.api_key_present)),
        renderKeyValue("model_count", provider.model_count),
      ]),
    );
  }

  if (providers.providers.length === 0) {
    grid.appendChild(createText("p", "No providers configured. Check your provider config file or set an API key env var (e.g. OPENROUTER_API_KEY) and restart the dashboard."));
  }

  clearAndAppend(target, createText("h2", "Providers"), grid);
}

function renderCliEngines(
  target: HTMLElement,
  enginesResponse: Awaited<ReturnType<DashboardApi["getCliEngines"]>>,
  validationsResponse: Awaited<ReturnType<DashboardApi["getCliEngineValidations"]>>,
): void {
  const latestByEngine = new Map<string, CliEngineValidation>();
  for (const row of validationsResponse.validations) {
    if (!latestByEngine.has(row.engine_id)) {
      latestByEngine.set(row.engine_id, row);
    }
  }

  const grid = document.createElement("div");
  grid.className = "grid three-col";

  for (const engine of enginesResponse.engines) {
    const latest = latestByEngine.get(engine.engine_id);
    grid.appendChild(
      renderCard(engine.display_name, [
        renderKeyValue("ID", engine.engine_id),
        renderKeyValue("enabled", formatStatus(engine.enabled)),
        renderKeyValue("executable", engine.executable),
        renderKeyValue("validation level", engine.validation_level ?? "unknown"),
        renderKeyValue(
          "latest probe status",
          latest?.probe_status ?? engine.last_probe_status ?? "none",
        ),
      ]),
    );
  }

  if (enginesResponse.engines.length === 0) {
    grid.appendChild(createText("p", "No CLI engines configured. Install a CLI engine (e.g. opencode) and add its executable path to your config."));
  }

  clearAndAppend(target, createText("h2", "CLI Engines"), grid);
}

function renderTools(
  target: HTMLElement,
  tools: Awaited<ReturnType<DashboardApi["getTools"]>>,
): void {
  const list = renderList(
    tools.tools.map(
      (tool) => `${tool.tool_id} (${tool.safety_class}) - ${tool.description}`,
    ),
    { emptyText: "No tools found." },
  );
  clearAndAppend(target, createText("h2", "Tools"), list);
}

function renderCache(
  target: HTMLElement,
  cache: Awaited<ReturnType<DashboardApi["getCacheStatus"]>>,
  onRefresh: (resultEl: HTMLElement, button: HTMLButtonElement) => Promise<void>,
): void {
  const container = document.createElement("div");

  const memTitle = createText("h3", "Memory Cache");
  const memGrid = document.createElement("div");
  memGrid.className = "grid two-col";
  memGrid.appendChild(renderKeyValue("enabled", formatStatus(cache.memory_cache.enabled)));
  memGrid.appendChild(renderKeyValue("entries", cache.memory_cache.entries));
  memGrid.appendChild(renderKeyValue("hits", cache.memory_cache.hits));
  memGrid.appendChild(renderKeyValue("misses", cache.memory_cache.misses));
  memGrid.appendChild(renderKeyValue("expired", cache.memory_cache.expired));
  memGrid.appendChild(renderKeyValue("puts", cache.memory_cache.puts));

  const sqliteTitle = createText("h3", "SQLite KV Cache");
  const sqliteGrid = document.createElement("div");
  sqliteGrid.className = "grid two-col";
  sqliteGrid.appendChild(renderKeyValue("enabled", formatStatus(cache.sqlite_kv_cache.enabled)));
  sqliteGrid.appendChild(renderKeyValue("total entries", cache.sqlite_kv_cache.total_entries));
  sqliteGrid.appendChild(renderKeyValue("expired count", cache.sqlite_kv_cache.expired_count));

  const semanticInfo = createText("p", `Semantic memory: ${cache.lancedb_semantic_memory}`);
  if (cache.last_refresh_at) {
    container.appendChild(renderKeyValue("last refresh", cache.last_refresh_at));
  }

  container.appendChild(memTitle);
  container.appendChild(memGrid);
  container.appendChild(sqliteTitle);
  container.appendChild(sqliteGrid);
  container.appendChild(semanticInfo);

  const button = document.createElement("button");
  button.type = "button";
  safeSetText(button, "Refresh Cache");

  const result = document.createElement("div");
  result.className = "muted";

  button.addEventListener("click", () => {
    void onRefresh(result, button);
  });

  clearAndAppend(target, createText("h2", "Cache"), container, button, result);
}

function renderValidateConfigResult(result: ConfigValidateResponse, target: HTMLElement): void {
  safeSetText(
    target,
    `Validate result: status=${result.status}, provider_config_loaded=${result.provider_config_loaded}, cli_engine_config_loaded=${result.cli_engine_config_loaded}`,
  );
}

function renderCacheRefreshResult(result: CacheRefreshResponse, target: HTMLElement): void {
  safeSetText(
    target,
    `Cache refreshed at ${result.refreshed_at}: memory cleared=${result.memory_cleared}, sqlite expired purged=${result.sqlite_expired_purged}, entries remaining=${result.memory_entries_remaining}`,
  );
}

function setupStatusBadge(status: string): string {
  const badges: Record<string, string> = {
    ready: "✓ ready",
    missing_api_key: "✗ missing key",
    local_only: "↻ local only",
    disabled: "– disabled",
    probe_required: "? probe required",
    missing_executable: "✗ missing executable",
    prompt_validation_optional: "✓ probe ok (validation optional)",
    unknown: "? unknown",
  };
  return badges[status] ?? status;
}

function renderSetupProviders(
  container: HTMLElement,
  setup: SetupProvidersResponse,
  onSetupRefresh: (resultEl: HTMLElement, button: HTMLButtonElement) => Promise<void>,
): void {
  const summaryGrid = document.createElement("div");
  summaryGrid.className = "grid two-col";
  summaryGrid.appendChild(renderKeyValue("providers ready", setup.summary.providers_ready ?? 0));
  summaryGrid.appendChild(
    renderKeyValue("providers missing key", setup.summary.providers_missing ?? 0),
  );
  summaryGrid.appendChild(renderKeyValue("actions required", setup.summary.actions_required));

  const grid = document.createElement("div");
  grid.className = "grid three-col";

  for (const p of setup.providers) {
    const rows: HTMLElement[] = [
      renderKeyValue("status", setupStatusBadge(p.status)),
      renderKeyValue("enabled", formatStatus(p.enabled)),
      renderKeyValue("api_key_env", p.api_key_env ?? "none"),
      renderKeyValue("api_key_present", formatStatus(p.api_key_present)),
      renderKeyValue("models", p.model_count),
    ];
    if (p.setup_hint) {
      rows.push(renderKeyValue("hint", p.setup_hint));
    }
    if (p.export_command_template) {
      rows.push(renderKeyValue("export template", p.export_command_template));
    }
    grid.appendChild(renderCard(p.display_name, rows));
  }

  if (setup.providers.length === 0) {
    grid.appendChild(createText("p", "No providers in setup config."));
  }

  const button = document.createElement("button");
  button.type = "button";
  safeSetText(button, "Refresh Setup Cache");
  const result = document.createElement("div");
  result.className = "muted";
  button.addEventListener("click", () => {
    void onSetupRefresh(result, button);
  });

  container.appendChild(createText("h3", "Providers"));
  container.appendChild(summaryGrid);
  container.appendChild(grid);
  container.appendChild(button);
  container.appendChild(result);
}

function renderSetupCliEngines(
  container: HTMLElement,
  setup: SetupCliEnginesResponse,
): void {
  const summaryGrid = document.createElement("div");
  summaryGrid.className = "grid two-col";
  summaryGrid.appendChild(renderKeyValue("engines ready", setup.summary.engines_ready ?? 0));
  summaryGrid.appendChild(
    renderKeyValue("engines missing executable", setup.summary.engines_missing ?? 0),
  );
  summaryGrid.appendChild(renderKeyValue("actions required", setup.summary.actions_required));

  const grid = document.createElement("div");
  grid.className = "grid three-col";

  for (const e of setup.engines) {
    const rows: HTMLElement[] = [
      renderKeyValue("status", setupStatusBadge(e.status)),
      renderKeyValue("enabled", formatStatus(e.enabled)),
      renderKeyValue("executable", e.executable),
      renderKeyValue("executable available", formatStatus(e.executable_available ?? false)),
      renderKeyValue("validation level", e.validation_level ?? "none"),
      renderKeyValue("version", e.version ?? "unknown"),
      renderKeyValue("probe cmd", e.probe_command_template),
      renderKeyValue("prompt validation (opt-in)", e.prompt_validation_command_template),
    ];
    if (e.setup_hint) {
      rows.push(renderKeyValue("hint", e.setup_hint));
    }
    grid.appendChild(renderCard(e.display_name, rows));
  }

  if (setup.engines.length === 0) {
    grid.appendChild(createText("p", "No CLI engines in setup config."));
  }

  container.appendChild(createText("h3", "CLI Engines"));
  container.appendChild(summaryGrid);
  container.appendChild(grid);
}

function renderSetupActionResult(result: SetupActionResponse, target: HTMLElement): void {
  const msg = `Setup cache refreshed: status=${result.status}, namespaces=[${result.updated_cache_namespaces.join(", ")}]`;
  safeSetText(target, msg);
}

function scoreText(value: number | null | undefined): string {
  if (typeof value !== "number") {
    return "n/a";
  }
  return value.toFixed(3);
}

function confidenceBadge(value: string): string {
  const map: Record<string, string> = {
    none: "none",
    synthetic_only: "synthetic only",
    arena_validated: "arena validated",
    mixed: "mixed",
  };
  return map[value] ?? value;
}

function renderBenchmarkScoreboard(
  container: HTMLElement,
  response: BenchmarkPartnersResponse,
): void {
  container.appendChild(createText("h3", "Scoreboard"));
  if (response.partners.length === 0) {
    container.appendChild(createText("p", response.message ?? "No benchmark data yet. Add partner profiles and run a benchmark to populate the scoreboard."));
    return;
  }

  const grid = document.createElement("div");
  grid.className = "grid three-col";

  for (const partner of response.partners) {
    const rows: HTMLElement[] = [
      renderKeyValue("overall", scoreText(partner.overall_score)),
      renderKeyValue("coding", scoreText(partner.role_scores.coding)),
      renderKeyValue("tool use", scoreText(partner.role_scores.tool_use)),
      renderKeyValue("reasoning", scoreText(partner.role_scores.reasoning)),
      renderKeyValue("safety", scoreText(partner.role_scores.safety)),
      renderKeyValue("compactness", scoreText(partner.role_scores.compactness)),
      renderKeyValue("confidence", confidenceBadge(partner.confidence)),
      renderKeyValue("source", partner.source_badge),
      renderKeyValue(
        "recommended use cases",
        partner.recommended_use_cases.length > 0
          ? partner.recommended_use_cases.join(", ")
          : "none",
      ),
    ];
    grid.appendChild(renderCard(partner.display_name, rows));
  }

  container.appendChild(grid);
}

function renderBenchmarkCompareResult(response: BenchmarkCompareResponse, target: HTMLElement): void {
  clearAndAppend(target, createText("h4", `Compare Result: ${response.task_role}`));
  const list = renderList(
    response.comparison_table.map(
      (row) => `${row.display_name}: weighted=${scoreText(row.weighted_score)} role=${scoreText(row.role_score)} overall=${scoreText(row.overall_score)} (${row.confidence})`,
    ),
    { emptyText: "No comparison rows available." },
  );
  target.appendChild(list);
  target.appendChild(
    renderKeyValue(
      "best picks",
      `overall=${response.best_overall ?? "none"}, budget=${response.best_budget ?? "none"}, tool=${response.best_tool_user ?? "none"}, safe=${response.best_safe ?? "none"}`,
    ),
  );
  target.appendChild(renderList(response.warnings, { emptyText: "No warnings" }));
}

function renderBenchmarkRecommendation(response: BenchmarkRecommendResponse, target: HTMLElement): void {
  clearAndAppend(target, createText("h4", "Recommendation"));
  target.appendChild(renderKeyValue("classification", response.classification.task_role));
  target.appendChild(renderKeyValue("confidence", response.confidence));
  target.appendChild(renderKeyValue("reason", response.recommendation_reason));
  target.appendChild(
    renderList(
      response.selected_partners.map(
        (row) => `${row.display_name} (${row.partner_id}) score=${scoreText(row.score)}`,
      ),
      { emptyText: response.fallback_message },
    ),
  );
  target.appendChild(renderList(response.warnings, { emptyText: "No warnings" }));
}

function renderBenchmarkSection(
  container: HTMLElement,
  response: BenchmarkPartnersResponse,
  api: DashboardApi,
): void {
  clearAndAppend(container, createText("h2", "Benchmark / Partners"));
  renderBenchmarkScoreboard(container, response);

  const compareCard = document.createElement("div");
  compareCard.className = "card";
  compareCard.appendChild(createText("h3", "Compare"));

  const compareSelect = document.createElement("select");
  for (const role of [
    "coding",
    "tool_use",
    "reasoning",
    "summarization",
    "safety",
    "cheap_routine",
    "mixed",
  ]) {
    const option = document.createElement("option");
    option.value = role;
    safeSetText(option, role);
    compareSelect.appendChild(option);
  }
  compareCard.appendChild(compareSelect);

  const compareButton = document.createElement("button");
  compareButton.type = "button";
  safeSetText(compareButton, "Compare");
  compareCard.appendChild(compareButton);

  const compareResult = document.createElement("div");
  compareResult.className = "muted";
  compareCard.appendChild(compareResult);

  compareButton.addEventListener("click", () => {
    void (async () => {
      compareButton.disabled = true;
      safeSetText(compareResult, "Comparing...");
      try {
        const res = await api.getBenchmarkCompare(compareSelect.value);
        renderBenchmarkCompareResult(res, compareResult);
      } catch (error) {
        const message = error instanceof Error ? error.message : "request failed";
        safeSetText(compareResult, `Compare failed: ${message}`);
      } finally {
        compareButton.disabled = false;
      }
    })();
  });

  const recommendCard = document.createElement("div");
  recommendCard.className = "card";
  recommendCard.appendChild(createText("h3", "Recommend"));

  const summaryInput = document.createElement("textarea");
  summaryInput.rows = 3;
  summaryInput.placeholder = "Describe your task";
  recommendCard.appendChild(summaryInput);

  const roleSelect = document.createElement("select");
  for (const role of [
    "coding",
    "tool_use",
    "reasoning",
    "summarization",
    "safety",
    "cheap_routine",
    "mixed",
  ]) {
    const option = document.createElement("option");
    option.value = role;
    safeSetText(option, role);
    roleSelect.appendChild(option);
  }
  recommendCard.appendChild(roleSelect);

  const privacySelect = document.createElement("select");
  for (const mode of ["local_only", "allow_cloud", "any"]) {
    const option = document.createElement("option");
    option.value = mode;
    safeSetText(option, mode);
    privacySelect.appendChild(option);
  }
  recommendCard.appendChild(privacySelect);

  const maxPartnersInput = document.createElement("input");
  maxPartnersInput.type = "number";
  maxPartnersInput.min = "1";
  maxPartnersInput.max = "10";
  maxPartnersInput.value = "3";
  recommendCard.appendChild(maxPartnersInput);

  const recommendButton = document.createElement("button");
  recommendButton.type = "button";
  safeSetText(recommendButton, "Recommend");
  recommendCard.appendChild(recommendButton);

  const recommendResult = document.createElement("div");
  recommendResult.className = "muted";
  recommendCard.appendChild(recommendResult);

  recommendButton.addEventListener("click", () => {
    void (async () => {
      recommendButton.disabled = true;
      safeSetText(recommendResult, "Recommending...");
      try {
        const maxPartners = Number.parseInt(maxPartnersInput.value, 10);
        const response = await api.postBenchmarkRecommend({
          task_summary: summaryInput.value,
          task_role_hint: roleSelect.value,
          privacy_mode: (privacySelect.value as "local_only" | "allow_cloud" | "any"),
          max_partners: Number.isNaN(maxPartners) ? 3 : maxPartners,
        });
        renderBenchmarkRecommendation(response, recommendResult);
      } catch (error) {
        const message = error instanceof Error ? error.message : "request failed";
        safeSetText(recommendResult, `Recommend failed: ${message}`);
      } finally {
        recommendButton.disabled = false;
      }
    })();
  });

  container.appendChild(compareCard);
  container.appendChild(recommendCard);
}

function renderMatchmakerSection(container: HTMLElement, api: DashboardApi, onPreviewSuccess: () => void): void {
  clearAndAppend(container, createText("h2", "Mixed Mode / Matchmaker"));

  const planCard = document.createElement("div");
  planCard.className = "card";
  planCard.appendChild(createText("h3", "Plan Preview (dry-run only)"));

  const form = document.createElement("div");
  form.setAttribute("data-testid", "matchmaker-form");

  const summaryLabel = document.createElement("label");
  summaryLabel.textContent = "Task summary:";
  const summaryArea = document.createElement("textarea");
  summaryArea.id = "matchmaker-task-summary";
  summaryArea.rows = 3;
  summaryArea.placeholder = "Describe the task you want to route (no secrets)";
  summaryLabel.appendChild(summaryArea);
  form.appendChild(summaryLabel);

  const modeLabel = document.createElement("label");
  modeLabel.textContent = "Mode:";
  const modeSelect = document.createElement("select");
  modeSelect.id = "matchmaker-mode";
  for (const opt of ["auto", "mixed", "manual"]) {
    const o = document.createElement("option");
    o.value = opt;
    o.textContent = opt;
    modeSelect.appendChild(o);
  }
  modeLabel.appendChild(modeSelect);
  form.appendChild(modeLabel);

  const privacyLabel = document.createElement("label");
  privacyLabel.textContent = "Privacy mode:";
  const privacySelect = document.createElement("select");
  privacySelect.id = "matchmaker-privacy-mode";
  for (const opt of ["any", "local_only", "allow_cloud"]) {
    const o = document.createElement("option");
    o.value = opt;
    o.textContent = opt;
    privacySelect.appendChild(o);
  }
  privacyLabel.appendChild(privacySelect);
  form.appendChild(privacyLabel);

  const maxLabel = document.createElement("label");
  maxLabel.textContent = "Max partners:";
  const maxInput = document.createElement("input");
  maxInput.id = "matchmaker-max-partners";
  maxInput.type = "number";
  maxInput.min = "1";
  maxInput.max = "5";
  maxInput.value = "3";
  maxLabel.appendChild(maxInput);
  form.appendChild(maxLabel);

  const cheapLabel = document.createElement("label");
  cheapLabel.textContent = "Prefer cheap:";
  const cheapCheck = document.createElement("input");
  cheapCheck.id = "matchmaker-prefer-cheap";
  cheapCheck.type = "checkbox";
  cheapLabel.appendChild(cheapCheck);
  form.appendChild(cheapLabel);

  const toolsLabel = document.createElement("label");
  toolsLabel.textContent = "Require tools:";
  const toolsCheck = document.createElement("input");
  toolsCheck.id = "matchmaker-require-tools";
  toolsCheck.type = "checkbox";
  toolsLabel.appendChild(toolsCheck);
  form.appendChild(toolsLabel);


  const sampleTasks = [
    "Summarize this error log",
    "Review this small code change",
    "Classify whether this task needs tools",
    "Find the cheapest partner for routine cleanup",
  ];

  const samplesContainer = document.createElement("div");
  samplesContainer.setAttribute("data-testid", "sample-tasks");
  samplesContainer.appendChild(createText("p", "Sample tasks:"));
  for (const task of sampleTasks) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.setAttribute("data-testid", "sample-task-btn");
    safeSetText(btn, task);
    btn.addEventListener("click", () => {
      summaryArea.value = task;
    });
    samplesContainer.appendChild(btn);
  }
  form.appendChild(samplesContainer);

  const planButton = document.createElement("button");
  planButton.id = "matchmaker-plan-btn";
  planButton.textContent = "Preview Plan";
  form.appendChild(planButton);

  const dryRunNotice = document.createElement("p");
  dryRunNotice.id = "matchmaker-dry-run-notice";
  dryRunNotice.setAttribute("data-testid", "dry-run-label");
  dryRunNotice.textContent = "Preview only - no partner jobs executed.";
  form.appendChild(dryRunNotice);

  const privacyHint = document.createElement("p");
  privacyHint.id = "matchmaker-privacy-hint";
  privacyHint.textContent = "Privacy mode filters partners before ranking. local_only excludes cloud partners.";
  form.appendChild(privacyHint);

  const tradeoffHint = document.createElement("p");
  tradeoffHint.id = "matchmaker-tradeoff-hint";
  tradeoffHint.textContent = "Tradeoff: require_tools takes priority over prefer_cheap to preserve tool capability.";
  form.appendChild(tradeoffHint);

  const resultArea = document.createElement("div");
  resultArea.id = "matchmaker-result";

  planCard.appendChild(form);
  planCard.appendChild(resultArea);

  planButton.addEventListener("click", () => {
    void (async () => {
      planButton.disabled = true;
      safeSetText(resultArea, "Planning...");
      try {
        const resp = await api.postMatchmakerPlan({
          task_summary: summaryArea.value.trim(),
          mode: (modeSelect.value as "auto" | "mixed" | "manual"),
          privacy_mode: (privacySelect.value as "local_only" | "allow_cloud" | "any"),
          max_partners: parseInt(maxInput.value, 10) || 3,
          prefer_cheap: cheapCheck.checked,
          require_tools: toolsCheck.checked,
        });
        renderMatchmakerResult(resultArea, resp);
        onPreviewSuccess();
      } catch (error) {
        const message = error instanceof Error ? error.message : "request failed";
        safeSetText(resultArea, `Plan failed: ${message}`);
      } finally {
        planButton.disabled = false;
      }
    })();
  });

  container.appendChild(planCard);
}

function renderMatchmakerResult(container: HTMLElement, resp: MatchmakerPlanResponse): void {
  container.innerHTML = "";

  const strategyEl = document.createElement("p");
  strategyEl.setAttribute("data-testid", "strategy-badge");
  strategyEl.textContent = `Strategy: ${resp.strategy}`;
  container.appendChild(strategyEl);

  const classEl = document.createElement("p");
  classEl.textContent = `Task: ${resp.task_classification.role} / ${resp.task_classification.complexity} (confidence ${resp.task_classification.confidence.toFixed(2)})`;
  container.appendChild(classEl);

  if (resp.selected_partners.length > 0) {
    const h = document.createElement("h3");
    h.textContent = "Selected Partners";
    container.appendChild(h);
    for (const p of resp.selected_partners) {
      const card = document.createElement("div");
      card.setAttribute("data-testid", "selected-partner-card");
      const name = document.createElement("strong");
      name.textContent = escapeHtml(p.display_name);
      card.appendChild(name);
      const role = document.createElement("span");
      role.textContent = ` - ${escapeHtml(p.role)} (${escapeHtml(p.confidence)})`;
      card.appendChild(role);

      const confidence = document.createElement("p");
      confidence.textContent = `Confidence: ${escapeHtml(p.confidence)}`;
      card.appendChild(confidence);

      const reason = document.createElement("p");
      reason.textContent = escapeHtml(p.reason);
      card.appendChild(reason);

      const strengthsHeader = document.createElement("p");
      strengthsHeader.textContent = "Expected strengths:";
      card.appendChild(strengthsHeader);
      card.appendChild(renderList(p.expected_strengths, { emptyText: "No expected strengths provided" }));

      if (p.warnings.length > 0) {
        const warnHeader = document.createElement("p");
        warnHeader.textContent = "Warnings:";
        card.appendChild(warnHeader);
        const warn = document.createElement("ul");
        for (const w of p.warnings) {
          const li = document.createElement("li");
          li.textContent = escapeHtml(w);
          warn.appendChild(li);
        }
        card.appendChild(warn);
      }
      container.appendChild(card);
    }
  }

  if (resp.rejected_partners.length > 0) {
    const h = document.createElement("h3");
    h.textContent = "Rejected Partners";
    container.appendChild(h);
    const rejectedList = document.createElement("ul");
    rejectedList.setAttribute("data-testid", "rejected-partners");
    for (const r of resp.rejected_partners) {
      const li = document.createElement("li");
      li.textContent = `${escapeHtml(r.partner_id)} - ${escapeHtml(r.category)}: ${escapeHtml(r.reason)}`;
      rejectedList.appendChild(li);
    }
    container.appendChild(rejectedList);
  }

  if (resp.fallback_message) {
    const fallback = document.createElement("p");
    fallback.setAttribute("data-testid", "matchmaker-fallback");
    fallback.textContent = `Fallback: ${escapeHtml(resp.fallback_message)}`;
    container.appendChild(fallback);
  }

  if (resp.execution_plan.steps.length > 0) {
    const h = document.createElement("h3");
    h.textContent = "Execution Plan";
    container.appendChild(h);
    const ol = document.createElement("ol");
    for (const step of resp.execution_plan.steps) {
      const li = document.createElement("li");
      li.textContent = escapeHtml(step.description);
      ol.appendChild(li);
    }
    container.appendChild(ol);
    const savings = document.createElement("p");
    savings.textContent = `Estimated token saving: ${escapeHtml(resp.execution_plan.estimated_token_saving)}`;
    container.appendChild(savings);
  }

  if (resp.warnings.length > 0) {
    container.appendChild(renderList(resp.warnings, { emptyText: "No warnings" }));
  }

  const preview = document.createElement("p");
  preview.textContent = `Preview: ${escapeHtml(resp.task_summary_preview)}`;
  container.appendChild(preview);
}

function renderMixedModePlanRow(summary: MixedModePlanSummary, container: HTMLElement, api: DashboardApi, onMockExecuted: () => void): void {
  const row = document.createElement("div");
  row.setAttribute("data-testid", "mixed-mode-plan-row");
  row.setAttribute("data-plan-id", summary.plan_id);

  const info = document.createElement("span");
  info.textContent = `${summary.plan_id} | ${summary.status} | ${summary.strategy} | ${summary.task_summary_preview}`;
  row.appendChild(info);

  const cancelBtn = document.createElement("button");
  cancelBtn.setAttribute("data-testid", "cancel-plan-btn");
  cancelBtn.textContent = "Cancel";
  cancelBtn.disabled = summary.status !== "planned" && summary.status !== "running";
  cancelBtn.addEventListener("click", () => {
    void (async () => {
      cancelBtn.disabled = true;
      try {
        await api.postMatchmakerPlanCancel(summary.plan_id);
        safeSetText(info, `${summary.plan_id} | cancelled`);
      } catch (error) {
        const message = error instanceof Error ? error.message : "cancel failed";
        safeSetText(info, `Cancel failed: ${message}`);
      }
    })();
  });
  row.appendChild(cancelBtn);

  if (summary.status === "planned") {
    const confirmLabel = document.createElement("label");
    confirmLabel.textContent = "Confirm execute:";
    const confirmCheck = document.createElement("input");
    confirmCheck.setAttribute("data-testid", "confirm-execute-check");
    confirmCheck.type = "checkbox";
    confirmLabel.appendChild(confirmCheck);
    row.appendChild(confirmLabel);

    const execBtn = document.createElement("button");
    execBtn.setAttribute("data-testid", "execute-plan-btn");
    execBtn.textContent = "Execute Mock";
    execBtn.addEventListener("click", () => {
      void (async () => {
        if (!confirmCheck.checked) {
          safeSetText(info, "Check 'Confirm execute' before executing.");
          return;
        }
        execBtn.disabled = true;
        cancelBtn.disabled = true;
        try {
          const result: PlanExecuteResponse = await api.postMatchmakerPlanExecute(summary.plan_id, {
            confirm_execute: true,
            execution_mode: "mock",
          });
          safeSetText(info, `${summary.plan_id} | ${result.status} | ${result.message}`);
                  onMockExecuted();
        } catch (error) {
          const message = error instanceof Error ? error.message : "execute failed";
          safeSetText(info, `Execute failed: ${message}`);
        } finally {
          execBtn.disabled = false;
        }
      })();
    });
    row.appendChild(execBtn);
  }

  container.appendChild(row);
}

function renderMixedModePlansSection(container: HTMLElement, plansResp: MixedModePlansResponse, api: DashboardApi, onCreatePlan: () => void, onMockExecuted: () => void): void {
  clearAndAppend(container, createText("h2", "Execution Plans"));

  const createCard = document.createElement("div");
  createCard.className = "card";
  createCard.appendChild(createText("h3", "Create Execution Plan"));

  const createForm = document.createElement("div");
  createForm.setAttribute("data-testid", "create-plan-form");

  const summaryLabel = document.createElement("label");
  summaryLabel.textContent = "Task summary:";
  const summaryInput = document.createElement("textarea");
  summaryInput.setAttribute("data-testid", "create-plan-task-summary");
  summaryInput.id = "create-plan-task-summary";
  summaryInput.rows = 3;
  summaryInput.placeholder = "Describe the task (no secrets)";
  summaryLabel.appendChild(summaryInput);
  createForm.appendChild(summaryLabel);

  const confirmLabel = document.createElement("label");
  confirmLabel.textContent = "Confirm create:";
  const confirmCheck = document.createElement("input");
  confirmCheck.setAttribute("data-testid", "confirm-create-check");
  confirmCheck.id = "confirm-create-check";
  confirmCheck.type = "checkbox";
  confirmLabel.appendChild(confirmCheck);
  createForm.appendChild(confirmLabel);

  const createBtn = document.createElement("button");
  createBtn.setAttribute("data-testid", "create-plan-btn");
  createBtn.id = "create-plan-btn";
  createBtn.textContent = "Create Plan";
  createForm.appendChild(createBtn);

  const createResult = document.createElement("div");
  createResult.id = "create-plan-result";
  createForm.appendChild(createResult);

  createBtn.addEventListener("click", () => {
    void (async () => {
      if (!confirmCheck.checked) {
        safeSetText(createResult, "Check 'Confirm create' before creating a plan.");
        return;
      }
      createBtn.disabled = true;
      safeSetText(createResult, "Creating plan...");
      try {
        const result: MixedModeCreatePlanResponse = await api.postMatchmakerCreatePlan({
          task_summary: summaryInput.value.trim(),
          confirm_create: true,
        });
        safeSetText(createResult, `Plan created: ${result.plan_id} (${result.status})`);
        onCreatePlan();
      } catch (error) {
        const message = error instanceof Error ? error.message : "create failed";
        safeSetText(createResult, `Create failed: ${message}`);
      } finally {
        createBtn.disabled = false;
      }
    })();
  });

  createCard.appendChild(createForm);
  container.appendChild(createCard);

  const plansCard = document.createElement("div");
  plansCard.className = "card";
  plansCard.appendChild(createText("h3", "Saved Plans"));

  if (plansResp.plans.length === 0) {
    const empty = document.createElement("p");
    empty.setAttribute("data-testid", "no-plans-message");
    empty.textContent = "No saved plans yet. Use the Create Execution Plan form above to create your first plan.";
    plansCard.appendChild(empty);
  } else {
    for (const plan of plansResp.plans) {
      renderMixedModePlanRow(plan, plansCard, api, onMockExecuted);
    }
  }
  container.appendChild(plansCard);
}

async function refreshDashboard(
  elements: DashboardElements,
  api: DashboardApi,
): Promise<void> {
  try {
    const [status, config, providers, cliEngines, validations, tools, cache, setupProviders, setupCliEngines, benchmarkPartners, mixedPlans, alphaStatus, alphaDemoData, alphaReport] =
      await Promise.all([
        api.getStatus(),
        api.getConfigStatus(),
        api.getProviders(),
        api.getCliEngines(),
        api.getCliEngineValidations(),
        api.getTools(),
        api.getCacheStatus(),
        api.getSetupProviders(),
        api.getSetupCliEngines(),
        api.getBenchmarkPartners(),
        api.getMatchmakerPlans(),
        api.getAlphaStatus(),
        api.getAlphaDemoDataStatus(),
        api.getAlphaReport(),
      ]);

    setNotice(elements.globalStatus, "Dashboard data loaded.");
    const flowState: FlowState = {
      previewGenerated: false,
      planCreated: false,
      mockExecuted: false,
    };
    const refreshGettingStarted = () => {
      renderGettingStarted(
        elements.gettingStarted,
        setupProviders.summary.actions_required,
        benchmarkPartners.partners.length > 0,
        flowState,
      );
    };
    refreshGettingStarted();
    renderProtoStatus(elements.protoStatus);
    renderOverview(elements.overview, status);
    renderSafety(elements.safety);

    renderConfig(elements.config, config, async (resultEl, button) => {
      button.disabled = true;
      safeSetText(resultEl, "Validating...");
      try {
        const result = await api.postConfigValidate();
        renderValidateConfigResult(result, resultEl);
      } catch (error) {
        const message = error instanceof Error ? error.message : "request failed";
        safeSetText(resultEl, `Validation failed: ${message}`);
      } finally {
        button.disabled = false;
      }
    });

    renderProviders(elements.providers, providers);
    renderCliEngines(elements.cliEngines, cliEngines, validations);
    renderTools(elements.tools, tools);
    renderCache(elements.cache, cache, async (resultEl, button) => {
      button.disabled = true;
      safeSetText(resultEl, "Refreshing...");
      try {
        const result = await api.postCacheRefresh();
        renderCacheRefreshResult(result, resultEl);
      } catch (error) {
        const message = error instanceof Error ? error.message : "request failed";
        safeSetText(resultEl, `Refresh failed: ${message}`);
      } finally {
        button.disabled = false;
      }
    });

    clearAndAppend(elements.setup, createText("h2", "Setup"));
    renderSetupProviders(elements.setup, setupProviders, async (resultEl, button) => {
      button.disabled = true;
      safeSetText(resultEl, "Refreshing setup cache...");
      try {
        const result = await api.postSetupCacheRefresh();
        renderSetupActionResult(result, resultEl);
      } catch (error) {
        const message = error instanceof Error ? error.message : "request failed";
        safeSetText(resultEl, `Refresh failed: ${message}`);
      } finally {
        button.disabled = false;
      }
    });
    renderSetupCliEngines(elements.setup, setupCliEngines);
    renderBenchmarkSection(elements.benchmark, benchmarkPartners, api);
    const onMockExecuted = () => {
      flowState.mockExecuted = true;
      refreshGettingStarted();
    };
    const onCreatePlan = () => {
      flowState.planCreated = true;
      refreshGettingStarted();
      void api.getMatchmakerPlans().then((updated) => {
        renderMixedModePlansSection(elements.mixedModePlans, updated, api, () => { /* no-op nested refresh */ }, onMockExecuted);
      });
    };
    renderMatchmakerSection(elements.matchmaker, api, () => {
      flowState.previewGenerated = true;
      refreshGettingStarted();
    });
    renderMixedModePlansSection(elements.mixedModePlans, mixedPlans, api, onCreatePlan, onMockExecuted);
    renderAlphaDemoPanel(
      elements.alphaDemoPanel,
      alphaStatus,
      alphaDemoData,
      alphaReport,
      api,
    );
  } catch (error) {
    const message = error instanceof Error ? error.message : "unknown error";
    setNotice(elements.globalStatus, `Unable to load dashboard data: ${message}`, true);
  }
}

function renderAlphaDemoPanel(
  target: HTMLElement,
  status: AlphaStatusResponse,
  demoDataStatus: AlphaDemoDataStatusResponse,
  alphaReport: AlphaReportResponse,
  api: DashboardApi,
): void {
  clearAndAppend(target, createText("h2", "Alpha Demo Panel"));

  const badges = document.createElement("p");
  badges.setAttribute("data-testid", "alpha-badges");
  safeSetText(
    badges,
    "Safe local prototype · Mock-only — no provider or CLI engine calls · No secrets stored",
  );
  target.appendChild(badges);

  const warning = document.createElement("p");
  warning.setAttribute("data-testid", "alpha-warning");
  safeSetText(
    warning,
    "Synthetic demo data is not benchmark evidence.",
  );
  target.appendChild(warning);

  const latestPlanStatus = alphaReport.latest_alpha_plan_status ?? "none";
  const latestPlanIdFromReport =
    alphaReport.latest_alpha_plan_id && alphaReport.latest_alpha_plan_id !== "none"
      ? alphaReport.latest_alpha_plan_id
      : null;
  let latestPlanId: string | null = latestPlanIdFromReport;
  let latestPlanSelectionCount =
    alphaReport.latest_alpha_selected_partners_count ?? 0;

  const latestPlanSummary = document.createElement("p");
  latestPlanSummary.setAttribute("data-testid", "alpha-latest-plan");
  const latestPlanLabel = latestPlanId ?? "none";
  safeSetText(
    latestPlanSummary,
    `Latest plan: ${latestPlanLabel} · status: ${latestPlanStatus} · selected partners: ${latestPlanSelectionCount}`,
  );
  target.appendChild(latestPlanSummary);

  const statusList = document.createElement("ul");
  statusList.setAttribute("data-testid", "alpha-status-list");
  let currentDemoDataStatus = demoDataStatus;

  function renderAlphaStatusItems(statusValue: AlphaDemoDataStatusResponse): void {
    statusList.replaceChildren();
    const demoSeedLabel = statusValue.demo_data_seeded
      ? "seeded synthetic demo data"
      : "not seeded";
    const items: [string, string][] = [
      ["Execution mode", status.execution_mode],
      ["Prompt execution", String(status.prompt_execution)],
      [
        "Real provider execution",
        typeof status.real_provider_execution === "string"
          ? status.real_provider_execution
          : "false",
      ],
      ["Demo data", demoSeedLabel],
      ["Synthetic partner count", String(statusValue.synthetic_partner_count ?? 0)],
      ["Synthetic scorecard count", String(statusValue.synthetic_scorecard_count)],
    ];

    for (const [key, value] of items) {
      const li = document.createElement("li");
      li.setAttribute("data-testid", "alpha-status-item");
      safeSetText(li, `${key}: ${value}`);
      statusList.appendChild(li);
    }
  }

  renderAlphaStatusItems(currentDemoDataStatus);
  target.appendChild(statusList);

  const resultEl = document.createElement("p");
  resultEl.setAttribute("data-testid", "alpha-action-result");
  target.appendChild(resultEl);

  function makeButton(
    label: string,
    testid: string,
    onClick: () => Promise<void>,
  ): HTMLButtonElement {
    const btn = document.createElement("button");
    btn.setAttribute("data-testid", testid);
    safeSetText(btn, label);
    btn.addEventListener("click", async () => {
      btn.disabled = true;
      safeSetText(resultEl, `${label}...`);
      try {
        await onClick();
      } catch (error) {
        const message = error instanceof Error ? error.message : "request failed";
        safeSetText(resultEl, `Error: ${message}`);
      } finally {
        btn.disabled = false;
      }
    });
    return btn;
  }

  const seedBtn = makeButton("Seed Demo Data", "alpha-seed-btn", async () => {
    const r = await api.postAlphaSeedDemoData();
    currentDemoDataStatus = await api.getAlphaDemoDataStatus();
    renderAlphaStatusItems(currentDemoDataStatus);
    const msg = r.idempotent ? "Already seeded (idempotent)" : `Seeded ${r.seeded} row(s)`;
    safeSetText(resultEl, msg);
  });
  target.appendChild(seedBtn);

  const clearBtn = makeButton("Clear Demo Data", "alpha-clear-btn", async () => {
    const r = await api.postAlphaClearDemoData();
    currentDemoDataStatus = await api.getAlphaDemoDataStatus();
    renderAlphaStatusItems(currentDemoDataStatus);
    latestPlanId = null;
    latestPlanSelectionCount = 0;
    safeSetText(
      latestPlanSummary,
      "Latest plan: none · status: none · selected partners: 0",
    );
    executeMockBtn.disabled = true;
    safeSetText(resultEl, `Cleared ${r.cleared} row(s)`);
  });
  target.appendChild(clearBtn);

  const previewBtn = makeButton(
    "Preview Demo Flow",
    "alpha-preview-btn",
    async () => {
      const r = await api.postAlphaDemoFlowPreview();
      safeSetText(
        resultEl,
        `Preview: ${r.preview} (partners available: ${r.available_partners})`,
      );
    },
  );
  target.appendChild(previewBtn);

  const createPlanBtn = makeButton(
    "Create Mock Plan",
    "alpha-create-plan-btn",
    async () => {
      const r = await api.postAlphaDemoFlowCreatePlan();
      latestPlanId = r.plan_id;
      latestPlanSelectionCount = r.selected_partners_count ?? latestPlanSelectionCount;
      safeSetText(
        latestPlanSummary,
        `Latest plan: ${r.plan_id} · status: planned · selected partners: ${latestPlanSelectionCount}`,
      );
      executeMockBtn.disabled = false;
      safeSetText(resultEl, `Plan created: ${r.plan_id} (mode: ${r.execution_mode})`);
    },
  );
  target.appendChild(createPlanBtn);

  const executeMockBtn = makeButton(
    "Execute Mock Plan",
    "alpha-execute-mock-btn",
    async () => {
      if (!latestPlanId) {
        safeSetText(resultEl, "Create a plan first before executing mock flow.");
        return;
      }
      const r = await api.postAlphaDemoFlowExecuteMock({ plan_id: latestPlanId });
      safeSetText(
        latestPlanSummary,
        `Latest plan: ${r.plan_id} · status: ${r.status} · selected partners: ${latestPlanSelectionCount}`,
      );
      safeSetText(resultEl, `${r.message} (status: ${r.status})`);
    },
  );
  executeMockBtn.disabled = latestPlanId === null;
  target.appendChild(executeMockBtn);

  const exportReportBtn = makeButton(
    "Export Alpha Report",
    "alpha-export-report-btn",
    async () => {
      const report = await api.getAlphaReport();
      const reportText = JSON.stringify(report, null, 2);
      const blob = new Blob([reportText], { type: "application/json" });
      const objectUrl = URL.createObjectURL(blob);
      try {
        const link = document.createElement("a");
        link.href = objectUrl;
        link.download = "cortex-alpha-report.json";
        document.body.appendChild(link);
        link.click();
        document.body.removeChild(link);
      } finally {
        URL.revokeObjectURL(objectUrl);
      }
      safeSetText(resultEl, "Exported cortex-alpha-report.json");
    },
  );
  target.appendChild(exportReportBtn);
}
