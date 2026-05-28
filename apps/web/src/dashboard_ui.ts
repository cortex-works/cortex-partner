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
  DynamicToolInfo,
  DynamicToolDefinitionInput,
  MatchmakerPlanResponse,
  ModelInfo,
  MixedModeCreatePlanResponse,
  MixedModePlanSummary,
  MixedModePlansResponse,
  ParityEntry,
  PartnerBudget,
  PartnerPlannerGuardrails,
  PartnerPlan,
  PartnerRoute,
  PlanExecuteResponse,
  RoutingPlan,
  SetupActionResponse,
  SetupCliEnginesResponse,
  StatusResponse,
  ProviderCard,
  ProviderDefinitionInput,
  TokenReportData,
  WorkflowId,
} from "./types";
import { WORKFLOW_IDS } from "./types";
import type * as apiModule from "./api";
import {
  renderPartnerContextMemoryCard,
  type PartnerContextMemoryState,
} from "./partner_planner_context_memory";
import { renderPartnerPlannerProofStatusCard } from "./partner_planner_proof";
import {
  renderPartnerPlannerBudgetCard,
  renderPartnerPlannerPlanCard,
  renderPartnerPlannerRouteCard,
} from "./partner_planner_views";
import { escapeHtml, formatStatus } from "./safety";
import {
  capText,
  clearAndAppend,
  createText,
  redactSecretLikeText,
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
  | "postProviderDefinition"
  | "deleteProviderDefinition"
  | "postProviderEnabled"
  | "postProviderSecret"
  | "deleteProviderSecret"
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
  | "postProviderSelectedModel"
  | "deleteProviderSelectedModel"
  | "postProviderAutoModel"
  | "getDynamicTools"
  | "postDynamicToolEnabled"
  | "postDynamicToolDefinition"
  | "deleteDynamicToolDefinition"
  | "getRoutingPlan"
  | "getPartnerPlan"
  | "getPartnerBudget"
  | "getPartnerRoute"
  | "postContextIngest"
  | "getContextQuery"
  | "getTokenReport"
  | "getProviderParity"
  | "getSnapshotStatus"
  | "getSnapshotRecent"
  | "getSnapshotRead"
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
  partnerPlannerReadiness: HTMLElement;
  partnerRouting: HTMLElement;
  tokenReduction: HTMLElement;
  providerParity: HTMLElement;
  navigateToSection: (sectionId: string) => void;
}

type DashboardViewId = "overview" | "partner" | "settings" | "operations";

type SettingsWorkspaceId =
  | "config"
  | "providers"
  | "cli-engines"
  | "provider-models"
  | "dynamic-tools-panel"
  | "local-data";

const DASHBOARD_VIEWS: Array<{
  id: DashboardViewId;
  label: string;
  eyebrow: string;
  title: string;
  description: string;
}> = [
  {
    id: "overview",
    label: "Overview",
    eyebrow: "Mission control",
    title: "Local startup and review state",
    description: "See the current alpha posture, quick actions, readiness, and the local timeline without hunting through one endless page.",
  },
  {
    id: "partner",
    label: "Partner Lab",
    eyebrow: "Co-agent workflows",
    title: "Planner, routing, benchmark, and workflow proofs",
    description: "Work on partner behavior as a real co-agent: plan, route, inspect compact context, and review fixture-safe write drills from one focused workspace.",
  },
  {
    id: "settings",
    label: "Settings",
    eyebrow: "Web config workspace",
    title: "Provider, model, tool, cache, and local data controls",
    description: "This is the web UI config surface for cortex-partner: validate config, inspect providers and CLI engines, tune model selection, review dynamic tools, and manage local browser-safe state.",
  },
  {
    id: "operations",
    label: "Ops",
    eyebrow: "Boundaries and proofs",
    title: "Safety rails, execution state, and protocol status",
    description: "Keep operational boundaries legible: what is disabled, what is proof-only, and which execution surfaces remain CLI-only or metadata-only.",
  },
];

const DASHBOARD_SECTION_TO_VIEW: Record<string, DashboardViewId> = {
  "home-summary": "overview",
  "quick-actions": "overview",
  readiness: "overview",
  "getting-started": "overview",
  overview: "overview",
  timeline: "overview",
  "cli-commands": "overview",
  "not-implemented": "overview",
  benchmark: "partner",
  matchmaker: "partner",
  "mixed-mode-plans": "partner",
  "partner-planner-readiness": "partner",
  "partner-routing": "partner",
  "token-reduction": "partner",
  "provider-parity": "partner",
  "alpha-demo": "partner",
  config: "settings",
  setup: "settings",
  providers: "settings",
  "cli-engines": "settings",
  tools: "settings",
  cache: "settings",
  "provider-models": "settings",
  "dynamic-tools-panel": "settings",
  "local-data": "settings",
  safety: "operations",
  "exec-status": "operations",
  "proto-status": "operations",
};

const SETTINGS_WORKSPACES: Record<
  SettingsWorkspaceId,
  {
    eyebrow: string;
    title: string;
    description: string;
  }
> = {
  config: {
    eyebrow: "Web config workspace",
    title: "Provider, model, tool, cache, and local data controls",
    description:
      "Validate config, inspect setup, and review browser-safe cache state before drilling into provider, engine, model, or dynamic tool management.",
  },
  providers: {
    eyebrow: "Provider management",
    title: "Manage providers and provider secrets",
    description:
      "Add, edit, enable, disable, or delete custom providers and save provider API keys directly from the browser UI.",
  },
  "cli-engines": {
    eyebrow: "CLI engine workspace",
    title: "Review configured CLI engines",
    description:
      "Inspect configured CLI engines and their validation state from a focused workspace instead of a mixed settings hub.",
  },
  "provider-models": {
    eyebrow: "Model routing workspace",
    title: "Tune provider model selection",
    description:
      "Review available models per provider and persist auto/manual model routing choices in browser settings.",
  },
  "dynamic-tools-panel": {
    eyebrow: "Tool management",
    title: "Manage dynamic tool exposure and aliases",
    description:
      "Enable readonly tools, review built-in catalog details, and add, edit, or delete custom safe aliases that delegate to built-in handlers.",
  },
  "local-data": {
    eyebrow: "Local data workspace",
    title: "Inspect browser-local data and snapshots",
    description:
      "Review browser-local state, cached settings, and snapshot metadata without leaving the management workspace.",
  },
};

const SETTINGS_WORKSPACE_SECTIONS: Record<SettingsWorkspaceId, string[]> = {
  config: ["config", "setup", "cache"],
  providers: ["providers"],
  "cli-engines": ["cli-engines"],
  "provider-models": ["provider-models"],
  "dynamic-tools-panel": ["tools", "dynamic-tools-panel"],
  "local-data": ["local-data"],
};

const SETTINGS_SECTION_IDS = [
  "config",
  "setup",
  "cache",
  "providers",
  "cli-engines",
  "tools",
  "provider-models",
  "dynamic-tools-panel",
  "local-data",
] as const;

const SETTINGS_SECTION_TO_WORKSPACE: Record<string, SettingsWorkspaceId> = {
  config: "config",
  setup: "config",
  cache: "config",
  providers: "providers",
  "cli-engines": "cli-engines",
  tools: "dynamic-tools-panel",
  "provider-models": "provider-models",
  "dynamic-tools-panel": "dynamic-tools-panel",
  "local-data": "local-data",
};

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

type PartnerPlannerSectionStatus = "loading" | "success" | "error";

interface PartnerPlannerSectionState<T> {
  status: PartnerPlannerSectionStatus;
  data?: T;
  error?: string;
}

const LOCAL_PROGRESS_KEY = "cortex.alpha.localProgress";
const LOCAL_TIMELINE_KEY = "cortex.alpha.timeline";
const LOCAL_MODEL_OVERRIDES_KEY = "cortex.dashboard.providerModelOverrides";
const LOCAL_PARTNER_GUARDRAILS_KEY = "cortex.dashboard.partnerPlannerGuardrails";

type PartnerPlannerGuardrailMode = "common" | "advanced";
type PartnerPlannerGuardrailPresetId = "workflow_defaults" | "token_saver" | "balanced" | "deep_context";

interface PartnerPlannerGuardrailConfig {
  mode: PartnerPlannerGuardrailMode;
  preset: PartnerPlannerGuardrailPresetId;
  guardrails: PartnerPlannerGuardrails;
}

const PARTNER_GUARDRAIL_PRESETS: Array<{
  id: PartnerPlannerGuardrailPresetId;
  label: string;
  guardrails: PartnerPlannerGuardrails;
}> = [
  { id: "workflow_defaults", label: "Workflow defaults", guardrails: {} },
  {
    id: "token_saver",
    label: "Token saver",
    guardrails: {
      max_input_tokens: 1200,
      reserved_output_tokens: 350,
      tool_context_budget: 650,
      max_context_items: 3,
      max_preview_lines: 1,
    },
  },
  {
    id: "balanced",
    label: "Balanced",
    guardrails: {
      max_input_tokens: 2200,
      reserved_output_tokens: 600,
      tool_context_budget: 1300,
      max_context_items: 4,
      max_preview_lines: 2,
    },
  },
  {
    id: "deep_context",
    label: "Deep context",
    guardrails: {
      max_input_tokens: 4200,
      reserved_output_tokens: 900,
      tool_context_budget: 2800,
      max_context_items: 6,
      max_preview_lines: 4,
    },
  },
];

type ProviderModelOverride = {
  selected_model?: string | null;
  auto_model_enabled?: boolean;
};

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

function loadProviderModelOverrides(): Record<string, ProviderModelOverride> {
  try {
    const raw = window.localStorage.getItem(LOCAL_MODEL_OVERRIDES_KEY);
    if (!raw) return {};
    const parsed = JSON.parse(raw) as Record<string, ProviderModelOverride>;
    if (!parsed || typeof parsed !== "object") return {};
    return Object.fromEntries(
      Object.entries(parsed).filter(([, value]) => value && typeof value === "object"),
    );
  } catch {
    return {};
  }
}

function saveProviderModelOverrides(overrides: Record<string, ProviderModelOverride>): void {
  window.localStorage.setItem(LOCAL_MODEL_OVERRIDES_KEY, JSON.stringify(overrides));
}

function normalizePartnerPlannerGuardrails(
  raw: Partial<PartnerPlannerGuardrails> | null | undefined,
): PartnerPlannerGuardrails {
  const normalized: PartnerPlannerGuardrails = {};
  const assign = (key: keyof PartnerPlannerGuardrails): void => {
    const value = raw?.[key];
    if (typeof value !== "number" || !Number.isFinite(value)) {
      return;
    }
    normalized[key] = Math.max(0, Math.floor(value));
  };

  assign("max_input_tokens");
  assign("reserved_output_tokens");
  assign("tool_context_budget");
  assign("max_context_items");
  assign("max_preview_lines");
  return normalized;
}

function hasPartnerPlannerGuardrails(guardrails: PartnerPlannerGuardrails): boolean {
  return Object.keys(guardrails).length > 0;
}

function partnerGuardrailPresetById(id: string | null | undefined): PartnerPlannerGuardrailPresetId {
  return PARTNER_GUARDRAIL_PRESETS.some((preset) => preset.id === id)
    ? (id as PartnerPlannerGuardrailPresetId)
    : "workflow_defaults";
}

function partnerGuardrailPresetLabel(id: PartnerPlannerGuardrailPresetId): string {
  return PARTNER_GUARDRAIL_PRESETS.find((preset) => preset.id === id)?.label ?? "Workflow defaults";
}

function partnerGuardrailsForPreset(id: PartnerPlannerGuardrailPresetId): PartnerPlannerGuardrails {
  const preset = PARTNER_GUARDRAIL_PRESETS.find((item) => item.id === id);
  return normalizePartnerPlannerGuardrails(preset?.guardrails ?? {});
}

function partnerGuardrailsEqual(left: PartnerPlannerGuardrails, right: PartnerPlannerGuardrails): boolean {
  const normalizedLeft = normalizePartnerPlannerGuardrails(left);
  const normalizedRight = normalizePartnerPlannerGuardrails(right);
  const keys: Array<keyof PartnerPlannerGuardrails> = [
    "max_input_tokens",
    "reserved_output_tokens",
    "tool_context_budget",
    "max_context_items",
    "max_preview_lines",
  ];
  return keys.every((key) => normalizedLeft[key] === normalizedRight[key]);
}

function inferPartnerGuardrailPreset(guardrails: PartnerPlannerGuardrails): PartnerPlannerGuardrailPresetId {
  return PARTNER_GUARDRAIL_PRESETS.find((preset) => partnerGuardrailsEqual(guardrails, preset.guardrails))?.id
    ?? "workflow_defaults";
}

function loadPartnerPlannerGuardrailConfig(): PartnerPlannerGuardrailConfig {
  try {
    const raw = window.localStorage.getItem(LOCAL_PARTNER_GUARDRAILS_KEY);
    if (!raw) {
      return { mode: "common", preset: "workflow_defaults", guardrails: {} };
    }
    const parsed = JSON.parse(raw) as Partial<PartnerPlannerGuardrails> & {
      mode?: string;
      preset?: string;
    };
    const parsedGuardrails = normalizePartnerPlannerGuardrails(parsed);
    const hasStoredMode = parsed.mode === "common" || parsed.mode === "advanced";
    const mode: PartnerPlannerGuardrailMode = hasStoredMode
      ? parsed.mode as PartnerPlannerGuardrailMode
      : (hasPartnerPlannerGuardrails(parsedGuardrails) ? "advanced" : "common");
    const preset = partnerGuardrailPresetById(parsed.preset ?? inferPartnerGuardrailPreset(parsedGuardrails));
    const guardrails = mode === "common" ? partnerGuardrailsForPreset(preset) : parsedGuardrails;
    return { mode, preset, guardrails };
  } catch {
    return { mode: "common", preset: "workflow_defaults", guardrails: {} };
  }
}

function savePartnerPlannerGuardrailConfig(config: PartnerPlannerGuardrailConfig): void {
  const preset = partnerGuardrailPresetById(config.preset);
  const mode: PartnerPlannerGuardrailMode = config.mode === "advanced" ? "advanced" : "common";
  const normalized = normalizePartnerPlannerGuardrails(config.guardrails);
  if (mode === "common" && preset === "workflow_defaults" && !hasPartnerPlannerGuardrails(normalized)) {
    window.localStorage.removeItem(LOCAL_PARTNER_GUARDRAILS_KEY);
    return;
  }
  window.localStorage.setItem(LOCAL_PARTNER_GUARDRAILS_KEY, JSON.stringify({ mode, preset, ...normalized }));
}

function partnerPlannerGuardrailSummary(guardrails: PartnerPlannerGuardrails): string {
  if (!hasPartnerPlannerGuardrails(guardrails)) {
    return "workflow defaults";
  }

  const parts: string[] = [];
  if (guardrails.max_input_tokens !== undefined) {
    parts.push(`max input ${guardrails.max_input_tokens}`);
  }
  if (guardrails.reserved_output_tokens !== undefined) {
    parts.push(`output reserve ${guardrails.reserved_output_tokens}`);
  }
  if (guardrails.tool_context_budget !== undefined) {
    parts.push(`tool budget ${guardrails.tool_context_budget}`);
  }
  if (guardrails.max_context_items !== undefined) {
    parts.push(`context items ${guardrails.max_context_items}`);
  }
  if (guardrails.max_preview_lines !== undefined) {
    parts.push(`preview lines ${guardrails.max_preview_lines}`);
  }
  return parts.join(" · ");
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
  window.localStorage.removeItem(LOCAL_MODEL_OVERRIDES_KEY);
  window.localStorage.removeItem(LOCAL_PARTNER_GUARDRAILS_KEY);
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
  const settingsStore = createDashboardSharedSettingsStore(emptyDashboardSharedSettingsSnapshot());
  return refreshDashboard(elements, api, settingsStore);
}

function activateDashboardView(root: HTMLElement, viewId: DashboardViewId): void {
  for (const panel of root.querySelectorAll<HTMLElement>("[data-dashboard-view]")) {
    const active = panel.dataset.dashboardView === viewId;
    panel.hidden = !active;
    panel.classList.toggle("is-active", active);
  }

  for (const trigger of root.querySelectorAll<HTMLElement>("[data-dashboard-view-trigger]")) {
    const active = trigger.dataset.dashboardViewTrigger === viewId;
    trigger.classList.toggle("is-active", active);
    trigger.setAttribute("aria-pressed", active ? "true" : "false");
  }

  const mobileSelect = root.querySelector<HTMLSelectElement>("[data-testid='dashboard-view-select']");
  if (mobileSelect && mobileSelect.value !== viewId) {
    mobileSelect.value = viewId;
  }
}

function viewForDashboardSection(sectionId: string): DashboardViewId {
  return DASHBOARD_SECTION_TO_VIEW[sectionId] ?? "overview";
}

function settingsWorkspaceForSection(sectionId: string): SettingsWorkspaceId {
  return SETTINGS_SECTION_TO_WORKSPACE[sectionId] ?? "config";
}

function activateSettingsWorkspace(root: HTMLElement, sectionId: string): void {
  const workspaceId = settingsWorkspaceForSection(sectionId);
  const visibleSections = new Set(SETTINGS_WORKSPACE_SECTIONS[workspaceId]);

  for (const currentSectionId of SETTINGS_SECTION_IDS) {
    const section = root.querySelector<HTMLElement>(`#${currentSectionId}`);
    if (!section) {
      continue;
    }
    section.hidden = !visibleSections.has(currentSectionId);
  }

  const metadata = SETTINGS_WORKSPACES[workspaceId];
  const settingsView = root.querySelector<HTMLElement>("[data-dashboard-view='settings']");
  if (settingsView) {
    settingsView.setAttribute("data-settings-workspace", workspaceId);
  }
  const eyebrow = settingsView?.querySelector<HTMLElement>("[data-settings-eyebrow]");
  const title = settingsView?.querySelector<HTMLElement>("[data-settings-title]");
  const description = settingsView?.querySelector<HTMLElement>("[data-settings-description]");
  if (eyebrow) {
    safeSetText(eyebrow, metadata.eyebrow);
  }
  if (title) {
    safeSetText(title, metadata.title);
  }
  if (description) {
    safeSetText(description, metadata.description);
  }

  for (const shortcut of root.querySelectorAll<HTMLAnchorElement>("[data-settings-shortcut]")) {
    const active = shortcut.dataset.settingsShortcut === workspaceId;
    shortcut.className = `chip ${active ? "chip-accent" : "chip-neutral"}`;
    shortcut.setAttribute("aria-current", active ? "page" : "false");
  }
}

function navigateToDashboardSection(root: HTMLElement, sectionId: string): void {
  const target = root.querySelector<HTMLElement>(`#${sectionId}`);
  if (!target) {
    return;
  }

  const viewId = viewForDashboardSection(sectionId);
  activateDashboardView(root, viewId);
  if (viewId === "settings") {
    activateSettingsWorkspace(root, sectionId);
  }

  if (typeof window !== "undefined" && window.history?.replaceState) {
    window.history.replaceState(null, "", `#${sectionId}`);
  }

  if (typeof target.scrollIntoView === "function") {
    target.scrollIntoView({ behavior: "smooth", block: "start" });
  }
}

function renderStaticShell(root: HTMLElement): DashboardElements {
  const navMarkup = DASHBOARD_VIEWS.map((view, index) => `
      <button
        type="button"
        class="nav-button${index === 0 ? " is-active" : ""}"
        data-dashboard-view-trigger="${view.id}"
        data-testid="dashboard-nav-${view.id}"
        aria-pressed="${index === 0 ? "true" : "false"}"
      >
        <span class="nav-label">${view.label}</span>
        <span class="nav-copy">${view.title}</span>
      </button>
    `).join("");
  const mobileOptionsMarkup = DASHBOARD_VIEWS.map((view) => `
      <option value="${view.id}">${view.label}</option>
    `).join("");

  // Static-only template: no user/API values are interpolated here.
  root.innerHTML = `
    <main class="shell dashboard-shell">
      <aside class="dashboard-sidebar">
        <div class="sidebar-brand">
          <p class="sidebar-eyebrow">Cortex Partner</p>
          <h1>Worker Layer Console</h1>
          <p class="sidebar-copy">Local routing, provider readiness, compact context, and safety state.</p>
        </div>
        <nav class="dashboard-nav" data-testid="dashboard-nav">
          ${navMarkup}
        </nav>
        <div class="sidebar-note">
          <p class="sidebar-note-label">Web Settings</p>
          <p>Browser controls stay read-only or mock-only unless the CLI path explicitly enables real execution.</p>
        </div>
      </aside>
      <section class="dashboard-stage">
        <header class="hero hero-panel">
          <div class="hero-copy">
            <p class="hero-eyebrow">Operator console</p>
            <h1>Cortex Partner UI</h1>
            <p class="subtitle">Backend management for partner routing, providers, tools, cache, and safety proofs.</p>
          </div>
          <div class="hero-aside">
            <div class="badge-row">
              <span class="badge badge-accent">workspace shell</span>
              <span class="badge badge-success">local-first</span>
              <span class="badge badge-warning">mock-only browser actions</span>
            </div>
            <div class="hero-stat-grid">
              <article class="hero-stat">
                <span>Mode</span>
                <strong>Local</strong>
              </article>
              <article class="hero-stat">
                <span>Settings</span>
                <strong>Web + CLI</strong>
              </article>
              <article class="hero-stat">
                <span>Partner</span>
                <strong>Lab</strong>
              </article>
              <article class="hero-stat">
                <span>Safety</span>
                <strong>Visible</strong>
              </article>
            </div>
          </div>
        </header>

        <section id="global-status" class="notice">Loading dashboard data...</section>

        <div class="dashboard-mobile-nav">
          <label class="control-field compact-field">
            <span class="info-label">Workspace</span>
            <select data-testid="dashboard-view-select">
              ${mobileOptionsMarkup}
            </select>
          </label>
        </div>

        <div class="dashboard-views">
          <section class="dashboard-view is-active" data-dashboard-view="overview">
            <div class="view-header">
              <p class="view-eyebrow">${DASHBOARD_VIEWS[0].eyebrow}</p>
              <h2>${DASHBOARD_VIEWS[0].title}</h2>
              <p>${DASHBOARD_VIEWS[0].description}</p>
            </div>
            <div class="workspace-scroll">
              <div class="dashboard-grid dashboard-grid-overview-lead">
                <section id="home-summary" class="card card-spotlight"></section>
                <section id="quick-actions" class="card"></section>
                <section id="readiness" class="card"></section>
              </div>
              <div class="dashboard-grid dashboard-grid-overview-body">
                <section id="getting-started" class="card card-wide"></section>
                <section id="overview" class="card"></section>
                <section id="timeline" class="card card-wide"></section>
                <section id="cli-commands" class="card"></section>
                <section id="not-implemented" class="card"></section>
              </div>
            </div>
          </section>

          <section class="dashboard-view" data-dashboard-view="partner" hidden>
            <div class="view-header">
              <p class="view-eyebrow">${DASHBOARD_VIEWS[1].eyebrow}</p>
              <h2>${DASHBOARD_VIEWS[1].title}</h2>
              <p>${DASHBOARD_VIEWS[1].description}</p>
            </div>
            <div class="workspace-scroll">
              <div class="dashboard-grid dashboard-grid-partner">
                <section id="partner-planner-readiness" class="card card-spotlight"></section>
                <section id="partner-routing" class="card"></section>
                <section id="benchmark" class="card"></section>
                <section id="token-reduction" class="card"></section>
                <section id="provider-parity" class="card"></section>
                <section id="matchmaker" class="card"></section>
                <section id="mixed-mode-plans" class="card"></section>
                <section id="alpha-demo" class="card card-wide"></section>
              </div>
            </div>
          </section>

          <section class="dashboard-view" data-dashboard-view="settings" hidden>
            <div class="view-header">
              <p class="view-eyebrow" data-settings-eyebrow>${SETTINGS_WORKSPACES.config.eyebrow}</p>
              <h2 data-settings-title>${SETTINGS_WORKSPACES.config.title}</h2>
              <p data-settings-description>${SETTINGS_WORKSPACES.config.description}</p>
              <div class="view-shortcuts" data-testid="settings-shortcuts">
                <a href="#config" class="chip chip-accent" data-settings-shortcut="config">Settings Hub</a>
                <a href="#providers" class="chip chip-neutral" data-settings-shortcut="providers">Providers</a>
                <a href="#cli-engines" class="chip chip-neutral" data-settings-shortcut="cli-engines">CLI Engines</a>
                <a href="#provider-models" class="chip chip-neutral" data-settings-shortcut="provider-models">Models</a>
                <a href="#dynamic-tools-panel" class="chip chip-neutral" data-settings-shortcut="dynamic-tools-panel">Dynamic Tools</a>
                <a href="#local-data" class="chip chip-neutral" data-settings-shortcut="local-data">Local Data</a>
              </div>
            </div>
            <div class="workspace-scroll">
              <div class="dashboard-grid dashboard-grid-settings-lead">
                <section id="config" class="card card-spotlight"></section>
                <section id="setup" class="card"></section>
                <section id="cache" class="card"></section>
              </div>
              <div class="dashboard-grid dashboard-grid-settings-core">
                <section id="providers" class="card"></section>
                <section id="cli-engines" class="card"></section>
                <section id="tools" class="card"></section>
              </div>
              <div class="dashboard-grid dashboard-grid-settings-wide">
                <section id="provider-models" class="card card-wide"></section>
                <section id="dynamic-tools-panel" class="card card-wide"></section>
              </div>
              <div class="dashboard-grid dashboard-grid-settings-tail">
                <section id="local-data" class="card"></section>
              </div>
            </div>
          </section>

          <section class="dashboard-view" data-dashboard-view="operations" hidden>
            <div class="view-header">
              <p class="view-eyebrow">${DASHBOARD_VIEWS[3].eyebrow}</p>
              <h2>${DASHBOARD_VIEWS[3].title}</h2>
              <p>${DASHBOARD_VIEWS[3].description}</p>
            </div>
            <div class="workspace-scroll">
              <div class="dashboard-grid dashboard-grid-operations">
                <section id="safety" class="card card-spotlight"></section>
                <section id="exec-status" class="card"></section>
                <section id="proto-status" class="card"></section>
              </div>
            </div>
          </section>
        </div>
      </section>
    </main>
  `;

  for (const trigger of root.querySelectorAll<HTMLElement>("[data-dashboard-view-trigger]")) {
    trigger.addEventListener("click", () => {
      const viewId = trigger.dataset.dashboardViewTrigger as DashboardViewId | undefined;
      if (viewId) {
        activateDashboardView(root, viewId);
        if (viewId === "settings") {
          const hash = typeof window !== "undefined" ? window.location.hash.replace(/^#/, "") : "";
          const sectionId = viewForDashboardSection(hash) === "settings" ? hash : "config";
          navigateToDashboardSection(root, sectionId || "config");
        }
      }
    });
  }

  const mobileSelect = root.querySelector<HTMLSelectElement>("[data-testid='dashboard-view-select']");
  mobileSelect?.addEventListener("change", () => {
    const viewId = mobileSelect.value as DashboardViewId;
    activateDashboardView(root, viewId);
    if (viewId === "settings") {
      const hash = typeof window !== "undefined" ? window.location.hash.replace(/^#/, "") : "";
      const sectionId = viewForDashboardSection(hash) === "settings" ? hash : "config";
      navigateToDashboardSection(root, sectionId || "config");
    }
  });

  root.addEventListener("click", (event) => {
    const target = event.target as HTMLElement | null;
    const anchor = target?.closest<HTMLAnchorElement>("a[href^='#']");
    if (!anchor) {
      return;
    }

    const sectionId = anchor.getAttribute("href")?.slice(1);
    if (!sectionId) {
      return;
    }

    const section = root.querySelector<HTMLElement>(`#${sectionId}`);
    if (!section) {
      return;
    }

    event.preventDefault();
    navigateToDashboardSection(root, sectionId);
  });

  const initialHash = typeof window !== "undefined" ? window.location.hash.replace(/^#/, "") : "";
  if (initialHash && root.querySelector<HTMLElement>(`#${initialHash}`)) {
    navigateToDashboardSection(root, initialHash);
  } else {
    activateDashboardView(root, "overview");
    activateSettingsWorkspace(root, "config");
  }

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
    partnerPlannerReadiness: get("partner-planner-readiness"),
    partnerRouting: get("partner-routing"),
    tokenReduction: get("token-reduction"),
    providerParity: get("provider-parity"),
    alphaDemoPanel: get("alpha-demo"),
    navigateToSection: (sectionId: string) => navigateToDashboardSection(root, sectionId),
  };
}

function setNotice(target: HTMLElement, message: string, isError = false): void {
  safeSetText(target, message);
  target.classList.toggle("error", isError);
}

type UiTone = "neutral" | "accent" | "success" | "warning" | "danger";

type TokenScenario = NonNullable<TokenReportData["scenarios"]>[number];

function createSectionHeader(title: string, description: string): HTMLElement {
  const header = document.createElement("div");
  header.className = "panel-head";

  const copy = document.createElement("div");
  copy.className = "panel-copy";
  copy.appendChild(createText("h2", title));
  copy.appendChild(createText("p", description));

  header.appendChild(copy);
  return header;
}

function createBadge(label: string, tone: UiTone = "neutral", chip = false): HTMLElement {
  return createText("span", label, `${chip ? "chip" : "badge"} ${chip ? "chip" : "badge"}-${tone}`);
}

function createBadgeRow(items: Array<{ label: string; tone?: UiTone; chip?: boolean }>): HTMLElement {
  const row = document.createElement("div");
  row.className = "badge-row";
  for (const item of items) {
    row.appendChild(createBadge(item.label, item.tone ?? "neutral", item.chip ?? false));
  }
  return row;
}

function createMetricCard(label: string, value: string, detail?: string, tone: UiTone = "neutral"): HTMLElement {
  const card = document.createElement("article");
  card.className = `metric-card metric-card-${tone}`;
  card.appendChild(createText("span", label, "metric-label"));
  card.appendChild(createText("strong", value, "metric-value"));
  if (detail) {
    card.appendChild(createText("p", detail, "metric-detail"));
  }
  return card;
}

function createInfoPair(label: string, value: string): HTMLElement {
  const pair = document.createElement("div");
  pair.className = "info-pair";
  pair.appendChild(createText("span", label, "info-label"));
  pair.appendChild(createText("span", value, "info-value"));
  return pair;
}

function createInfoGrid(pairs: Array<[string, string]>): HTMLElement {
  const grid = document.createElement("div");
  grid.className = "info-grid";
  for (const [label, value] of pairs) {
    grid.appendChild(createInfoPair(label, value));
  }
  return grid;
}

function createControlField(label: string, control: HTMLElement): HTMLLabelElement {
  const field = document.createElement("label");
  field.className = "control-field";
  field.appendChild(createText("span", label, "info-label"));
  field.appendChild(control);
  return field;
}

function createChipRow(items: Array<{ label: string; tone?: UiTone }>): HTMLElement {
  const row = document.createElement("div");
  row.className = "chip-row";
  for (const item of items) {
    row.appendChild(createBadge(item.label, item.tone ?? "neutral", true));
  }
  return row;
}

function createStatusLine(message = ""): HTMLParagraphElement {
  return createText("p", message, "status-line") as HTMLParagraphElement;
}

function setStatusLine(target: HTMLElement, message: string, tone: UiTone = "neutral"): void {
  target.className = `status-line status-${tone}`;
  safeSetText(target, message, 400);
}

function toneFromBoolean(value: boolean | undefined): UiTone {
  return value ? "success" : "warning";
}

function toneFromQuality(value: string | undefined): UiTone {
  switch ((value ?? "").toLowerCase()) {
    case "good":
    case "implemented":
    case "ready":
      return "success";
    case "deprecated":
    case "unsupported_tools":
    case "mutating_disabled":
      return "warning";
    case "empty_output":
    case "missing":
      return "danger";
    default:
      return "neutral";
  }
}

function yesNo(value: boolean | undefined): string {
  return value ? "yes" : "no";
}

function humanizeWorkflowId(value: string): string {
  return value.replace(/_/g, " ");
}

const PARTNER_WORKFLOW_PRESET_DESCRIPTIONS: Record<WorkflowId, string> = {
  repo_summary: "Repository summary, status, high-level files.",
  diff_triage: "Current diff summary and risk notes.",
  bug_investigation_readonly: "Search and explain likely bug surfaces.",
  failing_test_triage: "Read-only failing test triage; no command execution.",
  code_search_and_explain: "Search code and explain matches.",
  provider_health_report: "Provider readiness and fallback summary.",
  release_readiness_check: "Local release checklist summary.",
  docs_consistency_check: "Docs and README consistency review.",
  dependency_surface_review: "Dependency/config surface overview.",
  mcp_tool_audit: "Read-only MCP tool availability and safety audit.",
  backlog_todo_scan: "Process TODO/FIXME hotspots into a bounded backlog summary.",
  single_file_write_preview: "Draft a single-file dry-run write preview without mutating the repository.",
  fixture_write_drill: "Run a temp-fixture-only apply and rollback drill outside the repository root.",
};

function describePartnerWorkflow(value: string): string {
  return PARTNER_WORKFLOW_PRESET_DESCRIPTIONS[value as WorkflowId] ?? "Workflow summary.";
}

function formatPercent(value: number | undefined): string {
  if (typeof value !== "number" || Number.isNaN(value)) {
    return "n/a";
  }
  return Number.isInteger(value) ? `${value}%` : `${value.toFixed(1)}%`;
}

function formatRatio(value: number | undefined): string {
  if (typeof value !== "number" || Number.isNaN(value)) {
    return "n/a";
  }
  return value.toFixed(2);
}

function formatLoopStatus(value: string | undefined): string {
  return value ? value.replace(/_/g, " ") : "pending";
}

function modelQualityBadges(models: ModelInfo[]): Array<{ label: string; tone: UiTone }> {
  const badges: Array<{ label: string; tone: UiTone }> = [];
  if (models.some((model) => model.quality === "deprecated")) {
    badges.push({ label: "deprecated", tone: "warning" });
  }
  if (models.some((model) => model.quality === "unsupported_tools")) {
    badges.push({ label: "no tools", tone: "warning" });
  }
  if (models.some((model) => model.quality === "empty_output")) {
    badges.push({ label: "unstable", tone: "danger" });
  }
  return badges;
}

function toolSourceSummary(tool: DynamicToolInfo): string {
  const sources: string[] = [];
  if (tool.mcp_exposed) {
    sources.push("MCP");
  }
  if (tool.provider_native_compatible) {
    sources.push("native schema");
  }
  return sources.length > 0 ? sources.join(" + ") : "local catalog";
}

interface ProviderDraftState {
  provider_id: string;
  display_name: string;
  base_url: string;
  api_key_env: string;
  model_ids_text: string;
  class_name: string;
  supports_tools: boolean;
}

interface ProviderUiRecord {
  provider_id: string;
  display_name: string;
  kind: string;
  class_name: string;
  base_url: string;
  management_origin: string;
  enabled: boolean;
  model_count: number;
  api_key_env: string;
  api_key_present: boolean;
  api_key_source: string;
}

interface DynamicToolDraftState {
  tool_id: string;
  display_name: string;
  description: string;
  category: string;
  delegate_tool_id: string;
  enabled_by_default: boolean;
}

interface DynamicToolUiRecord {
  tool_id: string;
  display_name: string;
  description: string;
  category: string;
  safety_level: string;
  enabled_by_default: boolean;
  enabled: boolean;
  mcp_exposed: boolean;
  provider_native_compatible: boolean;
  management_origin: string;
  delegate_tool_id: string;
}

const PROVIDER_CLASS_OPTIONS = [
  "free_cloud",
  "cheap_cloud",
  "local",
  "cli",
  "premium",
] as const;

function emptyProviderDraftState(): ProviderDraftState {
  return {
    provider_id: "",
    display_name: "",
    base_url: "",
    api_key_env: "",
    model_ids_text: "",
    class_name: "free_cloud",
    supports_tools: true,
  };
}

function emptyDynamicToolDraftState(): DynamicToolDraftState {
  return {
    tool_id: "",
    display_name: "",
    description: "",
    category: "custom_readonly",
    delegate_tool_id: "",
    enabled_by_default: true,
  };
}

function normalizeProviderCard(provider: ProviderCard): ProviderUiRecord {
  return {
    provider_id: provider.provider_id,
    display_name: provider.display_name,
    kind: provider.kind,
    class_name: provider.class ?? "free_cloud",
    base_url: provider.base_url ?? "",
    management_origin: provider.management_origin ?? "builtin",
    enabled: provider.enabled ?? true,
    model_count: provider.model_count,
    api_key_env: provider.api_key_env ?? "",
    api_key_present: provider.api_key_present,
    api_key_source: provider.api_key_source ?? (provider.api_key_present ? "configured" : "missing"),
  };
}

function normalizeDynamicToolInfo(tool: DynamicToolInfo): DynamicToolUiRecord {
  return {
    tool_id: tool.tool_id,
    display_name: tool.display_name,
    description: tool.description ?? "Dynamic tool",
    category: tool.category ?? "readonly",
    safety_level: tool.safety_level,
    enabled_by_default: tool.enabled_by_default ?? tool.enabled,
    enabled: tool.enabled,
    mcp_exposed: tool.mcp_exposed,
    provider_native_compatible: tool.provider_native_compatible,
    management_origin: tool.management_origin ?? "builtin",
    delegate_tool_id: tool.delegate_tool_id ?? tool.tool_id,
  };
}

interface DashboardSharedSettingsSnapshot {
  providers: Awaited<ReturnType<DashboardApi["getProviders"]>>;
  providerModels: Awaited<ReturnType<DashboardApi["getModels"]>>;
  dynamicTools: Awaited<ReturnType<DashboardApi["getDynamicTools"]>>;
  setupProviders: Awaited<ReturnType<DashboardApi["getSetupProviders"]>>;
}

type DashboardSharedSettingsKey = keyof DashboardSharedSettingsSnapshot;
type DashboardSharedSettingsListener = () => void;

interface DashboardSharedSettingsStore {
  snapshot: DashboardSharedSettingsSnapshot;
  patch: (next: Partial<DashboardSharedSettingsSnapshot>) => DashboardSharedSettingsSnapshot;
  subscribe: (
    keys: DashboardSharedSettingsKey | DashboardSharedSettingsKey[],
    listener: DashboardSharedSettingsListener,
  ) => () => void;
  clearListeners: () => void;
}

function emptyDashboardSharedSettingsSnapshot(): DashboardSharedSettingsSnapshot {
  return {
    providers: { ok: true, status: "ok", providers: [] },
    providerModels: { ok: true, providers: [] },
    dynamicTools: { ok: true, tools: [] },
    setupProviders: {
      ok: true,
      status: "ok",
      providers: [],
      summary: { providers_ready: 0, providers_missing: 0, actions_required: 0 },
    },
  };
}

function createDashboardSharedSettingsStore(
  initial: DashboardSharedSettingsSnapshot,
): DashboardSharedSettingsStore {
  const snapshot: DashboardSharedSettingsSnapshot = { ...initial };
  const listeners: Record<DashboardSharedSettingsKey, Set<DashboardSharedSettingsListener>> = {
    providers: new Set(),
    providerModels: new Set(),
    dynamicTools: new Set(),
    setupProviders: new Set(),
  };

  const notify = (keys: DashboardSharedSettingsKey[]): void => {
    const pending = new Set<DashboardSharedSettingsListener>();
    for (const key of keys) {
      for (const listener of listeners[key]) {
        pending.add(listener);
      }
    }
    for (const listener of pending) {
      listener();
    }
  };

  return {
    snapshot,
    patch(next) {
      const changedKeys = Object.keys(next) as DashboardSharedSettingsKey[];
      Object.assign(snapshot, next);
      if (changedKeys.length > 0) {
        notify(changedKeys);
      }
      return snapshot;
    },
    subscribe(keys, listener) {
      const list = Array.isArray(keys) ? keys : [keys];
      for (const key of list) {
        listeners[key].add(listener);
      }
      listener();
      return () => {
        for (const key of list) {
          listeners[key].delete(listener);
        }
      };
    },
    clearListeners() {
      for (const set of Object.values(listeners)) {
        set.clear();
      }
    },
  };
}

async function refreshSharedProviderSettingsData(
  store: DashboardSharedSettingsStore,
  api: DashboardApi,
): Promise<void> {
  const [providers, providerModels, setupProviders] = await Promise.all([
    api.getProviders(),
    api.getModels(),
    api.getSetupProviders(),
  ]);
  store.patch({ providers, providerModels, setupProviders });
}

async function refreshSharedProviderModelData(
  store: DashboardSharedSettingsStore,
  api: DashboardApi,
): Promise<void> {
  const providerModels = await api.getModels();
  store.patch({ providerModels });
}

async function refreshSharedDynamicToolData(
  store: DashboardSharedSettingsStore,
  api: DashboardApi,
): Promise<void> {
  const dynamicTools = await api.getDynamicTools();
  store.patch({ dynamicTools });
}

function parseModelIds(text: string): string[] {
  return Array.from(
    new Set(
      text
        .split(/\r?\n|,/)
        .map((value) => value.trim())
        .filter((value) => value.length > 0),
    ),
  );
}

function providerDraftInput(draft: ProviderDraftState): ProviderDefinitionInput {
  return {
    provider_id: draft.provider_id.trim(),
    display_name: draft.display_name.trim(),
    base_url: draft.base_url.trim(),
    api_key_env: draft.api_key_env.trim(),
    model_ids: parseModelIds(draft.model_ids_text),
    class: draft.class_name.trim(),
    supports_tools: draft.supports_tools,
  };
}

function dynamicToolDraftInput(draft: DynamicToolDraftState): DynamicToolDefinitionInput {
  return {
    tool_id: draft.tool_id.trim(),
    display_name: draft.display_name.trim(),
    description: draft.description.trim(),
    category: draft.category.trim(),
    delegate_tool_id: draft.delegate_tool_id.trim(),
    enabled_by_default: draft.enabled_by_default,
  };
}

function parityIssueBadges(entry: ParityEntry): Array<{ label: string; tone: UiTone }> {
  const badges: Array<{ label: string; tone: UiTone }> = [];
  switch ((entry.quality ?? "").toLowerCase()) {
    case "deprecated":
      badges.push({ label: "deprecated", tone: "warning" });
      break;
    case "unsupported_tools":
      badges.push({ label: "unsupported tools", tone: "warning" });
      break;
    case "empty_output":
      badges.push({ label: "empty output", tone: "danger" });
      break;
    case "pending":
      badges.push({ label: "pending", tone: "warning" });
      break;
    default:
      break;
  }
  if (entry.schema_export === false) {
    badges.push({ label: "schema pending", tone: "warning" });
  }
  if ((entry.live_loop ?? "pending") !== "implemented") {
    badges.push({ label: "loop pending", tone: "warning" });
  }
  return badges;
}

function pickPrimaryScenario(report: TokenReportData | undefined): TokenScenario | undefined {
  const scenarios = report?.scenarios ?? [];
  return scenarios
    .slice()
    .sort((left, right) => (right.total_reduction_percent ?? 0) - (left.total_reduction_percent ?? 0))[0];
}

function tokenConfidenceLabel(scenario: TokenScenario): string {
  if (scenario.target_met) {
    return "release target met";
  }
  if (scenario.success === false) {
    return "needs rerun";
  }
  return "measured below target";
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
  const metrics = document.createElement("div");
  metrics.className = "metric-grid";
  metrics.appendChild(createMetricCard("Dashboard mode", "mock_only", "No real provider execution", "accent"));
  metrics.appendChild(createMetricCard("Alpha status", alphaStatus.status, "Review surface is local-first", toneFromQuality(alphaStatus.status)));
  metrics.appendChild(createMetricCard("API uptime", `${status.uptime_seconds}s`, `Version ${status.version}`, "success"));
  metrics.appendChild(createMetricCard("Local data", status.db_path ? "SQLite ready" : "SQLite local", "Keys remain in env only", "neutral"));

  const readiness = document.createElement("div");
  readiness.className = "review-grid";
  readiness.appendChild(
    renderCard(
      "Providers",
      [
        createText("p", "Provider cards show key presence, selected model, recommendation, and quality flags without exposing secrets."),
        createChipRow([
          { label: "key presence visible", tone: "success" },
          { label: "clear selected", tone: "neutral" },
        ]),
      ],
      "item-card review-card",
    ),
  );
  readiness.appendChild(
    renderCard(
      "Dynamic Tools",
      [
        createText("p", "Read-only tools stay toggleable from the browser while locked tools remain visibly disabled."),
        createChipRow([
          { label: "read-only toggles", tone: "success" },
          { label: "locked mutating tools", tone: "warning" },
        ]),
      ],
      "item-card review-card",
    ),
  );
  readiness.appendChild(
    renderCard(
      "Partner Routing",
      [
        createText("p", "Auto and hybrid plans remain reviewable with provider, model, tools, and rationale in a single glance."),
        createChipRow([
          { label: "auto / hybrid", tone: "accent" },
          { label: "reason visible", tone: "neutral" },
        ]),
      ],
      "item-card review-card",
    ),
  );
  readiness.appendChild(
    renderCard(
      "Local Data",
      [
        createText("p", "SQLite path, browser-local progress, and demo-data actions stay explicit and local-only."),
        createChipRow([
          { label: "local SQLite", tone: "success" },
          { label: "CLI-only real execution", tone: "warning" },
        ]),
      ],
      "item-card review-card",
    ),
  );

  clearAndAppend(
    target,
    createSectionHeader("Home", "Local-first review surface for routing, proof, and SQLite-backed state."),
    createBadgeRow([
      { label: "mock-only dashboard", tone: "accent" },
      { label: "mixed-safety dynamic tools", tone: "success" },
      { label: "CLI-only real execution", tone: "warning" },
      { label: "local SQLite data", tone: "neutral" },
    ]),
    createText(
      "p",
      "This alpha is intentionally narrow: a safe browser surface for model selection, tool review, routing proof, and local data inspection.",
      "panel-note",
    ),
    metrics,
    createText("h3", "Release Review Readiness", "section-label"),
    readiness,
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
  const cards = document.createElement("div");
  cards.className = "metric-grid";
  cards.appendChild(createMetricCard("Setup", formatStatus(progress.setupViewed), "Provider and CLI checks", toneFromBoolean(progress.setupViewed)));
  cards.appendChild(createMetricCard("Benchmark", formatStatus(progress.benchmarkViewed), "Partner benchmark review", toneFromBoolean(progress.benchmarkViewed)));
  cards.appendChild(createMetricCard("Preview", formatStatus(progress.previewGenerated), "Matchmaker dry run", toneFromBoolean(progress.previewGenerated)));
  cards.appendChild(createMetricCard("Plan", formatStatus(progress.planCreated), "Persisted local plan", toneFromBoolean(progress.planCreated)));
  cards.appendChild(createMetricCard("Mock Run", formatStatus(progress.mockExecuted), "Mock-only execution", toneFromBoolean(progress.mockExecuted)));
  cards.appendChild(createMetricCard("Report", formatStatus(progress.reportExported), "Manual review artifact", toneFromBoolean(progress.reportExported)));

  clearAndAppend(
    target,
    createSectionHeader("Readiness", "Browser-local checklist for demo and release review. Stored only in localStorage."),
    cards,
  );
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
  api: DashboardApi,
): void {
  const metrics = document.createElement("div");
  metrics.className = "metric-grid";
  metrics.appendChild(createMetricCard("Storage", "SQLite", status.db_path ?? "Local database path available", "success"));
  metrics.appendChild(createMetricCard("Secrets", "env only", "No API key values stored in the UI", "success"));
  metrics.appendChild(createMetricCard("Browser state", "localStorage", "Resettable without touching SQLite", "neutral"));
  metrics.appendChild(createMetricCard("Network", "localhost", "No cloud upload in this alpha", "accent"));

  const statusLine = createStatusLine();
  const actions = document.createElement("div");
  actions.setAttribute("data-testid", "local-data-actions");
  actions.className = "button-row";

  const clearBtn = document.createElement("button");
  clearBtn.type = "button";
  clearBtn.textContent = "Clear Demo Data";
  clearBtn.setAttribute("data-testid", "clear-demo-btn");
  clearBtn.className = "button-secondary";
  clearBtn.addEventListener("click", async () => {
    clearBtn.disabled = true;
    setStatusLine(statusLine, "Clearing seeded demo data...", "neutral");
    try {
      const result = await api.postAlphaClearDemoData();
      resetLocalProgressAndTimeline();
      setStatusLine(statusLine, `Cleared ${result.cleared} row(s). Reloading local dashboard...`, "success");
      window.setTimeout(() => window.location.reload(), 500);
    } catch {
      setStatusLine(statusLine, "Clear demo data failed.", "danger");
    } finally {
      clearBtn.disabled = false;
    }
  });
  actions.appendChild(clearBtn);

  const resetBtn = document.createElement("button");
  resetBtn.type = "button";
  resetBtn.textContent = "Reset Local Progress";
  resetBtn.setAttribute("data-testid", "local-data-reset-btn");
  resetBtn.className = "button-secondary";
  resetBtn.addEventListener("click", () => {
    resetLocalProgressAndTimeline();
    setStatusLine(statusLine, "Local browser progress reset. Reloading...", "success");
    window.setTimeout(() => window.location.reload(), 300);
  });
  actions.appendChild(resetBtn);

  const details = document.createElement("div");
  details.className = "local-data-grid";
  details.appendChild(createInfoPair("Database", status.db_path || "local SQLite"));
  details.appendChild(createInfoPair("Backup / export", "manual in this phase"));
  details.appendChild(createInfoPair("Demo state", "synthetic + local only"));
  details.appendChild(createInfoPair("Real execution", "CLI-only"));

  clearAndAppend(
    target,
    createSectionHeader("Local Data", "Compact local-state controls for demo data, browser progress, and SQLite visibility."),
    metrics,
    statusLine,
    actions,
    details,
    createText("p", "Backup/export stays manual in this alpha, and browser actions never expose API keys or enable real execution.", "panel-note"),
  );
}

function renderProviderModels(
  target: HTMLElement,
  store: DashboardSharedSettingsStore,
  api: DashboardApi,
): void {
  const controls = document.createElement("div");
  controls.className = "button-row";

  const refreshBtn = document.createElement("button");
  refreshBtn.type = "button";
  refreshBtn.textContent = "Refresh Models";
  refreshBtn.setAttribute("data-testid", "refresh-models-btn");
  controls.appendChild(refreshBtn);

  let statusMessage = "Provider model state loaded. Changes remain local to this browser.";
  let statusTone: UiTone = "success";

  const status = createStatusLine(statusMessage);
  const grid = document.createElement("div");
  grid.className = "review-grid";
  grid.setAttribute("data-testid", "provider-models-info");

  clearAndAppend(
    target,
    createSectionHeader("Provider Models", "Select a review model per provider, keep auto mode where useful, and surface recommendation state clearly."),
    controls,
    status,
    grid,
  );

  const paint = () => {
    const responseProviders = store.snapshot.providerModels.providers ?? [];
    const providers = responseProviders.map((provider) => ({
      ...provider,
      models: [...provider.models],
    }));
    grid.replaceChildren();
    const modelOverrides = loadProviderModelOverrides();

    let effectiveStatusMessage = statusMessage;
    let effectiveStatusTone = statusTone;
    if (providers.length === 0) {
      effectiveStatusMessage = "No provider models available.";
      effectiveStatusTone = "warning";
      setStatusLine(status, effectiveStatusMessage, effectiveStatusTone);
      return;
    }

    setStatusLine(status, effectiveStatusMessage, effectiveStatusTone);

    for (const provider of providers) {
      const override = modelOverrides[provider.provider_id];
      if (override) {
        if (override.selected_model === null || typeof override.selected_model === "string") {
          provider.selected_model = override.selected_model ?? undefined;
        }
        if (typeof override.auto_model_enabled === "boolean") {
          provider.auto_model_enabled = override.auto_model_enabled;
        }
      }

      const card = document.createElement("article");
      card.className = "model-card";
      card.setAttribute("data-testid", `model-card-${provider.provider_id}`);

      const header = document.createElement("div");
      header.className = "card-header";
      header.appendChild(createText("h3", provider.display_name));
      const badgeRow = document.createElement("div");
      badgeRow.className = "badge-row";
      badgeRow.appendChild(createBadge(`key ${yesNo(provider.key_present)}`, toneFromBoolean(provider.key_present)));
      const autoBadge = createBadge(
        provider.auto_model_enabled ? "auto on" : "manual",
        provider.auto_model_enabled ? "accent" : "neutral",
      );
      badgeRow.appendChild(autoBadge);
      for (const badge of modelQualityBadges(provider.models)) {
        badgeRow.appendChild(createBadge(badge.label, badge.tone));
      }
      header.appendChild(badgeRow);
      card.appendChild(header);

      const infoGrid = document.createElement("div");
      infoGrid.className = "info-grid";
      const selectedModelPair = createInfoPair("Selected model", provider.selected_model || "none");
      const selectedModelValue = selectedModelPair.querySelector(".info-value") as HTMLElement | null;
      infoGrid.appendChild(selectedModelPair);
      infoGrid.appendChild(createInfoPair("Recommended", provider.recommended_model || "none"));
      infoGrid.appendChild(createInfoPair("Available models", String(provider.models.length)));
      const modePair = createInfoPair(
        "Mode",
        provider.auto_model_enabled ? "auto recommendation" : "manual override",
      );
      const modeValue = modePair.querySelector(".info-value") as HTMLElement | null;
      infoGrid.appendChild(modePair);
      card.appendChild(infoGrid);

      const formRow = document.createElement("div");
      formRow.className = "form-row";

      const selectWrap = document.createElement("label");
      selectWrap.className = "control-field";
      selectWrap.appendChild(createText("span", "Selected model", "info-label"));

      const sel = document.createElement("select");
      sel.setAttribute("data-testid", `model-select-${provider.provider_id}`);
      const opt0 = document.createElement("option");
      opt0.textContent = "Auto / none";
      opt0.value = "";
      sel.appendChild(opt0);
      for (const model of provider.models) {
        const badge = model.quality === "deprecated"
          ? " [deprecated]"
          : model.quality === "unsupported_tools"
            ? " [no tools]"
            : model.quality === "empty_output"
              ? " [unstable]"
              : "";
        const opt = document.createElement("option");
        opt.textContent = `${model.model} (${model.quality})${badge}`;
        opt.value = model.model;
        if (model.model === provider.selected_model) {
          opt.selected = true;
        }
        sel.appendChild(opt);
      }
      const syncProviderModelUi = () => {
        provider.selected_model = sel.value || undefined;
        provider.auto_model_enabled = autoCb.checked;
        modelOverrides[provider.provider_id] = {
          selected_model: provider.selected_model ?? null,
          auto_model_enabled: provider.auto_model_enabled,
        };
        saveProviderModelOverrides(modelOverrides);
        if (selectedModelValue) {
          selectedModelValue.textContent = provider.selected_model || "none";
        }
        if (modeValue) {
          modeValue.textContent = provider.auto_model_enabled ? "auto recommendation" : "manual override";
        }
        autoBadge.textContent = provider.auto_model_enabled ? "auto on" : "manual";
        autoBadge.className = `badge badge-${provider.auto_model_enabled ? "accent" : "neutral"}`;
      };
      sel.addEventListener("change", async () => {
        const previousSelected = provider.selected_model ?? "";
        const nextSelected = sel.value;
        syncProviderModelUi();
        statusMessage = nextSelected ? `Updating selected model to ${nextSelected}...` : "Clearing selected model...";
        statusTone = "neutral";
        paint();
        try {
          if (nextSelected) {
            await api.postProviderSelectedModel(provider.provider_id, nextSelected);
            statusMessage = `Selected model updated to ${nextSelected}.`;
          } else {
            await api.deleteProviderSelectedModel(provider.provider_id);
            statusMessage = "Selected model cleared.";
          }
          statusTone = "success";
          await refreshSharedProviderModelData(store, api);
        } catch {
          sel.value = previousSelected;
          syncProviderModelUi();
          statusMessage = nextSelected ? "Selection failed." : "Selection clear failed.";
          statusTone = "danger";
          paint();
        }
      });
      selectWrap.appendChild(sel);
      formRow.appendChild(selectWrap);

      const clearBtn = document.createElement("button");
      clearBtn.type = "button";
      clearBtn.textContent = "Clear Selected";
      clearBtn.className = "button-secondary";
      clearBtn.addEventListener("click", async () => {
        const previousSelected = provider.selected_model ?? "";
        sel.value = "";
        syncProviderModelUi();
        statusMessage = "Clearing selected model...";
        statusTone = "neutral";
        paint();
        try {
          await api.deleteProviderSelectedModel(provider.provider_id);
          statusMessage = "Selected model cleared.";
          statusTone = "success";
          await refreshSharedProviderModelData(store, api);
        } catch {
          sel.value = previousSelected;
          syncProviderModelUi();
          statusMessage = "Selection clear failed.";
          statusTone = "danger";
          paint();
        }
      });
      formRow.appendChild(clearBtn);

      const autoLbl = document.createElement("label");
      autoLbl.className = "toggle-row";
      const autoCb = document.createElement("input");
      autoCb.type = "checkbox";
      autoCb.checked = provider.auto_model_enabled === true;
      autoCb.setAttribute("data-testid", `auto-toggle-${provider.provider_id}`);
      autoCb.addEventListener("change", async () => {
        const previousChecked = !autoCb.checked;
        try {
          syncProviderModelUi();
          statusMessage = `Updating auto recommendation for ${provider.display_name}...`;
          statusTone = "neutral";
          paint();
          await api.postProviderAutoModel(provider.provider_id, autoCb.checked);
          statusMessage = `Auto recommendation ${autoCb.checked ? "enabled" : "disabled"}.`;
          statusTone = "success";
          await refreshSharedProviderModelData(store, api);
        } catch {
          autoCb.checked = previousChecked;
          syncProviderModelUi();
          statusMessage = "Auto toggle failed.";
          statusTone = "danger";
          paint();
        }
      });
      autoLbl.appendChild(autoCb);
      autoLbl.appendChild(createText("span", "Auto select recommended model"));
      formRow.appendChild(autoLbl);
      card.appendChild(formRow);

      if (provider.recommended_model && provider.recommendation_reason) {
        card.appendChild(createText("p", provider.recommendation_reason, "panel-note"));
      }

      const modelList = document.createElement("div");
      modelList.className = "chip-row";
      for (const model of provider.models) {
        modelList.appendChild(createBadge(`${model.model} · ${model.quality}`, toneFromQuality(model.quality), true));
      }
      card.appendChild(modelList);
      grid.appendChild(card);
    }
  };

  refreshBtn.addEventListener("click", () => {
    refreshBtn.disabled = true;
    statusMessage = "Refreshing provider models...";
    statusTone = "neutral";
    paint();
    void refreshSharedProviderModelData(store, api)
      .then(() => {
        statusMessage = store.snapshot.providerModels.providers?.length
          ? "Provider model state loaded. Changes remain local to this browser."
          : "No provider models available.";
        statusTone = store.snapshot.providerModels.providers?.length ? "success" : "warning";
        paint();
      })
      .catch(() => {
        statusMessage = "Provider models unavailable. Check server.";
        statusTone = "danger";
        paint();
      })
      .finally(() => {
        refreshBtn.disabled = false;
      });
  });

  store.subscribe("providerModels", paint);
}

function renderDynamicToolsPanel(
  target: HTMLElement,
  store: DashboardSharedSettingsStore,
  api: DashboardApi,
): void {
  let toolRecords: DynamicToolUiRecord[] = [];
  let draft = emptyDynamicToolDraftState();
  let statusMessage = "Dynamic tool management ready.";
  let statusTone: UiTone = "success";

  const beginEdit = (tool: DynamicToolUiRecord) => {
    draft = {
      tool_id: tool.tool_id,
      display_name: tool.display_name,
      description: tool.description,
      category: tool.category,
      delegate_tool_id: tool.delegate_tool_id,
      enabled_by_default: tool.enabled_by_default,
    };
    statusMessage = `Editing custom tool ${tool.tool_id}.`;
    statusTone = "neutral";
    paint();
  };

  const paint = () => {
    toolRecords = (store.snapshot.dynamicTools.tools ?? []).map(normalizeDynamicToolInfo);
    if (!draft.delegate_tool_id) {
      draft.delegate_tool_id = toolRecords.find((tool) => tool.management_origin === "builtin")?.tool_id ?? "";
    }

    const status = createStatusLine(statusMessage);
    const effectiveStatusMessage = toolRecords.length === 0 && statusTone !== "danger"
      ? "No dynamic tools returned."
      : statusMessage;
    const effectiveStatusTone = toolRecords.length === 0 && statusTone !== "danger"
      ? "warning"
      : statusTone;
    setStatusLine(status, effectiveStatusMessage, effectiveStatusTone);

    const builtinTools = toolRecords.filter((tool) => tool.management_origin === "builtin");
    const summaryBadges = createBadgeRow([
      { label: `${toolRecords.length} tools`, tone: "accent" },
      { label: `${toolRecords.filter((tool) => tool.enabled).length} enabled`, tone: "success" },
      { label: `${toolRecords.filter((tool) => tool.management_origin === "custom_db").length} custom aliases`, tone: "neutral" },
      { label: toolRecords.some((tool) => tool.safety_level !== "readonly") ? "locked write-adjacent tools present" : "readonly catalog only", tone: toolRecords.some((tool) => tool.safety_level !== "readonly") ? "warning" : "success" },
    ]);

    const shell = document.createElement("div");
    shell.className = "management-shell";

    const formCard = document.createElement("article");
    formCard.className = "item-card management-card";
    formCard.appendChild(createText("h3", draft.tool_id ? `Edit ${draft.tool_id}` : "Add custom dynamic tool"));
    formCard.appendChild(
      createText(
        "p",
        "Custom dynamic tools are safe aliases backed by built-in handlers, so the browser can manage add/edit/delete without unlocking arbitrary execution.",
        "muted",
      ),
    );

    const toolIdInput = document.createElement("input");
    toolIdInput.type = "text";
    toolIdInput.value = draft.tool_id;
    toolIdInput.placeholder = "custom.read.alias";
    toolIdInput.setAttribute("data-testid", "web-tool-id-input");

    const displayNameInput = document.createElement("input");
    displayNameInput.type = "text";
    displayNameInput.value = draft.display_name;
    displayNameInput.placeholder = "Custom Read Alias";
    displayNameInput.setAttribute("data-testid", "web-tool-display-name-input");

    const categoryInput = document.createElement("input");
    categoryInput.type = "text";
    categoryInput.value = draft.category;
    categoryInput.placeholder = "custom_readonly";
    categoryInput.setAttribute("data-testid", "web-tool-category-input");

    const delegateSelect = document.createElement("select");
    for (const builtinTool of builtinTools) {
      const option = document.createElement("option");
      option.value = builtinTool.tool_id;
      safeSetText(option, `${builtinTool.display_name} (${builtinTool.tool_id})`);
      if (builtinTool.tool_id === draft.delegate_tool_id) {
        option.selected = true;
      }
      delegateSelect.appendChild(option);
    }

    const enabledByDefault = document.createElement("input");
    enabledByDefault.type = "checkbox";
    enabledByDefault.checked = draft.enabled_by_default;
    enabledByDefault.setAttribute("data-testid", "web-tool-enabled-default-input");

    const descriptionInput = document.createElement("textarea");
    descriptionInput.value = draft.description;
    descriptionInput.placeholder = "Alias around a built-in readonly tool";
    descriptionInput.setAttribute("data-testid", "web-tool-description-input");

    const formGrid = document.createElement("div");
    formGrid.className = "grid two-col";
    formGrid.appendChild(createControlField("Tool ID", toolIdInput));
    formGrid.appendChild(createControlField("Display name", displayNameInput));
    formGrid.appendChild(createControlField("Category", categoryInput));
    formGrid.appendChild(createControlField("Delegate handler", delegateSelect));

    const enabledLabel = document.createElement("label");
    enabledLabel.className = "toggle-row";
    enabledLabel.appendChild(enabledByDefault);
    enabledLabel.appendChild(createText("span", "Enabled by default"));
    formGrid.appendChild(createControlField("Default state", enabledLabel));

    formCard.appendChild(formGrid);
    formCard.appendChild(createControlField("Description", descriptionInput));

    const formActions = document.createElement("div");
    formActions.className = "button-row";

    const saveButton = document.createElement("button");
    saveButton.type = "button";
    saveButton.textContent = "Save tool";
    saveButton.setAttribute("data-testid", "web-tool-save");
    saveButton.addEventListener("click", () => {
      const nextDraft: DynamicToolDraftState = {
        tool_id: toolIdInput.value,
        display_name: displayNameInput.value,
        description: descriptionInput.value,
        category: categoryInput.value,
        delegate_tool_id: delegateSelect.value,
        enabled_by_default: enabledByDefault.checked,
      };
      const payload = dynamicToolDraftInput(nextDraft);
      if (!payload.tool_id || !payload.display_name || !payload.description || !payload.category || !payload.delegate_tool_id) {
        draft = nextDraft;
        statusMessage = "Tool ID, display name, description, category, and delegate handler are required.";
        statusTone = "warning";
        paint();
        return;
      }
      void api.postDynamicToolDefinition(payload)
        .then(async () => {
          draft = emptyDynamicToolDraftState();
          statusMessage = `Saved dynamic tool definition for ${payload.tool_id}.`;
          statusTone = "success";
          await refreshSharedDynamicToolData(store, api);
        })
        .catch((error) => {
          draft = nextDraft;
          statusMessage = error instanceof Error ? error.message : "Dynamic tool save failed.";
          statusTone = "danger";
          paint();
        });
    });

    const resetButton = document.createElement("button");
    resetButton.type = "button";
    resetButton.textContent = "Reset";
    resetButton.addEventListener("click", () => {
      draft = emptyDynamicToolDraftState();
      draft.delegate_tool_id = builtinTools[0]?.tool_id ?? "";
      statusMessage = "Dynamic tool form reset.";
      statusTone = "neutral";
      paint();
    });

    const deleteButton = document.createElement("button");
    deleteButton.type = "button";
    deleteButton.textContent = "Delete custom tool";
    deleteButton.disabled = draft.tool_id.trim().length === 0;
    deleteButton.addEventListener("click", () => {
      const toolId = toolIdInput.value.trim();
      if (!toolId) {
        return;
      }
      void api.deleteDynamicToolDefinition(toolId)
        .then(async () => {
          draft = emptyDynamicToolDraftState();
          draft.delegate_tool_id = builtinTools[0]?.tool_id ?? "";
          statusMessage = `Deleted dynamic tool ${toolId}.`;
          statusTone = "warning";
          await refreshSharedDynamicToolData(store, api);
        })
        .catch((error) => {
          statusMessage = error instanceof Error ? error.message : "Dynamic tool delete failed.";
          statusTone = "danger";
          paint();
        });
    });

    formActions.appendChild(saveButton);
    formActions.appendChild(resetButton);
    formActions.appendChild(deleteButton);
    formCard.appendChild(formActions);

    const listCard = document.createElement("article");
    listCard.className = "item-card management-card";
    listCard.appendChild(createText("h3", "Dynamic tool catalog"));
    listCard.appendChild(createText("p", "Toggle readonly tool exposure here and use Edit/Delete on custom aliases to keep the browser UI as the control plane.", "muted"));

    const listGrid = document.createElement("div");
    listGrid.className = "grid two-col management-list";
    if (toolRecords.length === 0) {
      listGrid.appendChild(createText("p", "No dynamic tools returned by the backend."));
    }

    for (const tool of toolRecords) {
      const card = document.createElement("article");
      card.className = "item-card management-entity-card";

      const header = document.createElement("div");
      header.className = "card-header";
      const titleWrap = document.createElement("div");
      titleWrap.appendChild(createText("h3", tool.display_name));
      titleWrap.appendChild(createText("p", tool.tool_id, "muted"));
      header.appendChild(titleWrap);
      header.appendChild(createBadge(tool.enabled ? "enabled" : "disabled", tool.enabled ? "success" : "warning"));
      card.appendChild(header);
      card.appendChild(
        createChipRow([
          { label: tool.management_origin === "custom_db" ? "custom alias" : "built-in", tone: tool.management_origin === "custom_db" ? "accent" : "neutral" },
          { label: tool.safety_level.replace(/_/g, " "), tone: toneFromQuality(tool.safety_level) },
          { label: tool.mcp_exposed ? "mcp exposed" : "local only", tone: tool.mcp_exposed ? "success" : "neutral" },
          { label: tool.delegate_tool_id, tone: "neutral" },
        ]),
      );
      card.appendChild(
        createInfoGrid([
          ["Category", tool.category],
          ["Enabled by default", yesNo(tool.enabled_by_default)],
          ["Native schema", yesNo(tool.provider_native_compatible)],
          ["Source", toolSourceSummary(tool)],
        ]),
      );
      card.appendChild(createText("p", tool.description, "muted"));

      const actions = document.createElement("div");
      actions.className = "button-row";

      const toggleWrap = document.createElement("label");
      toggleWrap.className = "toggle-row";
      const enabledToggle = document.createElement("input");
      enabledToggle.type = "checkbox";
      enabledToggle.checked = tool.enabled;
      enabledToggle.disabled = tool.safety_level !== "readonly";
      enabledToggle.setAttribute("data-testid", `tool-toggle-${tool.tool_id.replace(/\./g, "-")}`);
      enabledToggle.addEventListener("change", () => {
        void api.postDynamicToolEnabled(tool.tool_id, enabledToggle.checked)
          .then(async () => {
            statusMessage = `${tool.tool_id}: ${enabledToggle.checked ? "enabled" : "disabled"}.`;
            statusTone = "success";
            await refreshSharedDynamicToolData(store, api);
          })
          .catch((error) => {
            statusMessage = error instanceof Error ? error.message : "Dynamic tool toggle failed.";
            statusTone = "danger";
            paint();
          });
      });
      toggleWrap.appendChild(enabledToggle);
      toggleWrap.appendChild(createText("span", tool.safety_level === "readonly" ? "Enabled" : "Locked"));
      actions.appendChild(toggleWrap);

      if (tool.management_origin === "custom_db") {
        const editButton = document.createElement("button");
        editButton.type = "button";
        editButton.textContent = "Edit";
        editButton.addEventListener("click", () => {
          beginEdit(tool);
        });
        actions.appendChild(editButton);

        const deleteCustom = document.createElement("button");
        deleteCustom.type = "button";
        deleteCustom.textContent = "Delete";
        deleteCustom.addEventListener("click", () => {
          void api.deleteDynamicToolDefinition(tool.tool_id)
            .then(async () => {
              if (draft.tool_id === tool.tool_id) {
                draft = emptyDynamicToolDraftState();
                draft.delegate_tool_id = builtinTools[0]?.tool_id ?? "";
              }
              statusMessage = `Deleted dynamic tool ${tool.tool_id}.`;
              statusTone = "warning";
              await refreshSharedDynamicToolData(store, api);
            })
            .catch((error) => {
              statusMessage = error instanceof Error ? error.message : "Dynamic tool delete failed.";
              statusTone = "danger";
              paint();
            });
        });
        actions.appendChild(deleteCustom);
      }

      card.appendChild(actions);
      listGrid.appendChild(card);
    }

    listCard.appendChild(listGrid);
    shell.appendChild(formCard);
    shell.appendChild(listCard);

    clearAndAppend(
      target,
      createSectionHeader("Dynamic Tools", "Manage live readonly tool exposure and CRUD custom safe aliases from the browser instead of treating this page as a static catalog."),
      summaryBadges,
      status,
      shell,
    );
  };

  store.subscribe("dynamicTools", paint);
}

function renderPartnerPlannerReadiness(target: HTMLElement, api: DashboardApi): void {
  type PartnerPlannerSections = {
    plan: PartnerPlannerSectionState<PartnerPlan>;
    budget: PartnerPlannerSectionState<PartnerBudget>;
    route: PartnerPlannerSectionState<PartnerRoute>;
  };

  const controls = document.createElement("div");
  controls.className = "routing-controls";
  controls.setAttribute("data-testid", "partner-planner-controls");

  const workflowLabel = document.createElement("label");
  workflowLabel.className = "control-field";
  workflowLabel.appendChild(createText("span", "Workflow", "info-label"));

  const workflow = document.createElement("select");
  workflow.setAttribute("data-testid", "partner-planner-workflow");
  for (const value of WORKFLOW_IDS) {
    const option = document.createElement("option");
    option.value = value;
    option.textContent = humanizeWorkflowId(value);
    workflow.appendChild(option);
  }
  workflowLabel.appendChild(workflow);
  controls.appendChild(workflowLabel);

  const workflowDescription = createText("p", describePartnerWorkflow(WORKFLOW_IDS[0]), "panel-note");
  workflowDescription.setAttribute("data-testid", "partner-planner-workflow-description");

  const refreshButton = document.createElement("button");
  refreshButton.type = "button";
  refreshButton.textContent = "Refresh Readiness";
  refreshButton.setAttribute("data-testid", "partner-planner-refresh");
  controls.appendChild(refreshButton);

  let guardrailConfig = loadPartnerPlannerGuardrailConfig();
  let activeGuardrails = guardrailConfig.guardrails;

  const guardrailHint = createText(
    "p",
    "Optional token guardrails stay local to this browser. Use them to cap model input, reserve output headroom, and shrink tool context before large results reach downstream agents.",
    "panel-note",
  );
  guardrailHint.setAttribute("data-testid", "partner-planner-guardrail-hint");

  const guardrailControls = document.createElement("div");
  guardrailControls.className = "routing-controls";
  guardrailControls.setAttribute("data-testid", "partner-planner-guardrail-controls");

  const guardrailModeLabel = document.createElement("label");
  guardrailModeLabel.className = "control-field";
  guardrailModeLabel.appendChild(createText("span", "Config mode", "info-label"));
  const guardrailMode = document.createElement("select");
  guardrailMode.setAttribute("data-testid", "partner-planner-guardrail-mode");
  for (const [value, label] of [["common", "Common presets"], ["advanced", "Advanced tuning"]]) {
    const option = document.createElement("option");
    option.value = value;
    option.textContent = label;
    guardrailMode.appendChild(option);
  }
  guardrailModeLabel.appendChild(guardrailMode);
  guardrailControls.appendChild(guardrailModeLabel);

  const guardrailPresetLabel = document.createElement("label");
  guardrailPresetLabel.className = "control-field";
  guardrailPresetLabel.appendChild(createText("span", "Preset", "info-label"));
  const guardrailPreset = document.createElement("select");
  guardrailPreset.setAttribute("data-testid", "partner-planner-guardrail-preset");
  for (const preset of PARTNER_GUARDRAIL_PRESETS) {
    const option = document.createElement("option");
    option.value = preset.id;
    option.textContent = preset.label;
    guardrailPreset.appendChild(option);
  }
  guardrailPresetLabel.appendChild(guardrailPreset);
  guardrailControls.appendChild(guardrailPresetLabel);

  const advancedGuardrailControls = document.createElement("div");
  advancedGuardrailControls.className = "routing-controls";
  advancedGuardrailControls.setAttribute("data-testid", "partner-planner-advanced-guardrails");

  const createGuardrailField = (
    labelText: string,
    testId: string,
    placeholder: string,
  ): HTMLInputElement => {
    const field = document.createElement("label");
    field.className = "control-field";
    field.appendChild(createText("span", labelText, "info-label"));
    const input = document.createElement("input");
    input.type = "number";
    input.min = "0";
    input.step = "1";
    input.placeholder = placeholder;
    input.setAttribute("data-testid", testId);
    field.appendChild(input);
    advancedGuardrailControls.appendChild(field);
    return input;
  };

  const maxInputTokensInput = createGuardrailField("Max input tokens", "partner-planner-max-input-tokens", "workflow default");
  const reservedOutputTokensInput = createGuardrailField("Reserved output", "partner-planner-reserved-output-tokens", "workflow default");
  const toolContextBudgetInput = createGuardrailField("Tool context budget", "partner-planner-tool-context-budget", "workflow default");
  const maxContextItemsInput = createGuardrailField("Max context items", "partner-planner-max-context-items", "all compact items");
  const maxPreviewLinesInput = createGuardrailField("Max preview lines/item", "partner-planner-max-preview-lines", "default 3");
  guardrailControls.appendChild(advancedGuardrailControls);

  const guardrailActions = document.createElement("div");
  guardrailActions.className = "button-row";

  const applyGuardrailsButton = document.createElement("button");
  applyGuardrailsButton.type = "button";
  applyGuardrailsButton.textContent = "Apply Guardrails";
  applyGuardrailsButton.setAttribute("data-testid", "partner-planner-guardrails-apply");

  const resetGuardrailsButton = document.createElement("button");
  resetGuardrailsButton.type = "button";
  resetGuardrailsButton.textContent = "Reset Guardrails";
  resetGuardrailsButton.setAttribute("data-testid", "partner-planner-guardrails-reset");

  guardrailActions.appendChild(applyGuardrailsButton);
  guardrailActions.appendChild(resetGuardrailsButton);
  guardrailControls.appendChild(guardrailActions);

  const guardrailStatus = createStatusLine();
  guardrailStatus.setAttribute("data-testid", "partner-planner-guardrail-status");

  const syncGuardrailInputs = (guardrails: PartnerPlannerGuardrails): void => {
    maxInputTokensInput.value = guardrails.max_input_tokens !== undefined ? String(guardrails.max_input_tokens) : "";
    reservedOutputTokensInput.value = guardrails.reserved_output_tokens !== undefined ? String(guardrails.reserved_output_tokens) : "";
    toolContextBudgetInput.value = guardrails.tool_context_budget !== undefined ? String(guardrails.tool_context_budget) : "";
    maxContextItemsInput.value = guardrails.max_context_items !== undefined ? String(guardrails.max_context_items) : "";
    maxPreviewLinesInput.value = guardrails.max_preview_lines !== undefined ? String(guardrails.max_preview_lines) : "";
  };

  const readGuardrailsFromInputs = (): PartnerPlannerGuardrails => {
    const parseField = (input: HTMLInputElement): number | undefined => {
      const raw = input.value.trim();
      if (!raw) return undefined;
      const parsed = Number.parseInt(raw, 10);
      if (!Number.isFinite(parsed) || parsed < 0) return undefined;
      return parsed;
    };

    return normalizePartnerPlannerGuardrails({
      max_input_tokens: parseField(maxInputTokensInput),
      reserved_output_tokens: parseField(reservedOutputTokensInput),
      tool_context_budget: parseField(toolContextBudgetInput),
      max_context_items: parseField(maxContextItemsInput),
      max_preview_lines: parseField(maxPreviewLinesInput),
    });
  };

  const currentGuardrails = (): PartnerPlannerGuardrails | undefined => {
    return hasPartnerPlannerGuardrails(activeGuardrails) ? activeGuardrails : undefined;
  };

  const renderGuardrailStatus = (): void => {
    const prefix = guardrailConfig.mode === "advanced"
      ? "Advanced tuning"
      : partnerGuardrailPresetLabel(guardrailConfig.preset);
    if (hasPartnerPlannerGuardrails(activeGuardrails)) {
      setStatusLine(
        guardrailStatus,
        `Browser-local guardrails active (${prefix}): ${partnerPlannerGuardrailSummary(activeGuardrails)}.`,
        "success",
      );
      return;
    }
    setStatusLine(guardrailStatus, "Using workflow defaults for token budgeting and compact previews.", "neutral");
  };

  const syncGuardrailControls = (): void => {
    guardrailMode.value = guardrailConfig.mode;
    guardrailPreset.value = guardrailConfig.preset;
    advancedGuardrailControls.hidden = guardrailConfig.mode !== "advanced";
    syncGuardrailInputs(guardrailConfig.mode === "common" ? partnerGuardrailsForPreset(guardrailConfig.preset) : activeGuardrails);
  };

  const readGuardrailConfigFromControls = (): PartnerPlannerGuardrailConfig => {
    const mode: PartnerPlannerGuardrailMode = guardrailMode.value === "advanced" ? "advanced" : "common";
    const preset = partnerGuardrailPresetById(guardrailPreset.value);
    const guardrails = mode === "common" ? partnerGuardrailsForPreset(preset) : readGuardrailsFromInputs();
    return { mode, preset, guardrails };
  };

  syncGuardrailControls();
  renderGuardrailStatus();

  const status = createStatusLine("Choose a workflow to inspect the read-only plan, context budget, and provider route.");
  status.setAttribute("data-testid", "partner-planner-status");

  const result = document.createElement("div");
  result.className = "routing-shell";
  result.setAttribute("data-testid", "partner-planner-content");

  let contextMemoryState: PartnerContextMemoryState = {
    projectId: "default",
    queryText: "project",
    limit: 5,
    ingestStatus: "idle",
    queryStatus: "idle",
  };

  const createListSection = (title: string, items: string[], emptyText: string): HTMLElement => {
    const block = document.createElement("div");
    block.appendChild(createText("h4", `${title} (${items.length})`, "section-label"));
    block.appendChild(renderList(items, { emptyText }));
    return block;
  };

  const createChipSection = (title: string, items: string[], emptyText: string): HTMLElement => {
    const block = document.createElement("div");
    block.appendChild(createText("h4", `${title} (${items.length})`, "section-label"));
    block.appendChild(
      items.length > 0
        ? createChipRow(items.map((item) => ({ label: item, tone: "neutral" })))
        : createText("p", emptyText, "panel-note"),
    );
    return block;
  };

  const createReasonCallout = (title: string, value: string): HTMLElement => {
    const callout = document.createElement("div");
    callout.className = "callout";
    callout.appendChild(createText("strong", title));
    callout.appendChild(createText("p", value));
    return callout;
  };

  const createCandidateSection = (
    title: string,
    candidates: Array<{ provider: string; model: string; quality?: string; reason?: string }>,
    emptyText: string,
  ): HTMLElement => {
    const block = document.createElement("div");
    block.appendChild(createText("h4", `${title} (${candidates.length})`, "section-label"));
    block.appendChild(
      renderList(candidates, {
        emptyText,
        mapItem: (item) => {
          const candidate = item as { provider: string; model: string; quality?: string; reason?: string };
          const quality = candidate.quality ? ` · ${candidate.quality}` : "";
          const reason = candidate.reason ? ` · ${candidate.reason}` : "";
          return `${candidate.provider} / ${candidate.model}${quality}${reason}`;
        },
      }),
    );
    return block;
  };

  const createLoadingSection = <T,>(): PartnerPlannerSectionState<T> => ({ status: "loading" });

  const createLoadingSections = (): PartnerPlannerSections => ({
    plan: createLoadingSection<PartnerPlan>(),
    budget: createLoadingSection<PartnerBudget>(),
    route: createLoadingSection<PartnerRoute>(),
  });

  const formatPlannerError = (error: unknown): string => {
    const message = typeof error === "string"
      ? error
      : error instanceof Error
        ? error.message
        : "request failed";
    const trimmed = String(message).trim() || "request failed";
    return capText(redactSecretLikeText(trimmed), 220);
  };

  const resolveSection = <TResponse, TData>(
    title: string,
    response: TResponse,
    pickData: (response: TResponse) => TData | undefined,
  ): PartnerPlannerSectionState<TData> => {
    const data = pickData(response);
    if (data == null) {
      return { status: "error", error: `${title} endpoint returned no data.` };
    }

    return { status: "success", data };
  };

  const errorPlaceholder = (state: PartnerPlannerSectionState<unknown>): string => {
    return state.status === "error" ? "error" : "loading";
  };

  const summaryValue = (value: string): string => capText(redactSecretLikeText(value), 120);

  const buildCompactSummary = (
    selectedWorkflow: string,
    sections: PartnerPlannerSections,
  ): Array<[string, string]> => {
    const plan = sections.plan.data;
    const budget = sections.budget.data;
    const route = sections.route.data;
    const budgetUsed = budget?.budget_decision.used_tokens ?? route?.budget_decision.used_tokens;
    const budgetCap = budget?.context_budget.tool_context_budget ?? route?.budget_decision.tool_context_budget;

    return [
      ["workflow", summaryValue(humanizeWorkflowId(selectedWorkflow))],
      ["mode", summaryValue(plan?.mode ?? route?.selected_mode ?? errorPlaceholder(sections.plan))],
      [
        "selected provider / model",
        summaryValue(route ? `${route.selected_provider} / ${route.selected_model}` : errorPlaceholder(sections.route)),
      ],
      ["selected tools count", summaryValue(plan ? String(plan.selected_tools.length) : errorPlaceholder(sections.plan))],
      [
        "budget used / cap",
        summaryValue(
          budgetUsed !== undefined && budgetCap !== undefined
            ? `${budgetUsed} / ${budgetCap}`
            : errorPlaceholder(sections.budget),
        ),
      ],
      ["guardrails", summaryValue(partnerPlannerGuardrailSummary(activeGuardrails))],
      ["omitted items count", summaryValue(budget ? String(budget.budget_decision.omitted_items.length) : errorPlaceholder(sections.budget))],
      ["fallback count", summaryValue(route ? String(route.fallback_chain.length) : errorPlaceholder(sections.route))],
    ];
  };

  const buildCompactSummaryText = (
    selectedWorkflow: string,
    sections: PartnerPlannerSections,
  ): string => {
    const lines = [
      "Partner Planner Compact Summary",
      `workflow description: ${summaryValue(describePartnerWorkflow(selectedWorkflow))}`,
      ...buildCompactSummary(selectedWorkflow, sections).map(
        ([label, value]) => `${label.replace(/_/g, " ")}: ${value}`,
      ),
    ];
    return lines.join("\n");
  };

  const renderPlanCard = (state: PartnerPlannerSectionState<PartnerPlan>): HTMLElement => {
    return renderPartnerPlannerPlanCard(state, {
      renderCard,
      createText,
      createBadgeRow,
      createInfoGrid,
      createMetricCard,
      createChipSection,
      createListSection,
      createReasonCallout,
      createCandidateSection,
      humanizeWorkflowId,
      yesNo,
      formatRatio,
      formatPercent,
    });
  };

  const renderBudgetCard = (state: PartnerPlannerSectionState<PartnerBudget>): HTMLElement => {
    return renderPartnerPlannerBudgetCard(state, {
      renderCard,
      createText,
      createBadgeRow,
      createInfoGrid,
      createMetricCard,
      createChipSection,
      createListSection,
      createReasonCallout,
      createCandidateSection,
      humanizeWorkflowId,
      yesNo,
      formatRatio,
      formatPercent,
    });
  };

  const renderRouteCard = (state: PartnerPlannerSectionState<PartnerRoute>): HTMLElement => {
    return renderPartnerPlannerRouteCard(state, {
      renderCard,
      createText,
      createBadgeRow,
      createInfoGrid,
      createMetricCard,
      createChipSection,
      createListSection,
      createReasonCallout,
      createCandidateSection,
      humanizeWorkflowId,
      yesNo,
      formatRatio,
      formatPercent,
    });
  };

  const renderSnapshotStoreCard = (): HTMLElement => {
    const card = renderCard("Compact Snapshot Store", [
      createText(
        "p",
        "Read-only compact snapshot store (read_mode=snapshot). Persisted to local SQLite. snapshot-read serves bounded envelopes with explicit retention and confirmation. MCP template discovery uses resources/templates/list. Cannot be weakened.",
        "panel-note",
      ),
      createChipRow([
        { label: "local SQLite", tone: "success" },
        { label: "compact envelopes only", tone: "success" },
        { label: "retention-limited", tone: "success" },
        { label: "explicit prune confirmation", tone: "success" },
        { label: "no raw full outputs", tone: "success" },
        { label: "no live providers", tone: "success" },
      ]),
    ]);
    card.setAttribute("data-testid", "compact-snapshot-store-card");

    // Independent status container
    const statusContainer = document.createElement("div");
    statusContainer.setAttribute("data-testid", "snapshot-status-state");
    statusContainer.appendChild(createText("p", "Loading snapshot status...", "panel-note"));
    card.appendChild(statusContainer);

    // Independent recent container
    const recentContainer = document.createElement("div");
    recentContainer.setAttribute("data-testid", "snapshot-recent-state");
    recentContainer.appendChild(createText("p", "Loading recent snapshots...", "panel-note"));
    card.appendChild(recentContainer);

    // Always add command grid
    card.appendChild(
      createInfoGrid([
        ["Status", "cortex tools snapshot-status --json"],
        ["List", "cortex tools snapshot-list --json"],
        ["Read", "cortex tools snapshot-read --id <snapshot-id> --json"],
        ["Prune", "cortex tools snapshot-prune --confirm prune-compact-snapshots"],
      ]),
    );

    const formatSnapshotError = (error: unknown): string => {
      const message = error instanceof Error ? error.message : String(error);
      return capText(redactSecretLikeText(message.trim() || "request failed"), 200);
    };

    // Status: independent fetch
    api.getSnapshotStatus()
      .then((status) => {
        statusContainer.replaceChildren();
        statusContainer.appendChild(
          createInfoGrid([
            ["Total snapshots", String(status.total_snapshots)],
            ["Retention limit", String(status.retained_limit)],
            ["Total source bytes", String(status.total_source_bytes)],
            ["Total response bytes", String(status.total_response_bytes)],
            ["Total compact JSON bytes", String(status.total_compact_json_bytes)],
            ["Oldest", status.oldest_created_at || "N/A"],
            ["Newest", status.newest_created_at || "N/A"],
          ]),
        );
      })
      .catch((error) => {
        statusContainer.replaceChildren();
        statusContainer.appendChild(
          createText("p", `Snapshot status unavailable: ${formatSnapshotError(error)}`, "panel-note"),
        );
      });

    // Recent: independent fetch
    api.getSnapshotRecent(5)
      .then((recent) => {
        recentContainer.replaceChildren();
        if (recent.snapshots && recent.snapshots.length > 0) {
          recentContainer.appendChild(createText("h4", "Recent Snapshots (last 5)"));
          const recentList = document.createElement("ul");
          recentList.className = "snapshot-list";
          for (const snap of recent.snapshots) {
            const item = document.createElement("li");
            item.className = "snapshot-item";
            const timestamp = new Date(snap.created_at).toLocaleString();
            const size = snap.compact_json_bytes ? `${snap.compact_json_bytes} bytes` : "0 bytes";
            safeSetText(item, `${snap.tool_id} (${timestamp}) - ${size}`);
            item.setAttribute("data-testid", "snapshot-item");
            recentList.appendChild(item);
          }
          recentContainer.appendChild(recentList);
        } else {
          recentContainer.appendChild(
            createText("p", "No recent compact snapshots.", "panel-note"),
          );
        }
      })
      .catch((error) => {
        recentContainer.replaceChildren();
        recentContainer.appendChild(
          createText("p", `Recent snapshots unavailable: ${formatSnapshotError(error)}`, "panel-note"),
        );
      });

    return card;
  };

  const renderProofStatusCard = (): HTMLElement => {
    return renderPartnerPlannerProofStatusCard({
      renderCard,
      createText,
      createChipRow,
      createInfoGrid,
      renderList,
    });
  };

  let summaryCopyFeedback = "";

  const renderContextMemoryCard = (selectedWorkflow: string): HTMLElement => {
    return renderPartnerContextMemoryCard({
      selectedWorkflow,
      getState: () => contextMemoryState,
      setState: (state) => {
        contextMemoryState = state;
      },
      getLoadVersion: () => loadVersion,
      api,
      getGuardrails: currentGuardrails,
      helpers: {
        renderCard,
        createText,
        createChipRow,
        createStatusLine,
        setStatusLine,
        createMetricCard,
        createInfoGrid,
        createListSection,
        humanizeWorkflowId,
        summaryValue,
        formatPlannerError,
      },
    });
  };

  const renderReadiness = (
    selectedWorkflow: string,
    sections: PartnerPlannerSections,
  ): void => {
    const plan = sections.plan.data;
    const budget = sections.budget.data;
    const route = sections.route.data;
    const summaryPairs = buildCompactSummary(selectedWorkflow, sections);

    const compactSummaryCard = renderCard("Compact Summary", [
      createText("p", "Short local summary for review. Copy stays read-only and never triggers provider execution.", "panel-note"),
      createInfoGrid(summaryPairs),
    ]);
    compactSummaryCard.setAttribute("data-testid", "partner-planner-summary-card");

    const summaryActions = document.createElement("div");
    summaryActions.className = "button-row";

    const copySummaryButton = document.createElement("button");
    copySummaryButton.type = "button";
    copySummaryButton.textContent = "Copy Compact Summary";
    copySummaryButton.setAttribute("data-testid", "partner-planner-copy-summary");

    const copySummaryStatus = createStatusLine();
    copySummaryStatus.setAttribute("data-testid", "partner-planner-copy-feedback");
    if (summaryCopyFeedback) {
      setStatusLine(
        copySummaryStatus,
        summaryCopyFeedback,
        summaryCopyFeedback.startsWith("Copied") ? "success" : "warning",
      );
    }

    copySummaryButton.addEventListener("click", () => {
      const clipboard = navigator.clipboard;
      if (!clipboard?.writeText) {
        summaryCopyFeedback = "Clipboard not available — use visible summary instead.";
        setStatusLine(copySummaryStatus, summaryCopyFeedback, "warning");
        return;
      }

      void clipboard.writeText(buildCompactSummaryText(selectedWorkflow, sections))
        .then(() => {
          summaryCopyFeedback = "Copied compact summary.";
          setStatusLine(copySummaryStatus, summaryCopyFeedback, "success");
        })
        .catch(() => {
          summaryCopyFeedback = "Unable to copy compact summary.";
          setStatusLine(copySummaryStatus, summaryCopyFeedback, "warning");
        });
    });

    summaryActions.appendChild(copySummaryButton);
    summaryActions.appendChild(copySummaryStatus);
    compactSummaryCard.appendChild(summaryActions);

    const overview = document.createElement("div");
    overview.className = "metric-grid";
    overview.appendChild(createMetricCard("Workflow", humanizeWorkflowId(selectedWorkflow), "Requested partner workflow", "accent"));
    overview.appendChild(
      createMetricCard(
        "Guardrails",
        hasPartnerPlannerGuardrails(activeGuardrails) ? "custom" : "defaults",
        partnerPlannerGuardrailSummary(activeGuardrails),
        hasPartnerPlannerGuardrails(activeGuardrails) ? "success" : "neutral",
      ),
    );
    overview.appendChild(
      createMetricCard(
        "Plan",
        sections.plan.status,
        plan
          ? (plan.provider_recommendation ?? "No provider recommendation")
          : (sections.plan.status === "loading" ? "Plan loading..." : (sections.plan.error ?? "Plan response missing")),
        sections.plan.status === "success" ? "success" : (sections.plan.status === "error" ? "danger" : "neutral"),
      ),
    );
    overview.appendChild(
      createMetricCard(
        "Budget",
        sections.budget.status,
        budget
          ? `${budget.budget_decision.omitted_items.length} omitted item(s)`
          : (sections.budget.status === "loading" ? "Budget loading..." : (sections.budget.error ?? "Budget response missing")),
        sections.budget.status === "success" ? "success" : (sections.budget.status === "error" ? "danger" : "neutral"),
      ),
    );
    overview.appendChild(
      createMetricCard(
        "Route",
        sections.route.status,
        route
          ? `${route.selected_provider} / ${route.selected_model}`
          : (sections.route.status === "loading" ? "Route loading..." : (sections.route.error ?? "Route response missing")),
        sections.route.status === "success" ? "success" : (sections.route.status === "error" ? "danger" : "neutral"),
      ),
    );

    const cards = document.createElement("div");
    cards.className = "review-grid";
    cards.appendChild(renderContextMemoryCard(selectedWorkflow));
    cards.appendChild(renderSnapshotStoreCard());
    cards.appendChild(renderProofStatusCard());
    cards.appendChild(compactSummaryCard);
    cards.appendChild(renderPlanCard(sections.plan));
    cards.appendChild(renderBudgetCard(sections.budget));
    cards.appendChild(renderRouteCard(sections.route));

    clearAndAppend(result, overview, cards);
  };

  const updatePlannerStatus = (selectedWorkflow: string, sections: PartnerPlannerSections): void => {
    const sectionStates = [sections.plan, sections.budget, sections.route];
    const readyCount = sectionStates.filter((section) => section.status === "success").length;
    const errorCount = sectionStates.filter((section) => section.status === "error").length;
    const loadingCount = sectionStates.filter((section) => section.status === "loading").length;

    if (loadingCount > 0) {
      setStatusLine(
        status,
        `Loading planner readiness for ${humanizeWorkflowId(selectedWorkflow)}...`,
        errorCount > 0 ? "warning" : "neutral",
      );
      return;
    }

    if (readyCount === 3) {
      setStatusLine(status, `Planner readiness loaded for ${humanizeWorkflowId(selectedWorkflow)}.`, "success");
      return;
    }

    if (readyCount > 0) {
      setStatusLine(
        status,
        `Planner readiness partially loaded for ${humanizeWorkflowId(selectedWorkflow)}; review failed cards.`,
        "warning",
      );
      return;
    }

    setStatusLine(
      status,
      `Planner readiness unavailable for ${humanizeWorkflowId(selectedWorkflow)}.`,
      "danger",
    );
  };

  clearAndAppend(
    target,
    createSectionHeader("Partner Planner Readiness", "Review planner, context budget, and route decisions for supported workflows without running live providers or execution flows."),
    createChipRow([
      { label: "read-only", tone: "success" },
      { label: "no live provider calls", tone: "success" },
      { label: "dashboard real execution disabled", tone: "warning" },
    ]),
    controls,
    guardrailHint,
    guardrailControls,
    guardrailStatus,
    workflowDescription,
    status,
    result,
  );

  let loadVersion = 0;

  const load = () => {
    const selectedWorkflow = workflow.value;
    const currentLoad = ++loadVersion;
    const sections = createLoadingSections();
    const requestGuardrails = currentGuardrails();
    summaryCopyFeedback = "";
    contextMemoryState = {
      ...contextMemoryState,
      ingestStatus: "idle",
      queryStatus: "idle",
      ingest: undefined,
      query: undefined,
      ingestError: undefined,
      queryError: undefined,
    };
    safeSetText(workflowDescription, describePartnerWorkflow(selectedWorkflow), 220);

    const renderCurrentState = () => {
      if (currentLoad !== loadVersion) {
        return;
      }
      updatePlannerStatus(selectedWorkflow, sections);
      renderReadiness(selectedWorkflow, sections);
    };

    const handleSectionSuccess = <TResponse, TData>(
      title: string,
      update: (state: PartnerPlannerSectionState<TData>) => void,
      response: TResponse,
      pickData: (value: TResponse) => TData | undefined,
    ) => {
      if (currentLoad !== loadVersion) {
        return;
      }
      update(resolveSection(title, response, pickData));
      renderCurrentState();
    };

    const handleSectionError = <TData,>(
      update: (state: PartnerPlannerSectionState<TData>) => void,
      error: unknown,
    ) => {
      if (currentLoad !== loadVersion) {
        return;
      }
      update({ status: "error", error: formatPlannerError(error) });
      renderCurrentState();
    };

    renderCurrentState();

    api.getPartnerPlan(selectedWorkflow, requestGuardrails)
      .then((response) => {
        handleSectionSuccess("Plan", (state: PartnerPlannerSectionState<PartnerPlan>) => {
          sections.plan = state;
        }, response, (value) => value.plan);
      })
      .catch((error) => {
        handleSectionError((state: PartnerPlannerSectionState<PartnerPlan>) => {
          sections.plan = state;
        }, error);
      });

    api.getPartnerBudget(selectedWorkflow, requestGuardrails)
      .then((response) => {
        handleSectionSuccess("Budget", (state: PartnerPlannerSectionState<PartnerBudget>) => {
          sections.budget = state;
        }, response, (value) => value.budget);
      })
      .catch((error) => {
        handleSectionError((state: PartnerPlannerSectionState<PartnerBudget>) => {
          sections.budget = state;
        }, error);
      });

    api.getPartnerRoute(selectedWorkflow, requestGuardrails)
      .then((response) => {
        handleSectionSuccess("Route", (state: PartnerPlannerSectionState<PartnerRoute>) => {
          sections.route = state;
        }, response, (value) => value.route);
      })
      .catch((error) => {
        handleSectionError((state: PartnerPlannerSectionState<PartnerRoute>) => {
          sections.route = state;
        }, error);
      });
  };

  applyGuardrailsButton.addEventListener("click", () => {
    guardrailConfig = readGuardrailConfigFromControls();
    activeGuardrails = guardrailConfig.guardrails;
    savePartnerPlannerGuardrailConfig(guardrailConfig);
    syncGuardrailControls();
    renderGuardrailStatus();
    load();
  });

  resetGuardrailsButton.addEventListener("click", () => {
    guardrailConfig = { mode: "common", preset: "workflow_defaults", guardrails: {} };
    activeGuardrails = {};
    savePartnerPlannerGuardrailConfig(guardrailConfig);
    syncGuardrailControls();
    renderGuardrailStatus();
    load();
  });

  guardrailMode.addEventListener("change", () => {
    guardrailConfig = {
      ...guardrailConfig,
      mode: guardrailMode.value === "advanced" ? "advanced" : "common",
      preset: partnerGuardrailPresetById(guardrailPreset.value),
    };
    syncGuardrailControls();
  });

  guardrailPreset.addEventListener("change", () => {
    guardrailConfig = {
      ...guardrailConfig,
      preset: partnerGuardrailPresetById(guardrailPreset.value),
    };
    syncGuardrailControls();
  });

  workflow.addEventListener("change", load);
  refreshButton.addEventListener("click", load);
  load();
}

function renderPartnerRouting(target: HTMLElement, api: DashboardApi): void {
  const controls = document.createElement("div");
  controls.className = "routing-controls";
  controls.setAttribute("data-testid", "partner-routing-info");

  const useCaseLabel = document.createElement("label");
  useCaseLabel.className = "control-field";
  useCaseLabel.appendChild(createText("span", "Use case", "info-label"));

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
    option.textContent = value.replace(/_/g, " ");
    useCase.appendChild(option);
  }
  useCaseLabel.appendChild(useCase);
  controls.appendChild(useCaseLabel);

  const modeLabel = document.createElement("label");
  modeLabel.className = "control-field";
  modeLabel.appendChild(createText("span", "Mode", "info-label"));

  const mode = document.createElement("select");
  mode.setAttribute("data-testid", "routing-mode");
  for (const value of ["auto", "hybrid"]) {
    const option = document.createElement("option");
    option.value = value;
    option.textContent = value;
    mode.appendChild(option);
  }
  modeLabel.appendChild(mode);
  controls.appendChild(modeLabel);

  const btn = document.createElement("button");
  btn.type = "button";
  btn.textContent = "Get Plan";
  btn.setAttribute("data-testid", "routing-refresh");
  controls.appendChild(btn);

  const status = createStatusLine();
  const result = document.createElement("div");
  result.className = "routing-shell";

  clearAndAppend(
    target,
    createSectionHeader("Partner Routing", "Review the selected provider, model, tool set, and rationale for each use case without executing jobs."),
    controls,
    status,
    result,
  );

  const renderPlan = (plan?: RoutingPlan): void => {
    if (!plan) {
      clearAndAppend(
        result,
        createText("p", "No plan available yet. Use the selector row to request an auto or hybrid routing plan.", "callout"),
      );
      return;
    }

    const metrics = document.createElement("div");
    metrics.className = "metric-grid";
    metrics.appendChild(createMetricCard("Selected provider", plan.selected_provider || "auto", plan.reason || "System-selected provider", "accent"));
    metrics.appendChild(createMetricCard("Selected model", plan.selected_model || "auto", plan.strategy || "No explicit strategy", "success"));
    metrics.appendChild(createMetricCard("Mode", plan.mode, plan.use_case.replace(/_/g, " "), plan.mode === "hybrid" ? "accent" : "neutral"));
    metrics.appendChild(createMetricCard("Use case", plan.use_case.replace(/_/g, " "), plan.reduction || "No reduction hint", "neutral"));

    const badges = createBadgeRow([
      { label: `${plan.mode} mode`, tone: plan.mode === "hybrid" ? "accent" : "neutral" },
      { label: plan.strategy || "strategy pending", tone: plan.strategy ? "success" : "warning" },
      { label: plan.reduction || "reduction n/a", tone: plan.reduction ? "success" : "neutral" },
    ]);

    const toolsHeading = createText("h3", "Selected tools", "section-label");
    const tools = (plan.selected_tools ?? []).length > 0
      ? createChipRow((plan.selected_tools ?? []).map((tool) => ({ label: tool, tone: "neutral" })))
      : createText("p", "No tools selected for this plan.", "panel-note");

    const reason = document.createElement("div");
    reason.className = "callout";
    reason.appendChild(createText("strong", "Reason"));
    reason.appendChild(createText("p", plan.reason || "No routing reason recorded."));

    clearAndAppend(result, badges, metrics, toolsHeading, tools, reason);
  };

  const fetchPlan = () => {
    setStatusLine(status, "Loading routing plan...", "neutral");
    const endpoint = mode.value === "hybrid"
      ? `hybrid-plan?use_case=${useCase.value}`
      : `auto-select?use_case=${useCase.value}`;
    api.getRoutingPlan(endpoint)
      .then((resp) => {
        if (resp.plan) {
          setStatusLine(status, `Plan ready for ${resp.plan.use_case.replace(/_/g, " ")}.`, "success");
          renderPlan(resp.plan);
          return;
        }
        setStatusLine(status, "No plan available.", "warning");
        renderPlan(undefined);
      })
      .catch(() => {
        setStatusLine(status, "Routing plan unavailable.", "danger");
        renderPlan(undefined);
      });
  };

  btn.addEventListener("click", fetchPlan);
  fetchPlan();
}

function renderTokenReduction(target: HTMLElement, api: DashboardApi): void {
  const controls = document.createElement("div");
  controls.className = "button-row";
  controls.setAttribute("data-testid", "token-reduction-info");

  const btn = document.createElement("button");
  btn.type = "button";
  btn.textContent = "Refresh Report";
  btn.setAttribute("data-testid", "token-refresh");
  controls.appendChild(btn);

  const status = createStatusLine();
  const result = document.createElement("div");
  result.className = "routing-shell";

  clearAndAppend(
    target,
    createSectionHeader("Token Reduction", "Display estimate-based token savings from the current benchmark report without implying billing-exact usage."),
    controls,
    status,
    result,
  );

  const renderReport = (report?: TokenReportData): void => {
    const scenario = pickPrimaryScenario(report);
    if (!scenario) {
      clearAndAppend(
        result,
        createText("p", "No benchmarks yet. Run: cortex partner benchmark-tokens --use-tools --large", "callout"),
      );
      return;
    }

    const metrics = document.createElement("div");
    metrics.className = "metric-grid";
    metrics.appendChild(createMetricCard("Baseline total estimate", String(scenario.baseline_total_tokens), "Estimated before tool reduction", "neutral"));
    metrics.appendChild(createMetricCard("Optimized total estimate", String(scenario.optimized_total_tokens), "Estimated after tool reduction", "success"));
    metrics.appendChild(createMetricCard("Input reduction estimate", formatPercent(scenario.input_reduction_percent), `${scenario.baseline_input_tokens ?? "n/a"} -> ${scenario.optimized_input_tokens ?? "n/a"}`, scenario.input_reduction_percent && scenario.input_reduction_percent >= 25 ? "success" : "warning"));
    metrics.appendChild(createMetricCard("Total reduction estimate", formatPercent(scenario.total_reduction_percent), `${scenario.baseline_total_tokens} -> ${scenario.optimized_total_tokens}`, scenario.total_reduction_percent >= 10 ? "success" : "warning"));
    metrics.appendChild(createMetricCard("Target met", scenario.target_met ? "yes" : "no", scenario.target_met ? "Release threshold hit" : "Needs more reduction", scenario.target_met ? "success" : "warning"));

    const details = document.createElement("div");
    details.className = "info-grid";
    details.appendChild(createInfoPair("Scenario", scenario.scenario.replace(/_/g, " ")));
    details.appendChild(createInfoPair("Source", scenario.benchmark_id ? "estimate-based benchmark" : "token report cache"));
    details.appendChild(createInfoPair("Confidence", tokenConfidenceLabel(scenario)));
    details.appendChild(createInfoPair("Provider / model", `${scenario.provider_id ?? "unknown"} / ${scenario.model_id ?? "unknown"}`));
    details.appendChild(createInfoPair("Tools used", String(scenario.tool_count)));
    details.appendChild(createInfoPair("Estimated saved tokens", String(report?.estimated_tokens_saved ?? Math.max(scenario.baseline_total_tokens - scenario.optimized_total_tokens, 0))));
    details.appendChild(createInfoPair("Token count mode", "estimate-based; not billing exact"));

    const badges = createBadgeRow([
      { label: report?.best_scenario ? `best ${report.best_scenario.replace(/_/g, " ")}` : `scenario ${scenario.scenario.replace(/_/g, " ")}`, tone: "accent" },
      { label: `avg total ${formatPercent(report?.avg_total_reduction)}`, tone: "neutral" },
      { label: `avg input ${formatPercent(report?.avg_input_reduction)}`, tone: "neutral" },
    ]);

    const recommendation = document.createElement("div");
    recommendation.className = "callout";
    recommendation.appendChild(createText("strong", "Recommendation"));
    recommendation.appendChild(createText("p", report?.recommendation || "No recommendation recorded."));
    recommendation.appendChild(createText("p", "Token counts are local estimates unless provider-reported usage is explicitly available.", "panel-note"));
    recommendation.appendChild(createText("p", "Use Partner Planner Guardrails to cap max input tokens, reserve output headroom, reduce compact context items, and shrink preview lines before large tool results are forwarded to downstream agents.", "panel-note"));

    clearAndAppend(result, badges, metrics, details, recommendation);
  };

  const load = () => {
    setStatusLine(status, "Loading token report...", "neutral");
    api.getTokenReport()
      .then((resp) => {
        if (resp.report?.scenarios && resp.report.scenarios.length > 0) {
          setStatusLine(status, "Estimate-based token report loaded.", "success");
        } else {
          setStatusLine(status, "No token report found yet.", "warning");
        }
        renderReport(resp.report);
      })
      .catch(() => {
        setStatusLine(status, "Token report unavailable.", "danger");
        renderReport(undefined);
      });
  };

  btn.addEventListener("click", load);
  load();
}

function renderProviderParity(target: HTMLElement, api: DashboardApi): void {
  const controls = document.createElement("div");
  controls.className = "button-row";
  controls.setAttribute("data-testid", "provider-parity-info");

  const btn = document.createElement("button");
  btn.type = "button";
  btn.textContent = "Refresh Parity";
  btn.setAttribute("data-testid", "parity-refresh");
  controls.appendChild(btn);

  const status = createStatusLine();
  const grid = document.createElement("div");
  grid.className = "review-grid";

  clearAndAppend(
    target,
    createSectionHeader("Provider Tool Parity", "Compare provider quality, schema export, loop support, and recommendation state in one review surface."),
    controls,
    status,
    grid,
  );

  const load = () => {
    setStatusLine(status, "Loading provider parity...", "neutral");
    api.getProviderParity()
      .then((resp) => {
        grid.replaceChildren();
        const entries = resp.entries || [];
        if (entries.length === 0) {
          setStatusLine(status, "No parity data.", "warning");
          return;
        }

        setStatusLine(status, "Provider parity matrix loaded.", "success");
        for (const entry of entries) {
          const card = document.createElement("article");
          card.className = "parity-card";

          const header = document.createElement("div");
          header.className = "card-header";
          header.appendChild(createText("h3", entry.provider));
          header.appendChild(
            createBadgeRow([
              { label: entry.quality || "unknown", tone: toneFromQuality(entry.quality) },
              { label: entry.key_present ? "key present" : "key missing", tone: toneFromBoolean(entry.key_present) },
            ]),
          );
          card.appendChild(header);

          const infoGrid = document.createElement("div");
          infoGrid.className = "info-grid";
          infoGrid.appendChild(createInfoPair("Model", entry.model));
          infoGrid.appendChild(createInfoPair("Quality", entry.quality || "unknown"));
          infoGrid.appendChild(createInfoPair("Schema", entry.schema_export === undefined ? "unknown" : yesNo(entry.schema_export)));
          infoGrid.appendChild(createInfoPair("Loop", formatLoopStatus(entry.live_loop)));
          infoGrid.appendChild(createInfoPair("Recommendation", entry.recommendation || "none"));
          card.appendChild(infoGrid);

          const issues = parityIssueBadges(entry);
          card.appendChild(
            issues.length > 0
              ? createChipRow(issues)
              : createChipRow([{ label: "no blocking issues", tone: "success" }]),
          );

          grid.appendChild(card);
        }
      })
      .catch(() => {
        setStatusLine(status, "Provider parity unavailable.", "danger");
      });
  };

  btn.addEventListener("click", load);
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
  const statusCards = document.createElement("div");
  statusCards.className = "metric-grid";
  statusCards.appendChild(
    createMetricCard(
      "Provider config",
      formatStatus(config.provider_config.loaded),
      `${config.provider_config.provider_count} configured providers`,
      toneFromBoolean(config.provider_config.loaded),
    ),
  );
  statusCards.appendChild(
    createMetricCard(
      "CLI engines",
      formatStatus(config.cli_engine_config.loaded),
      `${config.cli_engine_config.engine_count} configured engines`,
      toneFromBoolean(config.cli_engine_config.loaded),
    ),
  );
  statusCards.appendChild(
    createMetricCard(
      "Warnings",
      String(config.warnings.length),
      config.warnings.length > 0 ? "review before real provider work" : "clean browser-visible config state",
      config.warnings.length > 0 ? "warning" : "success",
    ),
  );
  statusCards.appendChild(createMetricCard("UI mode", "web settings", "this page is the browser config workspace", "accent"));

  const details = document.createElement("div");
  details.className = "info-grid";
  details.appendChild(createInfoPair("Provider config loaded", formatStatus(config.provider_config.loaded)));
  details.appendChild(createInfoPair("CLI config loaded", formatStatus(config.cli_engine_config.loaded)));
  details.appendChild(createInfoPair("Provider count", String(config.provider_config.provider_count)));
  details.appendChild(createInfoPair("CLI engine count", String(config.cli_engine_config.engine_count)));

  const workspaceMap = renderCard(
    "Settings Workspace",
    [
      createText("p", "Use this web UI to validate config health, inspect providers and CLI engines, select models, review dynamic tools, refresh cache, and manage local browser-safe state."),
      renderList([
        "Provider config and warnings",
        "CLI engine readiness",
        "Provider model selection",
        "Dynamic tool exposure and toggles",
        "Cache refresh and local data controls",
      ]),
    ],
    "callout",
  );

  const warningsList = renderCard(
    "Warnings",
    [renderList(config.warnings, { emptyText: "No config warnings." })],
  );

  const button = document.createElement("button");
  button.type = "button";
  safeSetText(button, "Validate Config");
  const result = createStatusLine();

  const actions = document.createElement("div");
  actions.className = "button-row";
  actions.appendChild(button);

  button.addEventListener("click", () => {
    void onValidate(result, button);
  });

  clearAndAppend(
    target,
    createSectionHeader("Settings Hub", "The browser-side configuration workspace for cortex-partner."),
    createBadgeRow([
      { label: "web config UI", tone: "accent" },
      { label: "provider aware", tone: "success" },
      { label: "local browser state", tone: "neutral" },
      { label: "no secret values shown", tone: "warning" },
    ]),
    statusCards,
    details,
    workspaceMap,
    warningsList,
    actions,
    result,
  );
}

function renderProviders(
  target: HTMLElement,
  store: DashboardSharedSettingsStore,
  api: DashboardApi,
): void {
  let providerRecords = store.snapshot.providers.providers.map(normalizeProviderCard);
  let draft = emptyProviderDraftState();
  let statusMessage = providerRecords.length > 0
    ? "Provider management ready. Use this workspace to manage providers instead of editing files by hand."
    : "No providers configured yet. Add one below or verify the configured provider file and API key env var wiring.";
  let statusTone: UiTone = providerRecords.length > 0 ? "success" : "warning";

  const loadProviderMetadata = (providerId: string) => {
    const match = (store.snapshot.providerModels.providers ?? []).find((provider) => provider.provider_id === providerId);
    return {
      model_ids_text: match ? match.models.map((model) => model.model).join("\n") : "",
      supports_tools: match ? match.models.some((model) => model.quality !== "unsupported_tools") : true,
    };
  };

  const beginEdit = (provider: ProviderUiRecord) => {
    const metadata = loadProviderMetadata(provider.provider_id);
    draft = {
      provider_id: provider.provider_id,
      display_name: provider.display_name,
      base_url: provider.base_url,
      api_key_env: provider.api_key_env,
      model_ids_text: metadata.model_ids_text,
      class_name: provider.class_name,
      supports_tools: metadata.supports_tools,
    };
    statusMessage = `Editing custom provider ${provider.provider_id}.`;
    statusTone = "neutral";
    paint();
  };

  const paint = () => {
    providerRecords = store.snapshot.providers.providers.map(normalizeProviderCard);

    const status = createStatusLine(statusMessage);
    setStatusLine(status, statusMessage, statusTone);

    const summaryBadges = createBadgeRow([
      { label: `${providerRecords.length} providers`, tone: "accent" },
      { label: `${providerRecords.filter((provider) => provider.enabled).length} enabled`, tone: "success" },
      { label: `${providerRecords.filter((provider) => provider.management_origin === "custom_db").length} custom`, tone: "neutral" },
      { label: `${providerRecords.filter((provider) => provider.api_key_env && !provider.api_key_present).length} keys missing`, tone: providerRecords.some((provider) => provider.api_key_env && !provider.api_key_present) ? "warning" : "success" },
    ]);

    const shell = document.createElement("div");
    shell.className = "management-shell";

    const formCard = document.createElement("article");
    formCard.className = "item-card management-card";
    formCard.appendChild(createText("h3", draft.provider_id ? `Edit ${draft.provider_id}` : "Add custom provider"));
    formCard.appendChild(
      createText(
        "p",
        "Custom providers persist in the browser settings DB and are merged into the live runtime catalog immediately.",
        "muted",
      ),
    );

    const providerIdInput = document.createElement("input");
    providerIdInput.type = "text";
    providerIdInput.value = draft.provider_id;
    providerIdInput.placeholder = "custom-provider";
    providerIdInput.setAttribute("data-testid", "web-provider-id-input");

    const displayNameInput = document.createElement("input");
    displayNameInput.type = "text";
    displayNameInput.value = draft.display_name;
    displayNameInput.placeholder = "Custom Provider";
    displayNameInput.setAttribute("data-testid", "web-provider-display-name-input");

    const baseUrlInput = document.createElement("input");
    baseUrlInput.type = "url";
    baseUrlInput.value = draft.base_url;
    baseUrlInput.placeholder = "https://api.example.com/v1";
    baseUrlInput.setAttribute("data-testid", "web-provider-base-url-input");

    const apiKeyEnvInput = document.createElement("input");
    apiKeyEnvInput.type = "text";
    apiKeyEnvInput.value = draft.api_key_env;
    apiKeyEnvInput.placeholder = "CUSTOM_PROVIDER_API_KEY";
    apiKeyEnvInput.setAttribute("data-testid", "web-provider-api-key-env-input");

    const classSelect = document.createElement("select");
    for (const option of PROVIDER_CLASS_OPTIONS) {
      const element = document.createElement("option");
      element.value = option;
      safeSetText(element, option);
      if (option === draft.class_name) {
        element.selected = true;
      }
      classSelect.appendChild(element);
    }

    const supportsTools = document.createElement("input");
    supportsTools.type = "checkbox";
    supportsTools.checked = draft.supports_tools;

    const modelIdsInput = document.createElement("textarea");
    modelIdsInput.value = draft.model_ids_text;
    modelIdsInput.placeholder = "model-one\nmodel-two";
    modelIdsInput.setAttribute("data-testid", "web-provider-model-ids-input");

    const formGrid = document.createElement("div");
    formGrid.className = "grid two-col";
    formGrid.appendChild(createControlField("Provider ID", providerIdInput));
    formGrid.appendChild(createControlField("Display name", displayNameInput));
    formGrid.appendChild(createControlField("Base URL", baseUrlInput));
    formGrid.appendChild(createControlField("API key env", apiKeyEnvInput));
    formGrid.appendChild(createControlField("Provider class", classSelect));

    const supportsToolsLabel = document.createElement("label");
    supportsToolsLabel.className = "toggle-row";
    supportsToolsLabel.appendChild(supportsTools);
    supportsToolsLabel.appendChild(createText("span", "Supports tools"));
    formGrid.appendChild(createControlField("Capability", supportsToolsLabel));

    formCard.appendChild(formGrid);
    formCard.appendChild(createControlField("Model IDs", modelIdsInput));

    const formActions = document.createElement("div");
    formActions.className = "button-row";

    const saveButton = document.createElement("button");
    saveButton.type = "button";
    saveButton.textContent = "Save provider";
    saveButton.setAttribute("data-testid", "web-provider-save");
    saveButton.addEventListener("click", () => {
      const nextDraft: ProviderDraftState = {
        provider_id: providerIdInput.value,
        display_name: displayNameInput.value,
        base_url: baseUrlInput.value,
        api_key_env: apiKeyEnvInput.value,
        model_ids_text: modelIdsInput.value,
        class_name: classSelect.value,
        supports_tools: supportsTools.checked,
      };
      const payload = providerDraftInput(nextDraft);
      if (!payload.provider_id || !payload.display_name || !payload.base_url || payload.model_ids.length === 0) {
        draft = nextDraft;
        statusMessage = "Provider ID, display name, base URL, and at least one model ID are required.";
        statusTone = "warning";
        paint();
        return;
      }
      void api.postProviderDefinition(payload)
        .then(async () => {
          draft = emptyProviderDraftState();
          statusMessage = `Saved provider definition for ${payload.provider_id}.`;
          statusTone = "success";
          await refreshSharedProviderSettingsData(store, api);
        })
        .catch((error) => {
          draft = nextDraft;
          statusMessage = error instanceof Error ? error.message : "Provider save failed.";
          statusTone = "danger";
          paint();
        });
    });

    const resetButton = document.createElement("button");
    resetButton.type = "button";
    resetButton.textContent = "Reset";
    resetButton.addEventListener("click", () => {
      draft = emptyProviderDraftState();
      statusMessage = "Provider form reset.";
      statusTone = "neutral";
      paint();
    });

    const deleteButton = document.createElement("button");
    deleteButton.type = "button";
    deleteButton.textContent = "Delete custom provider";
    deleteButton.disabled = draft.provider_id.trim().length === 0;
    deleteButton.addEventListener("click", () => {
      const providerId = providerIdInput.value.trim();
      if (!providerId) {
        return;
      }
      void api.deleteProviderDefinition(providerId)
        .then(async () => {
          draft = emptyProviderDraftState();
          statusMessage = `Deleted custom provider ${providerId}.`;
          statusTone = "warning";
          await refreshSharedProviderSettingsData(store, api);
        })
        .catch((error) => {
          statusMessage = error instanceof Error ? error.message : "Provider delete failed.";
          statusTone = "danger";
          paint();
        });
    });

    formActions.appendChild(saveButton);
    formActions.appendChild(resetButton);
    formActions.appendChild(deleteButton);
    formCard.appendChild(formActions);

    const listCard = document.createElement("article");
    listCard.className = "item-card management-card";
    listCard.appendChild(createText("h3", "Configured providers"));
    listCard.appendChild(createText("p", "Each provider card can toggle enablement, manage its key, and open custom definitions for editing.", "muted"));

    const listGrid = document.createElement("div");
    listGrid.className = "grid two-col management-list";
    if (providerRecords.length === 0) {
      listGrid.appendChild(createText("p", "No providers configured. Add one with the form on the left or verify the provider config file and API key env var setup."));
    }

    for (const provider of providerRecords) {
      const card = document.createElement("article");
      card.className = "item-card management-entity-card";

      const header = document.createElement("div");
      header.className = "card-header";
      const titleWrap = document.createElement("div");
      titleWrap.appendChild(createText("h3", provider.display_name));
      titleWrap.appendChild(createText("p", provider.provider_id, "muted"));
      header.appendChild(titleWrap);
      header.appendChild(
        createBadge(
          provider.enabled ? "enabled" : "disabled",
          provider.enabled ? "success" : "warning",
        ),
      );
      card.appendChild(header);
      card.appendChild(
        createChipRow([
          { label: provider.management_origin === "custom_db" ? "custom provider" : "built-in", tone: provider.management_origin === "custom_db" ? "accent" : "neutral" },
          { label: provider.kind.replace(/_/g, " "), tone: "neutral" },
          { label: provider.api_key_present ? "key present" : "key missing", tone: provider.api_key_present ? "success" : "warning" },
          { label: provider.api_key_source.replace(/_/g, " "), tone: "neutral" },
        ]),
      );
      card.appendChild(
        createInfoGrid([
          ["Class", provider.class_name.replace(/_/g, " ")],
          ["Models", String(provider.model_count)],
          ["Base URL", provider.base_url || "n/a"],
          ["API key env", provider.api_key_env || "none"],
        ]),
      );

      const actions = document.createElement("div");
      actions.className = "button-row";

      const enableWrap = document.createElement("label");
      enableWrap.className = "toggle-row";
      const enabledToggle = document.createElement("input");
      enabledToggle.type = "checkbox";
      enabledToggle.checked = provider.enabled;
      enabledToggle.addEventListener("change", () => {
        void api.postProviderEnabled(provider.provider_id, enabledToggle.checked)
          .then(async () => {
            statusMessage = `Provider ${enabledToggle.checked ? "enabled" : "disabled"}: ${provider.provider_id}.`;
            statusTone = "success";
            await refreshSharedProviderSettingsData(store, api);
          })
          .catch((error) => {
            statusMessage = error instanceof Error ? error.message : "Provider enablement update failed.";
            statusTone = "danger";
            paint();
          });
      });
      enableWrap.appendChild(enabledToggle);
      enableWrap.appendChild(createText("span", "Enabled"));
      actions.appendChild(enableWrap);

      if (provider.api_key_env) {
        const secretInput = document.createElement("input");
        secretInput.type = "password";
        secretInput.placeholder = `Save ${provider.api_key_env}`;
        secretInput.autocomplete = "off";
        secretInput.className = "management-secret-input";
        actions.appendChild(secretInput);

        const saveSecret = document.createElement("button");
        saveSecret.type = "button";
        saveSecret.textContent = provider.api_key_present ? "Update key" : "Save key";
        saveSecret.addEventListener("click", () => {
          const value = secretInput.value.trim();
          if (!value) {
            statusMessage = `Enter a value before saving ${provider.api_key_env}.`;
            statusTone = "warning";
            paint();
            return;
          }
          void api.postProviderSecret(provider.provider_id, value)
            .then(async () => {
              statusMessage = `Saved key for ${provider.provider_id}.`;
              statusTone = "success";
              await refreshSharedProviderSettingsData(store, api);
            })
            .catch((error) => {
              statusMessage = error instanceof Error ? error.message : "Provider key save failed.";
              statusTone = "danger";
              paint();
            });
        });
        actions.appendChild(saveSecret);

        const deleteSecret = document.createElement("button");
        deleteSecret.type = "button";
        deleteSecret.textContent = "Delete key";
        deleteSecret.addEventListener("click", () => {
          void api.deleteProviderSecret(provider.provider_id)
            .then(async () => {
              statusMessage = `Deleted key for ${provider.provider_id}.`;
              statusTone = "warning";
              await refreshSharedProviderSettingsData(store, api);
            })
            .catch((error) => {
              statusMessage = error instanceof Error ? error.message : "Provider key delete failed.";
              statusTone = "danger";
              paint();
            });
        });
        actions.appendChild(deleteSecret);
      }

      if (provider.management_origin === "custom_db") {
        const editButton = document.createElement("button");
        editButton.type = "button";
        editButton.textContent = "Edit";
        editButton.addEventListener("click", () => {
          beginEdit(provider);
        });
        actions.appendChild(editButton);

        const deleteCustom = document.createElement("button");
        deleteCustom.type = "button";
        deleteCustom.textContent = "Delete";
        deleteCustom.addEventListener("click", () => {
          void api.deleteProviderDefinition(provider.provider_id)
            .then(async () => {
              if (draft.provider_id === provider.provider_id) {
                draft = emptyProviderDraftState();
              }
              statusMessage = `Deleted custom provider ${provider.provider_id}.`;
              statusTone = "warning";
              await refreshSharedProviderSettingsData(store, api);
            })
            .catch((error) => {
              statusMessage = error instanceof Error ? error.message : "Provider delete failed.";
              statusTone = "danger";
              paint();
            });
        });
        actions.appendChild(deleteCustom);
      }

      card.appendChild(actions);
      listGrid.appendChild(card);
    }

    listCard.appendChild(listGrid);
    shell.appendChild(formCard);
    shell.appendChild(listCard);

    clearAndAppend(
      target,
      createSectionHeader("Providers", "Use the browser as a real provider management surface: add/edit/delete custom providers, toggle them, and manage encrypted provider keys."),
      summaryBadges,
      status,
      shell,
    );
  };

  store.subscribe(["providers", "providerModels"], paint);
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
  store: DashboardSharedSettingsStore,
  onSetupRefresh: () => Promise<string>,
): void {
  let refreshPending = false;
  let resultMessage = "";

  const paint = () => {
    const setup = store.snapshot.setupProviders;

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
    button.disabled = refreshPending;
    safeSetText(button, refreshPending ? "Refreshing setup cache..." : "Refresh Setup Cache");
    button.addEventListener("click", () => {
      if (refreshPending) {
        return;
      }
      refreshPending = true;
      resultMessage = "Refreshing setup cache...";
      paint();
      void onSetupRefresh()
        .then((message) => {
          resultMessage = message;
        })
        .catch((error) => {
          const message = error instanceof Error ? error.message : "request failed";
          resultMessage = `Refresh failed: ${message}`;
        })
        .finally(() => {
          refreshPending = false;
          paint();
        });
    });

    const result = document.createElement("div");
    result.className = "muted";
    safeSetText(result, resultMessage);

    clearAndAppend(container, createText("h3", "Providers"), summaryGrid, grid, button, result);
  };

  store.subscribe("setupProviders", paint);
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

function formatSetupActionResult(result: SetupActionResponse): string {
  return `Setup cache refreshed: status=${result.status}, namespaces=[${result.updated_cache_namespaces.join(", ")}]`;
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
  settingsStore: DashboardSharedSettingsStore,
): Promise<void> {
  try {
    const [status, config, providers, cliEngines, validations, tools, cache, setupProviders, setupCliEngines, benchmarkPartners, mixedPlans, alphaStatus, alphaDemoData, alphaReport, providerModels, dynamicTools] =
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
        api.getModels(),
        api.getDynamicTools(),
      ]);

    settingsStore.clearListeners();
    settingsStore.patch({ providers, providerModels, dynamicTools, setupProviders });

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
        settingsStore.snapshot.setupProviders.summary.actions_required,
        benchmarkPartners.partners.length > 0,
        flowState,
        () => {
          resetLocalProgressAndTimeline();
          void refreshDashboard(elements, api, settingsStore);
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
      elements.navigateToSection("alpha-demo");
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
      () => elements.navigateToSection("benchmark"),
      () => elements.navigateToSection("matchmaker"),
    );

    renderProtoStatus(elements.protoStatus);
    renderOverview(elements.overview, status);
    renderSafety(elements.safety);
    renderExecStatus(elements.execStatus, status);
    renderLocalData(elements.localData, status, api);
    renderProviderModels(elements.providerModels, settingsStore, api);
    renderDynamicToolsPanel(elements.dynamicToolsPanel, settingsStore, api);
    renderPartnerPlannerReadiness(elements.partnerPlannerReadiness, api);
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

    renderProviders(elements.providers, settingsStore, api);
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

    const setupProvidersSection = document.createElement("div");
    const setupCliEnginesSection = document.createElement("div");
    clearAndAppend(elements.setup, createText("h2", "Setup"), setupProvidersSection, setupCliEnginesSection);
    renderSetupProviders(setupProvidersSection, settingsStore, async () => {
      const result = await api.postSetupCacheRefresh();
      await refreshSharedProviderSettingsData(settingsStore, api);
      return formatSetupActionResult(result);
    });
    renderSetupCliEngines(setupCliEnginesSection, setupCliEngines);
    settingsStore.subscribe("setupProviders", refreshGettingStarted);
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
