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
  | "getModels"
  | "getDynamicTools"
  | "getRoutingPlan"
  | "getTokenReport"
  | "getProviderParity"
>;

interface DashboardElements {
  globalStatus: HTMLElement;
  homeSummary: HTMLElement;
  quickActions: HTMLElement;
  readiness: HTMLElement;
  notImplemented: HTMLElement;
  cliCommands: HTMLElement;
  timeline: HTMLElement;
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
  execStatus: HTMLElement;
  localData: HTMLElement;
  providerModels: HTMLElement;
  dynamicToolsPanel: HTMLElement;
  partnerRouting: HTMLElement;
  tokenReduction: HTMLElement;
  providerParity: HTMLElement;
}

interface FlowState {
  previewGenerated: boolean;
  planCreated: boolean;
  mockExecuted: boolean;
}

interface LocalDemoProgress {
  setupViewed: boolean;
  demoDataSeeded: boolean;
  benchmarkViewed: boolean;
  previewGenerated: boolean;
  planCreated: boolean;
  mockExecuted: boolean;
  reportExported: boolean;
  latestPlanId?: string;
  updatedAt?: string;
}

interface TimelineEntry {
  at: string;
  event: string;
  details?: string;
}

const LOCAL_PROGRESS_KEY = "cortex.alpha.localProgress";
const LOCAL_TIMELINE_KEY = "cortex.alpha.timeline";

function emptyProgress(): LocalDemoProgress {
  return {
    setupViewed: false,
    demoDataSeeded: false,
    benchmarkViewed: false,
    previewGenerated: false,
    planCreated: false,
    mockExecuted: false,
    reportExported: false,
  };
}

function loadLocalProgress(): LocalDemoProgress {
  try {
    const raw = window.localStorage.getItem(LOCAL_PROGRESS_KEY);
    if (!raw) return emptyProgress();
    const parsed = JSON.parse(raw) as Partial<LocalDemoProgress>;
    return {
      ...emptyProgress(),
      ...parsed,
    };
  } catch {
    return emptyProgress();
  }
}

function saveLocalProgress(progress: LocalDemoProgress): void {
  const safe: LocalDemoProgress = {
    setupViewed: progress.setupViewed,
    demoDataSeeded: progress.demoDataSeeded,
    benchmarkViewed: progress.benchmarkViewed,
    previewGenerated: progress.previewGenerated,
    planCreated: progress.planCreated,
    mockExecuted: progress.mockExecuted,
    reportExported: progress.reportExported,
    ...(progress.latestPlanId !== undefined ? { latestPlanId: progress.latestPlanId } : {}),
    updatedAt: new Date().toISOString(),
  };
  window.localStorage.setItem(LOCAL_PROGRESS_KEY, JSON.stringify(safe));
}

function loadTimeline(): TimelineEntry[] {
  try {
    const raw = window.localStorage.getItem(LOCAL_TIMELINE_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw) as TimelineEntry[];
    if (!Array.isArray(parsed)) return [];
    return parsed.filter((entry) => typeof entry?.event === "string").slice(-50);
  } catch {
    return [];
  }
}

function saveTimeline(entries: TimelineEntry[]): void {
  window.localStorage.setItem(LOCAL_TIMELINE_KEY, JSON.stringify(entries.slice(-50)));
}

function appendTimelineEvent(entries: TimelineEntry[], event: string, details?: string): TimelineEntry[] {
  const safeDetails = details !== undefined ? String(details).slice(0, 120) : undefined;
  const updated = [...entries, { at: new Date().toISOString(), event, details: safeDetails }].slice(-50);
  saveTimeline(updated);
  return updated;
}

function resetLocalProgressAndTimeline(): void {
  window.localStorage.removeItem(LOCAL_PROGRESS_KEY);
  window.localStorage.removeItem(LOCAL_TIMELINE_KEY);
}

function copyTextSafe(text: string): boolean {
  if (navigator.clipboard && navigator.clipboard.writeText) {
    void navigator.clipboard.writeText(text);
    return true;
  }
  return false;
}

function downloadTextFile(filename: string, content: string, mimeType: string): void {
  const blob = new Blob([content], { type: mimeType });
  const objectUrl = URL.createObjectURL(blob);
  try {
    const link = document.createElement("a");
    link.href = objectUrl;
    link.download = filename;
    document.body.appendChild(link);
    link.click();
    document.body.removeChild(link);
  } finally {
    URL.revokeObjectURL(objectUrl);
  }
}

function buildAlphaReportMarkdown(report: AlphaReportResponse): string {
  const limitations = report.known_limitations.length
    ? report.known_limitations.map((line) => `- ${line}`).join("\n")
    : "- No limitations listed";
  return [
    "# Cortex Alpha Report",
    "",
    `- Version: ${report.version}`,
    `- Timestamp: ${report.timestamp}`,
    `- Execution mode: ${report.execution_mode}`,
    `- Real provider execution: ${report.real_provider_execution}`,
    `- CLI prompt execution: ${report.cli_prompt_execution}`,
    `- Prompt execution: ${String(report.prompt_execution)}`,
    "",
    "## Summary",
    "",
    `- Providers: ${report.provider_count}`,
    `- CLI engines: ${report.cli_engine_count}`,
    `- Partners: ${report.partner_count}`,
    `- Synthetic scorecards: ${report.synthetic_scorecard_count}`,
    `- Plans: ${report.plan_count}`,
    `- Latest alpha plan status: ${report.latest_alpha_plan_status ?? "none"}`,
    `- Latest alpha plan id: ${report.latest_alpha_plan_id ?? "none"}`,
    "",
    "## Issue Report Checklist",
    "",
    "- alpha status and doctor are green",
    "- demo data is synthetic only",
    "- latest plan is mock executed",
    "- report exported as json or markdown",
    "",
    "## Known Limitations",
    "",
    limitations,
    "",
  ].join("\n");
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
        <h1>Cortex Partner v0.1 Local Alpha</h1>
        <p class="subtitle">Local-first LLM routing sidecar</p>
        <p class="hint">Runs on your machine. API keys stay in env. No cloud account required. All alpha flows remain mock-only.</p>
      </header>
      <section id="global-status" class="notice">Loading dashboard data...</section>
      <section id="home-summary" class="card"></section>
      <section id="quick-actions" class="card"></section>
      <section id="readiness" class="card"></section>
      <section id="not-implemented" class="card"></section>
      <section id="cli-commands" class="card"></section>
      <section id="getting-started" class="card"></section>
      <section id="timeline" class="card"></section>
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
      <section id="exec-status" class="card"></section>
      <section id="provider-models" class="card"></section>
      <section id="dynamic-tools-panel" class="card"></section>
      <section id="partner-routing" class="card"></section>
      <section id="token-reduction" class="card"></section>
      <section id="provider-parity" class="card"></section>
      <section id="local-data" class="card"></section>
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
    homeSummary: get("home-summary"),
    quickActions: get("quick-actions"),
    readiness: get("readiness"),
    notImplemented: get("not-implemented"),
    cliCommands: get("cli-commands"),
    timeline: get("timeline"),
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
    execStatus: get("exec-status"),
    localData: get("local-data"),
    providerModels: get("provider-models"),
    dynamicToolsPanel: get("dynamic-tools-panel"),
    partnerRouting: get("partner-routing"),
    tokenReduction: get("token-reduction"),
    providerParity: get("provider-parity"),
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
  onResetLocalProgress: () => void,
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

  const localNote = document.createElement("p");
  localNote.className = "muted";
  safeSetText(
    localNote,
    "Progress is stored only in this browser (localStorage), not in the database.",
  );
  target.appendChild(localNote);

  const resetButton = document.createElement("button");
  resetButton.type = "button";
  resetButton.setAttribute("data-testid", "reset-local-progress");
  safeSetText(resetButton, "Reset Local Progress");
  resetButton.addEventListener("click", onResetLocalProgress);
  target.appendChild(resetButton);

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

function renderHomeSummary(target: HTMLElement, status: StatusResponse, alphaStatus: AlphaStatusResponse): void {
  const summary = document.createElement("div");
  summary.className = "grid two-col";
  summary.appendChild(renderKeyValue("Dashboard mode", "mock_only"));
  summary.appendChild(renderKeyValue("Alpha status", alphaStatus.status));
  summary.appendChild(renderKeyValue("API uptime", `${status.uptime_seconds}s`));
  summary.appendChild(renderKeyValue("Version", status.version));

  clearAndAppend(
    target,
    createText("h2", "Home"),
    createText(
      "p",
      "This prototype is safe by default: no real provider execution and no CLI prompt execution.",
    ),
    summary,
  );
}

function renderQuickActions(
  target: HTMLElement,
  onRunSafeDemo: () => void,
  onOpenBenchmark: () => void,
  onOpenMatchmaker: () => void,
): void {
  const row = document.createElement("div");
  row.className = "button-row";

  const safeDemo = document.createElement("button");
  safeDemo.type = "button";
  safeDemo.textContent = "Run Safe Demo";
  safeDemo.setAttribute("data-testid", "quick-run-safe-demo");
  safeDemo.addEventListener("click", onRunSafeDemo);
  row.appendChild(safeDemo);

  const benchmark = document.createElement("button");
  benchmark.type = "button";
  benchmark.textContent = "Open Benchmark";
  benchmark.addEventListener("click", onOpenBenchmark);
  row.appendChild(benchmark);

  const matchmaker = document.createElement("button");
  matchmaker.type = "button";
  matchmaker.textContent = "Open Matchmaker";
  matchmaker.addEventListener("click", onOpenMatchmaker);
  row.appendChild(matchmaker);

  clearAndAppend(
    target,
    createText("h2", "Quick Actions"),
    createText("p", "One-click local actions for demo day."),
    row,
  );
}

function renderReadiness(target: HTMLElement, progress: LocalDemoProgress): void {
  const items = [
    `Setup checked: ${formatStatus(progress.setupViewed)}`,
    `Benchmark viewed: ${formatStatus(progress.benchmarkViewed)}`,
    `Preview created: ${formatStatus(progress.previewGenerated)}`,
    `Plan persisted: ${formatStatus(progress.planCreated)}`,
    `Mock executed: ${formatStatus(progress.mockExecuted)}`,
    `Report exported: ${formatStatus(progress.reportExported)}`,
  ];
  clearAndAppend(target, createText("h2", "Readiness"), renderList(items, { emptyText: "No readiness items" }));
}

function renderNotImplemented(target: HTMLElement): void {
  const items = [
    "Real provider execution",
    "CLI prompt execution",
    "LanceDB semantic memory integration",
    "CI/CD automation and hosted deployment",
  ];
  clearAndAppend(
    target,
    createText("h2", "Not Implemented (By Design)"),
    renderList(items, { emptyText: "No gaps listed" }),
  );
}

function renderCliCommandsCard(target: HTMLElement): void {
  const commands = [
    "cortex alpha status",
    "cortex alpha doctor",
    "cortex alpha guide",
    "cortex alpha report --markdown",
    "cortex dashboard routes",
  ];

  const list = document.createElement("div");
  for (const command of commands) {
    const row = document.createElement("div");
    row.className = "button-row";
    const text = document.createElement("code");
    text.textContent = command;
    row.appendChild(text);
    const copyBtn = document.createElement("button");
    copyBtn.type = "button";
    copyBtn.textContent = "Copy";
    copyBtn.addEventListener("click", () => copyTextSafe(command));
    row.appendChild(copyBtn);
    list.appendChild(row);
  }

  clearAndAppend(target, createText("h2", "CLI Commands"), list);
}

function renderTimeline(target: HTMLElement, entries: TimelineEntry[]): void {
  const copyButton = document.createElement("button");
  copyButton.type = "button";
  copyButton.textContent = "Copy Timeline Summary";
  copyButton.setAttribute("data-testid", "copy-timeline-summary");
  copyButton.addEventListener("click", () => {
    const summary = entries
      .map((entry) => `${entry.at} | ${entry.event}${entry.details ? ` | ${entry.details}` : ""}`)
      .join("\n");
    copyTextSafe(summary || "No timeline events yet.");
  });

  const listItems = entries
    .slice()
    .reverse()
    .map((entry) => `${entry.at} - ${entry.event}${entry.details ? ` (${entry.details})` : ""}`);

  clearAndAppend(
    target,
    createText("h2", "Alpha Session Timeline"),
    createText("p", "Stored in browser localStorage. Use reset in Getting Started to clear."),
    copyButton,
    renderList(listItems, { emptyText: "No timeline events yet" }),
  );
}

function renderExecStatus(
  target: HTMLElement,
  status: Awaited<ReturnType<DashboardApi["getStatus"]>>,
): void {
  clearAndAppend(target, createText("h2", "Real Execution Status"));

  const info = document.createElement("div");
  info.setAttribute("data-testid", "exec-status-info");

  const gates = status.feature_flags;
  const gateItems = [
    `CORTEX_ENABLE_REAL_PROVIDERS: ${gates.real_providers_enabled ? "yes" : "no"}`,
    `CORTEX_ENABLE_REAL_EXECUTION: ${gates.real_providers_enabled ? "yes" : "no"}`,
  ];

  info.appendChild(createText("p", "CLI-only real execution. Dashboard read-only."));
  info.appendChild(createText("p", "Dashboard real execution is not implemented."));
  info.appendChild(renderList(gateItems, { emptyText: "Gate status unknown" }));

  const cmd = document.createElement("code");
  safeSetText(cmd, 'cortex exec real --text "..." --provider <id>');
  info.appendChild(cmd);

  target.appendChild(info);
}

function renderLocalData(
  target: HTMLElement,
  status: Awaited<ReturnType<DashboardApi["getStatus"]>>,
): void {
  clearAndAppend(target, createText("h2", "Local Data"));

  const info = document.createElement("div");
  info.setAttribute("data-testid", "local-data-info");

  const items = [
    "All data stored locally in SQLite. No cloud upload.",
    "API keys remain in environment variables only.",
    "Use the dashboard to inspect local demo state safely.",
  ];
  info.appendChild(renderList(items, { emptyText: "" }));

  const actions = document.createElement("div");
  actions.setAttribute("data-testid", "local-data-actions");
  actions.className = "button-row";

  const clearBtn = document.createElement("button");
  clearBtn.textContent = "Clear Demo Data (via API)";
  clearBtn.setAttribute("data-testid", "clear-demo-btn");
  actions.appendChild(clearBtn);

  const resetBtn = document.createElement("button");
  resetBtn.textContent = "Reset Local Progress";
  resetBtn.setAttribute("data-testid", "local-data-reset-btn");
  actions.appendChild(resetBtn);

  const dbPath = document.createElement("p");
  safeSetText(dbPath, `Database: ${status.db_path || "local SQLite"}`);
  dbPath.setAttribute("data-testid", "local-db-path");
  actions.appendChild(dbPath);

  const todo = document.createElement("p");
  safeSetText(todo, "Backup and export remain explicit manual operations in this phase.");
  todo.setAttribute("data-testid", "backup-placeholder");
  actions.appendChild(todo);

  info.appendChild(actions);
  target.appendChild(info);
}

function renderProviderModels(target: HTMLElement, api: DashboardApi): void {
  clearAndAppend(target, createText("h2", "Provider Models"));
  const info = document.createElement("div");
  info.setAttribute("data-testid", "provider-models-info");

  const refreshBtn = document.createElement("button");
  refreshBtn.textContent = "Refresh Models";
  refreshBtn.setAttribute("data-testid", "refresh-models-btn");
  refreshBtn.onclick = () => {
    location.reload();
  };
  info.appendChild(refreshBtn);

  const status = document.createElement("p");
  status.textContent = "Loading...";
  info.appendChild(status);
  target.appendChild(info);

  api.getModels().then((resp) => {
    status.textContent = "";
    const providers = resp.providers || [];
    if (providers.length === 0) {
      status.textContent = "No provider models available.";
    }
    for (const provider of providers) {
      const card = document.createElement("div");
      card.className = "model-card";
      card.setAttribute("data-testid", `model-card-${provider.provider_id}`);
      card.appendChild(createText("strong", provider.display_name));
      card.appendChild(
        createText(
          "p",
          `Key: ${provider.key_present ? "present" : "missing"} | Recommended: ${provider.recommended_model || "none"}`,
        ),
      );

      const sel = document.createElement("select");
      sel.setAttribute("data-testid", `model-select-${provider.provider_id}`);
      const opt0 = document.createElement("option");
      opt0.textContent = "-- select model --";
      opt0.value = "";
      sel.appendChild(opt0);
      for (const model of provider.models) {
        const badge = model.quality === "deprecated"
          ? " [DEPR]"
          : model.quality === "unsupported_tools"
            ? " [NO TOOLS]"
            : model.quality === "empty_output"
              ? " [UNSTABLE]"
              : "";
        const opt = document.createElement("option");
        opt.textContent = `${model.model} (${model.quality})${badge}`;
        opt.value = model.model;
        if (model.model === provider.selected_model) {
          opt.selected = true;
        }
        sel.appendChild(opt);
      }
      sel.onchange = () => {
        if (sel.value) {
          void fetch(`/api/models/${provider.provider_id}/selected`, {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({ model_id: sel.value }),
          })
            .then(() => {
              status.textContent = `Selected: ${sel.value}`;
            })
            .catch(() => {
              status.textContent = "Selection failed.";
            });
          return;
        }

        void fetch(`/api/models/${provider.provider_id}/selected`, {
          method: "DELETE",
        })
          .then(() => {
            status.textContent = "Selection cleared.";
          })
          .catch(() => {
            status.textContent = "Selection clear failed.";
          });
      };
      card.appendChild(sel);

      const autoLbl = document.createElement("label");
      const autoCb = document.createElement("input");
      autoCb.type = "checkbox";
      autoCb.checked = provider.auto_model_enabled === true;
      autoCb.setAttribute("data-testid", `auto-toggle-${provider.provider_id}`);
      autoCb.onchange = () => {
        void fetch(`/api/models/${provider.provider_id}/auto`, {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ enabled: autoCb.checked }),
        })
          .then(() => {
            status.textContent = `Auto ${autoCb.checked ? "enabled" : "disabled"}`;
          })
          .catch(() => {
            status.textContent = "Auto toggle failed.";
          });
      };
      autoLbl.appendChild(autoCb);
      autoLbl.appendChild(document.createTextNode(" Auto"));
      card.appendChild(autoLbl);

      if (provider.recommended_model && provider.recommendation_reason) {
        card.appendChild(createText("p", provider.recommendation_reason));
      }
      info.appendChild(card);
    }
    if (info.querySelectorAll(".model-card").length === 0) {
      status.textContent = "Provider models unavailable.";
    }
  }).catch(() => {
    status.textContent = "Provider models unavailable. Check server.";
  });
}

function renderDynamicToolsPanel(target: HTMLElement, api: DashboardApi): void {
  clearAndAppend(target, createText("h2", "Dynamic Tools"));
  const info = document.createElement("div");
  info.setAttribute("data-testid", "dynamic-tools-info");
  const status = document.createElement("p");
  status.textContent = "Loading...";
  info.appendChild(status);
  target.appendChild(info);

  api.getDynamicTools().then((resp) => {
    status.textContent = "";
    const tools = resp.tools || [];
    if (tools.length === 0) {
      status.textContent = "No dynamic tools.";
    }
    for (const tool of tools) {
      const row = document.createElement("div");
      const cb = document.createElement("input");
      cb.type = "checkbox";
      cb.checked = tool.enabled;
      cb.setAttribute("data-testid", `tool-toggle-${tool.tool_id.replace(/\./g, "-")}`);
      if (tool.safety_level !== "readonly") {
        cb.disabled = true;
      }
      cb.onchange = () => {
        void fetch(`/api/tools/dynamic/${tool.tool_id}/enabled`, {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ enabled: cb.checked }),
        })
          .then(() => {
            status.textContent = `${tool.tool_id}: ${cb.checked ? "enabled" : "disabled"}`;
            window.setTimeout(() => {
              status.textContent = "";
            }, 2500);
          })
          .catch(() => {
            status.textContent = "Toggle failed.";
            cb.checked = !cb.checked;
          });
      };
      row.appendChild(cb);
      row.appendChild(document.createTextNode(
        ` ${tool.tool_id} - ${tool.safety_level}${tool.mcp_exposed ? " [MCP]" : ""}${tool.provider_native_compatible ? " [native]" : ""}${tool.safety_level !== "readonly" ? " (locked)" : ""}`,
      ));
      info.appendChild(row);
    }
    info.appendChild(createText("p", "Write and mutating tools stay disabled in the browser."));
  }).catch(() => {
    status.textContent = "Dynamic tools unavailable.";
  });
}

function renderPartnerRouting(target: HTMLElement, api: DashboardApi): void {
  clearAndAppend(target, createText("h2", "Partner Routing"));
  const info = document.createElement("div");
  info.setAttribute("data-testid", "partner-routing-info");

  const useCase = document.createElement("select");
  useCase.setAttribute("data-testid", "routing-use-case");
  for (const value of [
    "repo_summary",
    "provider_report",
    "diff_triage",
    "issue_report",
    "local_data",
    "acceptance_summary",
    "coding_help_readonly",
    "provider_selection",
  ]) {
    const option = document.createElement("option");
    option.value = value;
    option.textContent = value;
    useCase.appendChild(option);
  }

  const mode = document.createElement("select");
  mode.setAttribute("data-testid", "routing-mode");
  for (const value of ["auto", "hybrid"]) {
    const option = document.createElement("option");
    option.value = value;
    option.textContent = value;
    mode.appendChild(option);
  }

  const btn = document.createElement("button");
  btn.textContent = "Get Plan";
  btn.setAttribute("data-testid", "routing-refresh");
  info.appendChild(useCase);
  info.appendChild(mode);
  info.appendChild(btn);

  const status = document.createElement("p");
  info.appendChild(status);
  target.appendChild(info);

  const fetchPlan = () => {
    status.textContent = "Loading...";
    const endpoint = mode.value === "hybrid"
      ? `hybrid-plan?use_case=${useCase.value}`
      : `auto-select?use_case=${useCase.value}`;
    api.getRoutingPlan(endpoint)
      .then((resp) => {
        status.textContent = resp.plan
          ? `${resp.plan.mode} | ${resp.plan.selected_provider || "auto"} | ${resp.plan.selected_model || "auto"}`
          : "No plan available.";
      })
      .catch(() => {
        status.textContent = "Routing plan unavailable.";
      });
  };

  btn.onclick = fetchPlan;
  fetchPlan();
}

function renderTokenReduction(target: HTMLElement, api: DashboardApi): void {
  clearAndAppend(target, createText("h2", "Token Reduction"));
  const info = document.createElement("div");
  info.setAttribute("data-testid", "token-reduction-info");
  const btn = document.createElement("button");
  btn.textContent = "Refresh Report";
  btn.setAttribute("data-testid", "token-refresh");
  info.appendChild(btn);

  const status = document.createElement("p");
  info.appendChild(status);
  target.appendChild(info);

  const load = () => {
    status.textContent = "Loading...";
    api.getTokenReport()
      .then((resp) => {
        const report = resp.report;
        status.textContent = report?.scenarios && report.scenarios.length > 0
          ? report.scenarios.map((scenario) =>
            `${scenario.scenario}: ${scenario.baseline_total_tokens}->${scenario.optimized_total_tokens} (${scenario.total_reduction_percent}%)`
          ).join(" | ")
          : "No benchmarks yet. Run: cortex partner benchmark-tokens --use-tools --large";
      })
      .catch(() => {
        status.textContent = "Token report unavailable.";
      });
  };

  btn.onclick = load;
  load();
}

function renderProviderParity(target: HTMLElement, api: DashboardApi): void {
  clearAndAppend(target, createText("h2", "Provider Tool Parity"));
  const info = document.createElement("div");
  info.setAttribute("data-testid", "provider-parity-info");
  const btn = document.createElement("button");
  btn.textContent = "Refresh Parity";
  btn.setAttribute("data-testid", "parity-refresh");
  info.appendChild(btn);

  const status = document.createElement("p");
  info.appendChild(status);
  target.appendChild(info);

  const load = () => {
    status.textContent = "Loading...";
    api.getProviderParity()
      .then((resp) => {
        const entries = resp.entries || [];
        status.textContent = entries.length > 0
          ? entries.map((entry) => `${entry.provider}:${entry.quality || "?"}`).join(" | ")
          : "No parity data.";
      })
      .catch(() => {
        status.textContent = "Provider parity unavailable.";
      });
  };

  btn.onclick = load;
  load();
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
    grid.appendChild(createText("p", "No providers configured. Check your provider config file or set an API key env var (e.g. GROQ_API_KEY or OPENROUTER_API_KEY) and restart the dashboard."));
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
    let progress = loadLocalProgress();
    let timeline = loadTimeline();

    const persistProgress = (
      patch: Partial<LocalDemoProgress>,
      event?: string,
      details?: string,
    ) => {
      progress = { ...progress, ...patch };
      saveLocalProgress(progress);
      if (event) {
        timeline = appendTimelineEvent(timeline, event, details);
      }
      renderReadiness(elements.readiness, progress);
      renderTimeline(elements.timeline, timeline);
    };

    if (!progress.setupViewed) {
      persistProgress({ setupViewed: true }, "setup checked");
    }
    if (!progress.benchmarkViewed) {
      persistProgress({ benchmarkViewed: benchmarkPartners.partners.length > 0 }, "benchmark viewed");
    }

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
        () => {
          resetLocalProgressAndTimeline();
          void refreshDashboard(elements, api);
        },
      );
    };

    renderHomeSummary(elements.homeSummary, status, alphaStatus);
    renderNotImplemented(elements.notImplemented);
    renderCliCommandsCard(elements.cliCommands);
    renderReadiness(elements.readiness, progress);
    renderTimeline(elements.timeline, timeline);

    refreshGettingStarted();

    const tryRunSafeDemo = () => {
      const button = elements.quickActions.querySelector<HTMLButtonElement>("[data-testid='quick-run-safe-demo']");
      const alphaRun = elements.alphaDemoPanel.querySelector<HTMLButtonElement>("[data-testid='run-safe-demo']");
      elements.alphaDemoPanel.scrollIntoView({ behavior: "smooth", block: "start" });
      if (button) button.disabled = true;
      if (alphaRun) alphaRun.click();
      if (button) {
        window.setTimeout(() => {
          button.disabled = false;
        }, 1200);
      }
    };

    renderQuickActions(
      elements.quickActions,
      tryRunSafeDemo,
      () => elements.benchmark.scrollIntoView({ behavior: "smooth", block: "start" }),
      () => elements.matchmaker.scrollIntoView({ behavior: "smooth", block: "start" }),
    );

    renderProtoStatus(elements.protoStatus);
    renderOverview(elements.overview, status);
    renderSafety(elements.safety);
    renderExecStatus(elements.execStatus, status);
    renderLocalData(elements.localData, status);
    renderProviderModels(elements.providerModels, api);
    renderDynamicToolsPanel(elements.dynamicToolsPanel, api);
    renderPartnerRouting(elements.partnerRouting, api);
    renderTokenReduction(elements.tokenReduction, api);
    renderProviderParity(elements.providerParity, api);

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
        persistProgress({}, "cache refreshed", result.refreshed_at);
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
      persistProgress({ mockExecuted: true }, "mock execution completed");
      refreshGettingStarted();
    };
    const onCreatePlan = () => {
      flowState.planCreated = true;
      persistProgress({ planCreated: true }, "mixed plan persisted");
      refreshGettingStarted();
      api.getMatchmakerPlans().then((updated) => {
        renderMixedModePlansSection(elements.mixedModePlans, updated, api, () => { /* no-op nested refresh */ }, onMockExecuted);
      });
    };
    renderMatchmakerSection(elements.matchmaker, api, () => {
      flowState.previewGenerated = true;
      persistProgress({ previewGenerated: true }, "matchmaker preview created");
      refreshGettingStarted();
    });
    renderMixedModePlansSection(elements.mixedModePlans, mixedPlans, api, onCreatePlan, onMockExecuted);
    renderAlphaDemoPanel(
      elements.alphaDemoPanel,
      alphaStatus,
      alphaDemoData,
      alphaReport,
      api,
      persistProgress,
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
  persistProgress: (
    patch: Partial<LocalDemoProgress>,
    event?: string,
    details?: string,
  ) => void,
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

  const runSafeDemoState = document.createElement("ul");
  runSafeDemoState.setAttribute("data-testid", "alpha-safe-demo-state");
  const runSafeDemoSteps = [
    "Seed demo data",
    "Preview demo flow",
    "Create mock plan",
    "Execute mock plan",
    "Generate alpha report",
  ];
  const stepElements = runSafeDemoSteps.map((label) => {
    const li = document.createElement("li");
    safeSetText(li, `${label}: pending`);
    runSafeDemoState.appendChild(li);
    return li;
  });
  target.appendChild(runSafeDemoState);

  const setSafeDemoStep = (idx: number, stateLabel: string): void => {
    const step = stepElements[idx];
    if (step) {
      safeSetText(step, `${runSafeDemoSteps[idx]}: ${stateLabel}`);
    }
  };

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
    persistProgress({ demoDataSeeded: true }, "demo data seeded", `seeded=${r.seeded}`);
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
    persistProgress({
      demoDataSeeded: currentDemoDataStatus.demo_data_seeded,
      planCreated: false,
      mockExecuted: false,
      previewGenerated: false,
      latestPlanId: undefined,
    });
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
      persistProgress({ previewGenerated: true }, "matchmaker preview created", "alpha demo panel");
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
      persistProgress({ planCreated: true, latestPlanId: r.plan_id }, "mixed plan persisted", r.plan_id);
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
      persistProgress({ mockExecuted: true }, "mock execution completed", r.plan_id);
      safeSetText(
        latestPlanSummary,
        `Latest plan: ${r.plan_id} · status: ${r.status} · selected partners: ${latestPlanSelectionCount}`,
      );
      safeSetText(resultEl, `${r.message} (status: ${r.status})`);
    },
  );
  executeMockBtn.disabled = latestPlanId === null;
  target.appendChild(executeMockBtn);

  const runSafeDemoBtn = makeButton(
    "Run Safe Demo",
    "run-safe-demo",
    async () => {
      let currentStep = 0;
      try {
        setSafeDemoStep(0, "running");
        const seeded = await api.postAlphaSeedDemoData();
        currentDemoDataStatus = await api.getAlphaDemoDataStatus();
        renderAlphaStatusItems(currentDemoDataStatus);
        persistProgress({ demoDataSeeded: true }, "demo data seeded", `seeded=${seeded.seeded}`);
        setSafeDemoStep(0, "done");

        currentStep = 1;
        setSafeDemoStep(1, "running");
        const preview = await api.postAlphaDemoFlowPreview();
        persistProgress({ previewGenerated: true }, "matchmaker preview created", `partners=${preview.available_partners}`);
        setSafeDemoStep(1, "done");

        currentStep = 2;
        setSafeDemoStep(2, "running");
        const created = await api.postAlphaDemoFlowCreatePlan();
        latestPlanId = created.plan_id;
        latestPlanSelectionCount = created.selected_partners_count ?? latestPlanSelectionCount;
        safeSetText(
          latestPlanSummary,
          `Latest plan: ${created.plan_id} · status: planned · selected partners: ${latestPlanSelectionCount}`,
        );
        executeMockBtn.disabled = false;
        persistProgress({ planCreated: true, latestPlanId: created.plan_id }, "mixed plan persisted", created.plan_id);
        setSafeDemoStep(2, "done");

        currentStep = 3;
        setSafeDemoStep(3, "running");
        const executed = await api.postAlphaDemoFlowExecuteMock({ plan_id: created.plan_id });
        safeSetText(
          latestPlanSummary,
          `Latest plan: ${executed.plan_id} · status: ${executed.status} · selected partners: ${latestPlanSelectionCount}`,
        );
        persistProgress({ mockExecuted: true }, "mock execution completed", executed.plan_id);
        setSafeDemoStep(3, "done");

        currentStep = 4;
        setSafeDemoStep(4, "running");
        const report = await api.getAlphaReport();
        persistProgress({ reportExported: true }, "alpha report generated", report.latest_alpha_plan_id ?? "none");
        setSafeDemoStep(4, "done");

        safeSetText(
          resultEl,
          `Safe demo completed: ${executed.plan_id} (${executed.status}), providers=${report.provider_count}, scorecards=${report.synthetic_scorecard_count}`,
        );
      } catch (err) {
        setSafeDemoStep(currentStep, "failed");
        throw err;
      }
    },
  );
  target.appendChild(runSafeDemoBtn);

  const exportReportBtn = makeButton(
    "Download Alpha Report JSON",
    "alpha-export-report-btn",
    async () => {
      const report = await api.getAlphaReport();
      const reportText = JSON.stringify(report, null, 2);
      downloadTextFile("cortex-alpha-report.json", reportText, "application/json");
      persistProgress({ reportExported: true }, "alpha report generated", "json export");
      safeSetText(resultEl, "Exported cortex-alpha-report.json");
    },
  );
  target.appendChild(exportReportBtn);

  const downloadMdBtn = makeButton(
    "Download Alpha Report Markdown",
    "alpha-export-markdown-btn",
    async () => {
      const report = await api.getAlphaReport();
      const markdown = buildAlphaReportMarkdown(report);
      downloadTextFile("cortex-alpha-report.md", markdown, "text/markdown");
      persistProgress({ reportExported: true }, "alpha report generated", "markdown export");
      safeSetText(resultEl, "Exported cortex-alpha-report.md");
    },
  );
  target.appendChild(downloadMdBtn);

  const copyMdBtn = makeButton(
    "Copy Alpha Report Markdown",
    "alpha-copy-markdown-btn",
    async () => {
      const report = await api.getAlphaReport();
      const markdown = buildAlphaReportMarkdown(report);
      const copied = copyTextSafe(markdown);
      persistProgress({ reportExported: true }, "alpha report generated", "markdown copied");
      safeSetText(resultEl, copied ? "Copied alpha report markdown" : "Clipboard not available — use Download instead");
    },
  );
  target.appendChild(copyMdBtn);
}
