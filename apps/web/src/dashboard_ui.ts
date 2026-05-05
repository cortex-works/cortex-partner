import type {
  BenchmarkCompareResponse,
  BenchmarkPartnersResponse,
  BenchmarkRecommendResponse,
  CacheRefreshResponse,
  CliEngineValidation,
  ConfigValidateResponse,
  SetupActionResponse,
  SetupCliEnginesResponse,
  SetupProvidersResponse,
  StatusResponse,
} from "./types";
import type * as apiModule from "./api";
import { formatStatus } from "./safety";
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
  safety: HTMLElement;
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
        <p class="subtitle">Phase 1.24 Partner Benchmark UX</p>
        <p class="hint">Local API at /api/*, browser UI at /</p>
      </header>
      <section id="global-status" class="notice">Loading dashboard data...</section>
      <section id="overview" class="card"></section>
      <section id="config" class="card"></section>
      <section id="providers" class="card"></section>
      <section id="cli-engines" class="card"></section>
      <section id="tools" class="card"></section>
      <section id="cache" class="card"></section>
      <section id="setup" class="card"></section>
      <section id="benchmark" class="card"></section>
      <section id="safety" class="card"></section>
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
    overview: get("overview"),
    config: get("config"),
    providers: get("providers"),
    cliEngines: get("cli-engines"),
    tools: get("tools"),
    cache: get("cache"),
    setup: get("setup"),
    benchmark: get("benchmark"),
    safety: get("safety"),
  };
}

function setNotice(target: HTMLElement, message: string, isError = false): void {
  safeSetText(target, message);
  target.classList.toggle("error", isError);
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
    grid.appendChild(createText("p", "No providers available."));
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
    grid.appendChild(createText("p", "No engines available."));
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
    container.appendChild(createText("p", response.message ?? "No benchmark summaries yet."));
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

async function refreshDashboard(
  elements: DashboardElements,
  api: DashboardApi,
): Promise<void> {
  try {
    const [status, config, providers, cliEngines, validations, tools, cache, setupProviders, setupCliEngines, benchmarkPartners] =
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
      ]);

    setNotice(elements.globalStatus, "Dashboard data loaded.");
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
  } catch (error) {
    const message = error instanceof Error ? error.message : "unknown error";
    setNotice(elements.globalStatus, `Unable to load dashboard data: ${message}`, true);
  }
}
