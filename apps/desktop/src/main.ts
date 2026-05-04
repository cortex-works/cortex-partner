import "./styles.css";
import { invoke } from "@tauri-apps/api/core";
import { computeWizardProgress, type WizardStep } from "./progress";

const rootElement = document.querySelector("#app");
if (!rootElement) {
  throw new Error("Missing app root element");
}
const root = rootElement as HTMLDivElement;

// ——— Types ———

type AnyObject = Record<string, unknown>;

type WizardState = {
  systemStatus: AnyObject | null;
  configStatus: AnyObject | null;
  providers: AnyObject[];
  cliEngines: AnyObject[];
  cliEngineProbes: AnyObject[];
  validations: AnyObject[];
  mcpResources: string[];
  mcpSnippet: AnyObject | null;
  mcpSnippetRaw: string;
  mcpClient: "claude_desktop" | "generic_stdio";
  mcpChecklist: { copied: boolean; pasted: boolean; restarted: boolean; verified: boolean };
  diagnosticsRaw: string;
  loading: boolean;
  actionMessage: string;
  currentPage: number;
  wizardProgress: WizardStep[];
};

const state: WizardState = {
  systemStatus: null,
  configStatus: null,
  providers: [],
  cliEngines: [],
  cliEngineProbes: [],
  validations: [],
  mcpResources: [],
  mcpSnippet: null,
  mcpSnippetRaw: "",
  mcpClient: "claude_desktop",
  mcpChecklist: { copied: false, pasted: false, restarted: false, verified: false },
  diagnosticsRaw: "",
  loading: true,
  actionMessage: "",
  currentPage: 0,
  wizardProgress: [],
};

const pageTitles = [
  "Welcome",
  "System Check",
  "Providers",
  "CLI Engines",
  "MCP Setup",
  "Safety",
  "Finish",
];

const SECRET_LITERAL = "SECRET_SHOULD_NOT_APPEAR";
const MAX_UI_MESSAGE_CHARS = 220;
const MAX_UI_REASON_CHARS = 160;
const MAX_UI_WARNING_CHARS = 120;
const MAX_JSON_PREVIEW_CHARS = 500;

// ——— Core helpers ———

function escapeHtml(input: string): string {
  return input
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}

function sanitizeUiText(input: unknown, maxChars: number): string {
  const raw = String(input ?? "");
  const safe = raw.split(SECRET_LITERAL).join("[REDACTED_SECRET]");
  return safe.length <= maxChars ? safe : safe.slice(0, maxChars) + "...";
}

function sanitizeDisplayText(input: unknown, maxChars: number): string {
  return sanitizeUiText(input, maxChars);
}

function sanitizeSnippetRaw(input: string): string {
  return input.split(SECRET_LITERAL).join("[REDACTED_SECRET]");
}

function setActionMessage(message: unknown): void {
  state.actionMessage = sanitizeDisplayText(message, MAX_UI_MESSAGE_CHARS);
}

// ——— UI component helpers (Module 6) ———

function statusBadge(
  status: "ok" | "warning" | "error" | "pending",
  override?: string,
): string {
  const labels: Record<string, string> = {
    ok: "ok",
    warning: "warn",
    error: "error",
    pending: "pending",
  };
  return "<span class=\"badge badge-" + status + "\">" + escapeHtml(override ?? labels[status]) + "</span>";
}

function boolBadge(flag: unknown, yesLabel = "yes", noLabel = "no"): string {
  return Boolean(flag) ? statusBadge("ok", yesLabel) : statusBadge("warning", noLabel);
}

function presentBadge(present: unknown): string {
  return Boolean(present) ? statusBadge("ok", "present") : statusBadge("warning", "missing");
}

function jsonPreview(value: unknown, maxChars = MAX_JSON_PREVIEW_CHARS): string {
  const raw = JSON.stringify(value, null, 2);
  const preview = raw.length > maxChars ? raw.slice(0, maxChars) + "\n... [truncated]" : raw;
  return "<pre class=\"json\">" + escapeHtml(preview) + "</pre>";
}

function copyButtonHtml(id: string, label = "Copy"): string {
  return "<button class=\"btn-copy\" id=\"" + escapeHtml(id) + "\" type=\"button\">" + escapeHtml(label) + "</button>";
}

function envVarHint(varName: string, helpText: string): string {
  const exportLine = "export " + varName + "=your_key_here";
  return (
    "\n    <div class=\"env-hint\">" +
    "\n      <div class=\"env-hint-row\">" +
    "\n        <code class=\"env-var-name\">" + escapeHtml(varName) + "</code>" +
    (helpText ? "\n        <span class=\"env-help-text\">" + escapeHtml(helpText) + "</span>" : "") +
    "\n      </div>" +
    "\n      <div class=\"copy-row\">" +
    "\n        <code class=\"copy-target\">" + escapeHtml(exportLine) + "</code>" +
    "\n        <button class=\"btn-copy-inline\" data-copy=\"" + escapeHtml(exportLine) + "\" type=\"button\">Copy</button>" +
    "\n      </div>" +
    "\n    </div>"
  );
}

function copyCmd(cmd: string, label = "Copy"): string {
  return (
    "\n    <div class=\"copy-row copy-cmd-row\">" +
    "\n      <code class=\"copy-target\">" + escapeHtml(cmd) + "</code>" +
    "\n      <button class=\"btn-copy-inline\" data-copy=\"" + escapeHtml(cmd) + "\" type=\"button\">" + escapeHtml(label) + "</button>" +
    "\n    </div>"
  );
}

function safetyNotice(items: string[]): string {
  return (
    "\n    <div class=\"safety-notice\">" +
    "\n      <strong>Safety guarantees:</strong>" +
    "\n      <ul>" + items.map((item) => "<li>" + escapeHtml(item) + "</li>").join("") + "</ul>" +
    "\n    </div>"
  );
}

function stepCard(step: WizardStep): string {
  const icons: Record<string, string> = { ok: "✓", warning: "⚠", error: "✗", pending: "○" };
  const icon = icons[step.status] ?? "○";
  return (
    "\n    <div class=\"step-card step-" + step.status + "\">" +
    "\n      <div class=\"step-card-header\">" +
    "\n        <span class=\"step-icon\">" + icon + "</span>" +
    "\n        <strong>" + escapeHtml(step.title) + "</strong>" +
    "\n        " + statusBadge(step.status) +
    "\n      </div>" +
    "\n      <p class=\"step-summary\">" + escapeHtml(step.short_summary) + "</p>" +
    "\n      <p class=\"step-next\"><em>Next:</em> " + escapeHtml(step.actionable_next_step) + "</p>" +
    "\n    </div>"
  );
}

// ——— Progress model (Module 1) ———

function updateProgress(): void {
  state.wizardProgress = computeWizardProgress({
    systemStatus: state.systemStatus,
    configStatus: state.configStatus,
    providers: state.providers,
    cliEngines: state.cliEngines,
    validations: state.validations,
    mcpResources: state.mcpResources,
    mcpSnippet: state.mcpSnippet,
  });
}

// ——— Provider help texts (Module 2) ———

const PROVIDER_HELP: Record<string, { helpText: string; docsHint: string }> = {
  openrouter: {
    helpText: "Cloud routing hub. Free tier available. Set OPENROUTER_API_KEY.",
    docsHint: "Get key at: openrouter.ai/keys",
  },
  openrouter_free: {
    helpText: "Cloud routing hub. Free tier available. Set OPENROUTER_API_KEY.",
    docsHint: "Get key at: openrouter.ai/keys",
  },
  groq: {
    helpText: "Fast inference. Generous free tier. Set GROQ_API_KEY.",
    docsHint: "Get key at: console.groq.com",
  },
  groq_free: {
    helpText: "Fast inference. Generous free tier. Set GROQ_API_KEY.",
    docsHint: "Get key at: console.groq.com",
  },
  cerebras: {
    helpText: "High-throughput inference. Set CEREBRAS_API_KEY.",
    docsHint: "Get key at: cloud.cerebras.ai",
  },
  cerebras_free: {
    helpText: "High-throughput inference. Set CEREBRAS_API_KEY.",
    docsHint: "Get key at: cloud.cerebras.ai",
  },
  ollama_local: {
    helpText: "Local model server. No API key required.",
    docsHint: "Install at: ollama.com",
  },
};

function providerHelp(id: string): { helpText: string; docsHint: string } | null {
  if (id in PROVIDER_HELP) return PROVIDER_HELP[id] ?? null;
  const base = id.replace(/_free$/, "").replace(/_cloud$/, "").replace(/_pro$/, "");
  return PROVIDER_HELP[base] ?? null;
}

// ——— Page renderers ———

function renderWelcome(): string {
  const progress = state.wizardProgress;
  const progressHtml =
    progress.length > 0
      ? "<h3>Setup Progress</h3><div class=\"progress-grid\">" + progress.map(stepCard).join("") + "</div>"
      : "";
  return (
    "\n    <section>" +
    "\n      <p>Cortex Partner routes routine coding tasks to cheaper/local models while keeping frontier model time for complex reasoning.</p>" +
    "\n      <p>This wizard is a read-only setup assistant for provider onboarding, MCP configuration, and diagnostics.</p>" +
    "\n      " + progressHtml +
    "\n    </section>"
  );
}

function renderSystemCheck(): string {
  const sysStep = state.wizardProgress.find((s) => s.id === "system_check");
  const cfgStep = state.wizardProgress.find((s) => s.id === "config_check");
  return (
    "\n    <section>" +
    "\n      <div class=\"actions\"><button id=\"btn-validate-config\" type=\"button\">Validate Config</button></div>" +
    (sysStep ? stepCard(sysStep) : "") +
    (cfgStep ? stepCard(cfgStep) : "") +
    "\n      <h3>System Status</h3>" + jsonPreview(state.systemStatus) +
    "\n      <h3>Config Status</h3>" + jsonPreview(state.configStatus) +
    "\n    </section>"
  );
}

function renderProviders(): string {
  const step = state.wizardProgress.find((s) => s.id === "providers");
  if (state.providers.length === 0) {
    return (
      "\n    <section>" +
      (step ? stepCard(step) : "") +
      "\n      <p class=\"muted\">No providers found in config.</p>" +
      copyCmd("cargo run --bin cortex -- provider list") +
      "\n    </section>"
    );
  }

  const cards = state.providers
    .map((provider) => {
      const id = String(provider["provider_id"] ?? "unknown");
      const name = String(provider["display_name"] ?? id);
      const kind = String(provider["kind"] ?? "unknown");
      const cls = String(provider["class"] ?? "unknown");
      const enabled = Boolean(provider["enabled"]);
      const apiKeyEnv = provider["api_key_env"] ? String(provider["api_key_env"]) : null;
      const apiKeyPresent = Boolean(provider["api_key_present"]);
      const modelCount = Number(provider["model_count"] ?? 0);
      const help = providerHelp(id);
      const cardStatus: "ok" | "warning" = !enabled
        ? "warning"
        : apiKeyPresent || !apiKeyEnv
          ? "ok"
          : "warning";

      return (
        "\n        <article class=\"card provider-card card-" + cardStatus + "\">" +
        "\n          <div class=\"card-title-row\">" +
        "\n            <h3>" + escapeHtml(name) + "</h3>" +
        "\n            " + statusBadge(cardStatus) +
        "\n          </div>" +
        "\n          <p>id: <code>" + escapeHtml(id) + "</code></p>" +
        "\n          <p>kind: " + escapeHtml(kind) + " / " + escapeHtml(cls) + "</p>" +
        "\n          <p>enabled: " + boolBadge(enabled) + "</p>" +
        "\n          <p>models: <strong>" + modelCount + "</strong></p>" +
        (apiKeyEnv
          ? "\n          <p>api key env: " + presentBadge(apiKeyPresent) + " <code>" + escapeHtml(apiKeyEnv) + "</code></p>"
          : "\n          <p>api key: " + statusBadge("ok", "no key required") + "</p>") +
        (!apiKeyPresent && apiKeyEnv
          ? envVarHint(apiKeyEnv, help?.helpText ?? "Set this env var to enable this provider.")
          : "") +
        (help?.docsHint ? "\n          <p class=\"muted\">" + escapeHtml(help.docsHint) + "</p>" : "") +
        (!enabled ? "\n          <p class=\"warn-text\">Provider disabled. Check default-providers.json.</p>" : "") +
        "\n        </article>"
      );
    })
    .join("");

  return (
    "\n    <section>" +
    (step ? stepCard(step) : "") +
    safetyNotice([
      "API key values are never displayed.",
      "No provider completion is triggered from this wizard.",
      "Only env var names are shown; set values in your shell environment.",
    ]) +
    "\n      <div class=\"list\">" + cards + "</div>" +
    "\n    </section>"
  );
}

function renderCliEngines(): string {
  const step = state.wizardProgress.find((s) => s.id === "cli_engines");

  const engineCards =
    state.cliEngines.length === 0
      ? "<p class=\"muted\">No CLI engines configured.</p>"
      : state.cliEngines
          .map((engine) => {
            const id = String(engine["engine_id"] ?? "unknown");
            const name = String(engine["display_name"] ?? id);
            const exec = String(engine["executable"] ?? "unknown");
            const enabled = Boolean(engine["enabled"]);
            const mutationGuard = Boolean(engine["mutation_guard"]);
            const validation = state.validations.find((v) => v["engine_id"] === id);
            const probeStatus = validation ? String(validation["probe_status"] ?? "not_run") : "not_run";
            const available = validation ? Boolean(validation["executable_available"]) : false;
            const version = validation ? String(validation["version"] ?? "unknown") : "unknown";
            const level = validation ? String(validation["validation_level"] ?? "none") : "none";
            const promptStatus = validation ? String(validation["prompt_status"] ?? "not_run") : "not_run";
            const createdAt = validation ? String(validation["created_at"] ?? "") : "";
            const cardStatus: "ok" | "warning" = available ? "ok" : "warning";
            const probeCmd = "cargo run --bin cortex -- cli-engine probe " + id;
            const promptCmdTemplate = "cargo run --bin cortex -- cli-engine run --engine-id " + id + " --text \"test\"";

            return (
              "\n              <article class=\"card cli-card card-" + cardStatus + "\">" +
              "\n                <div class=\"card-title-row\">" +
              "\n                  <h3>" + escapeHtml(name) + "</h3>" +
              "\n                  " + statusBadge(cardStatus) +
              "\n                </div>" +
              "\n                <p>id: <code>" + escapeHtml(id) + "</code></p>" +
              "\n                <p>executable: <code>" + escapeHtml(exec) + "</code></p>" +
              "\n                <p>enabled: " + boolBadge(enabled) + "</p>" +
              "\n                <p>available: " + boolBadge(available, "available", "not found") + "</p>" +
              "\n                <p>version: " + escapeHtml(version) + "</p>" +
              "\n                <p>validation level: <code>" + escapeHtml(level) + "</code></p>" +
              "\n                <p>probe status: <code>" + escapeHtml(probeStatus) + "</code></p>" +
              "\n                <p>prompt status: <code>" + escapeHtml(promptStatus) + "</code></p>" +
              "\n                <p>mutation guard: " + boolBadge(mutationGuard, "on", "off") + "</p>" +
              (createdAt ? "\n                <p class=\"muted\">validated: " + escapeHtml(createdAt) + "</p>" : "") +
              "\n                <div class=\"cmd-section\">" +
              "\n                  <p class=\"muted cmd-label\">Probe-only (safe, no prompt):</p>" +
              copyCmd(probeCmd) +
              "\n                  <p class=\"muted cmd-label\">Prompt validation — opt-in, run manually:</p>" +
              copyCmd(promptCmdTemplate) +
              (!mutationGuard ? "\n                  <p class=\"warn-text\">⚠ mutation_guard=false — enable for safer validation.</p>" : "") +
              "\n                </div>" +
              "\n              </article>"
            );
          })
          .join("");

  const validationRows =
    state.validations.length === 0
      ? "<p class=\"muted\">No validation summaries persisted yet. Run a validation first.</p>"
      : "<div class=\"list\">" +
        state.validations.map((row) =>
          "\n              <article class=\"card compact\">" +
          "\n                <h4>" + escapeHtml(String(row["engine_id"] ?? "unknown")) + "</h4>" +
          "\n                <p>level: " + escapeHtml(String(row["validation_level"] ?? "unknown")) + "</p>" +
          "\n                <p>probe: " + escapeHtml(String(row["probe_status"] ?? "unknown")) + "</p>" +
          "\n                <p>prompt: " + escapeHtml(String(row["prompt_status"] ?? "not_run")) + "</p>" +
          "\n                <p>mutation guard: " + escapeHtml(String(row["mutation_guard_status"] ?? "unknown")) + "</p>" +
          "\n                <p>version: " + escapeHtml(String(row["version"] ?? "unknown")) + "</p>" +
          "\n                <p class=\"muted\">" + escapeHtml(String(row["created_at"] ?? "")) + "</p>" +
          "\n              </article>"
        ).join("") +
        "</div>";

  const probeRows =
    state.cliEngineProbes.length === 0
      ? "<p class=\"muted\">No manual probe run in this session.</p>"
      : "<div class=\"list\">" +
        state.cliEngineProbes.map((probe) =>
          "\n            <article class=\"card compact\">" +
          "\n              <h4>" + escapeHtml(String(probe["engine_id"] ?? "unknown")) + "</h4>" +
          "\n              <p>available: " + boolBadge(probe["available"], "available", "not found") + "</p>" +
          "\n              <p>version: " + escapeHtml(String(probe["version"] ?? "unknown")) + "</p>" +
          "\n              <p>safety: " + escapeHtml(String(probe["safety_status"] ?? "unknown")) + "</p>" +
          "\n              <p>latency: " + escapeHtml(String(probe["latency_ms"] ?? 0)) + "ms</p>" +
          "\n              <p>reason: " + escapeHtml(sanitizeDisplayText(probe["reason"] ?? "ok", MAX_UI_REASON_CHARS)) + "</p>" +
          "\n              <p>warnings: " + escapeHtml(
            Array.isArray(probe["warnings"])
              ? (probe["warnings"] as unknown[]).slice(0, 5).map((w) => sanitizeDisplayText(w, MAX_UI_WARNING_CHARS)).join(" | ") || "none"
              : "none"
          ) + "</p>" +
          "\n            </article>"
        ).join("") +
        "</div>";

  return (
    "\n    <section>" +
    (step ? stepCard(step) : "") +
    "\n      <div class=\"actions\">" +
    "\n        <button id=\"btn-probe-cli\" type=\"button\">Probe CLI Engines</button>" +
    "\n        <button id=\"btn-refresh-validation\" type=\"button\">Refresh Validation Report</button>" +
    "\n      </div>" +
    safetyNotice([
      "Probe-only: reads version/path info. Safe, no prompt execution.",
      "Prompt validation requires manual CLI command or explicit opt-in.",
      "No CLI prompt execution is triggered from this wizard by default.",
    ]) +
    "\n      <h3>Configured Engines</h3>" +
    "\n      <div class=\"list\">" + engineCards + "</div>" +
    "\n      <h3>Validation Summaries</h3>" + validationRows +
    "\n      <h3>Session Probe Output</h3>" + probeRows +
    "\n    </section>"
  );
}

function renderMcpSetup(): string {
  const step = state.wizardProgress.find((s) => s.id === "mcp_setup");
  const { mcpClient, mcpChecklist } = state;

  const snippetHtml = state.mcpSnippetRaw
    ? "<pre class=\"json\">" + escapeHtml(state.mcpSnippetRaw) + "</pre>"
    : "<p class=\"muted\">Generate a snippet to view copy-ready JSON.</p>";

  let pathWarning = "";
  if (state.mcpSnippet) {
    const cmdStr = JSON.stringify(state.mcpSnippet);
    if (cmdStr.includes("/path/to/") || cmdStr.includes("CORTEX_MCP_PATH")) {
      pathWarning = "<p class=\"warn-text\">⚠ Snippet contains a placeholder path. Replace with your actual cortex-mcp binary path.</p>";
    }
  }

  const checklist =
    "\n    <div class=\"checklist\">" +
    "\n      <h4>Setup Checklist</h4>" +
    "\n      <label class=\"check-item\"><input type=\"checkbox\" id=\"chk-copy\"" + (mcpChecklist.copied ? " checked" : "") + "> Copy the snippet above</label>" +
    "\n      <label class=\"check-item\"><input type=\"checkbox\" id=\"chk-paste\"" + (mcpChecklist.pasted ? " checked" : "") + "> Paste into your MCP client config file</label>" +
    "\n      <label class=\"check-item\"><input type=\"checkbox\" id=\"chk-restart\"" + (mcpChecklist.restarted ? " checked" : "") + "> Restart your MCP client</label>" +
    "\n      <label class=\"check-item\"><input type=\"checkbox\" id=\"chk-verify\"" + (mcpChecklist.verified ? " checked" : "") + "> Verify tools/resources are visible in your client</label>" +
    "\n    </div>";

  return (
    "\n    <section>" +
    (step ? stepCard(step) : "") +
    "\n      <div class=\"client-selector\">" +
    "\n        <button id=\"btn-client-claude\" type=\"button\" class=\"client-btn" + (mcpClient === "claude_desktop" ? " active" : "") + "\">Claude Desktop</button>" +
    "\n        <button id=\"btn-client-generic\" type=\"button\" class=\"client-btn" + (mcpClient === "generic_stdio" ? " active" : "") + "\">Generic stdio</button>" +
    "\n        <button id=\"btn-gen-snippet\" type=\"button\">Generate Snippet</button>" +
    "\n        " + copyButtonHtml("btn-copy-snippet", "Copy Snippet") +
    "\n      </div>" +
    pathWarning +
    "\n      <h3>Snippet</h3>" + snippetHtml +
    checklist +
    "\n      <h3>Known MCP Resources (" + state.mcpResources.length + ")</h3>" +
    jsonPreview(state.mcpResources, 600) +
    "\n    </section>"
  );
}

function renderSafety(): string {
  const step = state.wizardProgress.find((s) => s.id === "safety");
  const readonlyReady = state.mcpResources.includes("cortex://capabilities/local-readonly-tools");
  return (
    "\n    <section>" +
    (step ? stepCard(step) : "") +
    safetyNotice([
      "No write-capable action is exposed in this setup wizard.",
      "No provider completion execution is triggered by default.",
      "No CLI engine prompt run is triggered by default.",
      "No raw API key values are displayed anywhere in this UI.",
      "Diagnostics JSON output is redacted before display.",
      "All displayed text is HTML-escaped.",
    ]) +
    "\n      <ul class=\"safety-list\">" +
    "\n        <li>Read-only tool broker capability resource visible: " + boolBadge(readonlyReady) + "</li>" +
    "\n        <li>Probe-only mode: executes version check only, no prompt execution.</li>" +
    "\n        <li>Mutation guard: CLI engines default to mutation-guard-enabled.</li>" +
    "\n      </ul>" +
    "\n      <p class=\"muted\">Phase 1.17B — Read-only setup wizard with provider and CLI engine onboarding.</p>" +
    "\n    </section>"
  );
}

function renderDiagnosticsInline(): string {
  if (!state.diagnosticsRaw) {
    return "<p class=\"muted\">Export diagnostics to view secret-safe setup JSON.</p>";
  }
  let parsed: AnyObject | null = null;
  try {
    parsed = JSON.parse(state.diagnosticsRaw) as AnyObject;
  } catch {
    return "<pre class=\"json\">" + escapeHtml(state.diagnosticsRaw.slice(0, 2000)) + "</pre>";
  }
  if (!parsed) return "<p class=\"muted\">Could not parse diagnostics JSON.</p>";

  const safeObj = parsed;
  const timestamp = safeObj["timestamp"]
    ? "<p><strong>Timestamp:</strong> " + escapeHtml(String(safeObj["timestamp"])) + "</p>"
    : "";
  const appVersion = safeObj["app_version"]
    ? "<p><strong>App version:</strong> " + escapeHtml(String(safeObj["app_version"])) + "</p>"
    : "";

  const sectionKeys = [
    "system_status", "config_status", "providers", "cli_engines",
    "validation_summary", "mcp_resources", "mcp_snippet_shape",
  ];
  const sections = sectionKeys
    .filter((key) => key in safeObj)
    .map((key) => {
      const value = safeObj[key];
      const label = key.replace(/_/g, " ").replace(/\b\w/g, (c) => c.toUpperCase());
      const preview = JSON.stringify(value, null, 2);
      const capped = preview.length > 800 ? preview.slice(0, 800) + "\n... [truncated]" : preview;
      return (
        "\n        <details class=\"diag-section\">" +
        "\n          <summary>" + escapeHtml(label) + "</summary>" +
        "\n          <pre class=\"json\">" + escapeHtml(capped) + "</pre>" +
        "\n        </details>"
      );
    })
    .join("");

  return (
    "\n    <div class=\"diag-export\">" +
    "\n      <div class=\"diag-notice\">" +
    "\n        <strong>Redaction notice:</strong> All secret values are redacted. Only env var names and present/missing status are included." +
    "\n      </div>" +
    timestamp + appVersion +
    sections +
    "\n    </div>"
  );
}

function renderFinish(): string {
  const step = state.wizardProgress.find((s) => s.id === "finish");
  const allSteps = state.wizardProgress.filter((s) => s.id !== "finish");
  return (
    "\n    <section>" +
    (step ? stepCard(step) : "") +
    "\n      <h3>Setup Summary</h3>" +
    "\n      <div class=\"progress-grid\">" + allSteps.map(stepCard).join("") + "</div>" +
    "\n      <h3>Suggested Next Commands</h3>" +
    "\n      <pre class=\"json\">cargo run --bin cortex -- config validate\ncargo run --bin cortex -- provider list\ncargo run --bin cortex -- cli-engine doctor\ncargo run --bin cortex -- cli-engine validation-report --limit 10\n./scripts/desktop-smoke.sh</pre>" +
    "\n      <p class=\"muted\">Next recommended phase: Phase 1.18 Desktop Release Packaging Matrix.</p>" +
    "\n      <div class=\"actions\">" +
    "\n        <button id=\"btn-export-diagnostics\" type=\"button\">Export Diagnostics</button>" +
    "\n        <button id=\"btn-copy-diagnostics\" type=\"button\">Copy Diagnostics JSON</button>" +
    "\n        <button id=\"btn-download-diagnostics\" type=\"button\">Download Diagnostics</button>" +
    "\n      </div>" +
    renderDiagnosticsInline() +
    "\n    </section>"
  );
}

// ——— Root render ———

function renderPageBody(): string {
  if (state.loading) return "<p>Loading setup data...</p>";
  switch (state.currentPage) {
    case 0: return renderWelcome();
    case 1: return renderSystemCheck();
    case 2: return renderProviders();
    case 3: return renderCliEngines();
    case 4: return renderMcpSetup();
    case 5: return renderSafety();
    default: return renderFinish();
  }
}

function render(): void {
  const pageToStepId: Array<string | null> = [
    null, "system_check", "providers", "cli_engines", "mcp_setup", "safety", "finish",
  ];
  const stepMap = new Map(state.wizardProgress.map((s) => [s.id, s]));
  const STATUS_ICON: Record<string, string> = { ok: " ✓", warning: " ⚠", error: " ✗", pending: "" };

  const tabs = pageTitles
    .map((title, index) => {
      const sid = pageToStepId[index];
      const step = sid ? stepMap.get(sid) : null;
      const icon = step ? (STATUS_ICON[step.status] ?? "") : "";
      return "<button class=\"tab " + (index === state.currentPage ? "active" : "") + "\" data-page=\"" + index + "\">" + escapeHtml(title) + icon + "</button>";
    })
    .join("");

  root.innerHTML =
    "\n    <main class=\"container\">" +
    "\n      <header>" +
    "\n        <h1>Cortex Partner Setup Wizard</h1>" +
    "\n        <p>Phase 1.17B \u2022 Read-only provider and MCP onboarding</p>" +
    "\n      </header>" +
    "\n      <nav class=\"tabs\">" + tabs + "</nav>" +
    "\n      <section class=\"panel\">" + renderPageBody() + "</section>" +
    "\n      <footer class=\"footer\">" +
    "\n        <div>" + escapeHtml(state.actionMessage) + "</div>" +
    "\n        <div class=\"pager\">" +
    "\n          <button id=\"prev-page\" type=\"button\"" + (state.currentPage === 0 ? " disabled" : "") + ">Previous</button>" +
    "\n          <button id=\"next-page\" type=\"button\"" + (state.currentPage === pageTitles.length - 1 ? " disabled" : "") + ">Next</button>" +
    "\n        </div>" +
    "\n      </footer>" +
    "\n    </main>";

  bindUiEvents();
}

// ——— Event handlers ———

async function onValidateConfig(): Promise<void> {
  try {
    state.configStatus = await invoke<AnyObject>("validate_config");
    updateProgress();
    setActionMessage("Config validation refreshed.");
  } catch (error) {
    setActionMessage("Config validation failed: " + String(error));
  }
  render();
}

async function onProbeCliEngines(): Promise<void> {
  try {
    state.cliEngineProbes = await invoke<AnyObject[]>("probe_cli_engines");
    setActionMessage("CLI probe completed.");
  } catch (error) {
    setActionMessage("CLI probe failed: " + String(error));
  }
  render();
}

async function onRefreshValidationReport(): Promise<void> {
  try {
    state.validations = await invoke<AnyObject[]>("refresh_validation_report", { limit: 25 });
    updateProgress();
    setActionMessage("Validation summaries refreshed.");
  } catch (error) {
    setActionMessage("Refresh failed: " + String(error));
  }
  render();
}

async function onGenerateSnippet(client: "claude_desktop" | "generic_stdio"): Promise<void> {
  try {
    state.mcpSnippet = await invoke<AnyObject>("generate_mcp_config_snippet", { client });
    state.mcpSnippetRaw = sanitizeSnippetRaw(JSON.stringify(state.mcpSnippet, null, 2));
    updateProgress();
    setActionMessage("Generated " + client + " MCP snippet.");
  } catch (error) {
    setActionMessage("Snippet generation failed: " + String(error));
  }
  render();
}

async function onCopySnippet(): Promise<void> {
  if (!state.mcpSnippetRaw) {
    setActionMessage("No snippet to copy yet. Generate a snippet first.");
    render();
    return;
  }
  try {
    await navigator.clipboard.writeText(state.mcpSnippetRaw);
    state.mcpChecklist.copied = true;
    setActionMessage("Snippet copied to clipboard.");
  } catch {
    setActionMessage("Clipboard write failed. Copy manually from the snippet panel.");
  }
  render();
}

async function onExportDiagnostics(): Promise<void> {
  try {
    const diagnostics = await invoke<AnyObject>("export_setup_diagnostics", { limit: 25 });
    state.diagnosticsRaw = sanitizeSnippetRaw(JSON.stringify(diagnostics, null, 2));
    setActionMessage("Diagnostics export generated.");
  } catch (error) {
    setActionMessage("Diagnostics export failed: " + String(error));
  }
  render();
}

async function onCopyDiagnostics(): Promise<void> {
  if (!state.diagnosticsRaw) {
    setActionMessage("No diagnostics export to copy yet. Export first.");
    render();
    return;
  }
  try {
    await navigator.clipboard.writeText(state.diagnosticsRaw);
    setActionMessage("Diagnostics copied to clipboard.");
  } catch {
    setActionMessage("Diagnostics copy failed. Copy manually.");
  }
  render();
}

function onDownloadDiagnostics(): void {
  if (!state.diagnosticsRaw) {
    setActionMessage("No diagnostics export to download yet. Export first.");
    render();
    return;
  }
  const blob = new Blob([state.diagnosticsRaw], { type: "application/json" });
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = "cortex-setup-diagnostics.json";
  link.click();
  URL.revokeObjectURL(url);
  setActionMessage("Diagnostics download started.");
  render();
}

function bindUiEvents(): void {
  root.querySelectorAll<HTMLButtonElement>(".tab").forEach((button) => {
    button.addEventListener("click", () => {
      const nextPage = Number(button.dataset["page"] ?? "0");
      state.currentPage = Number.isNaN(nextPage) ? 0 : nextPage;
      render();
    });
  });
  root.querySelector<HTMLButtonElement>("#prev-page")?.addEventListener("click", () => {
    state.currentPage = Math.max(0, state.currentPage - 1);
    render();
  });
  root.querySelector<HTMLButtonElement>("#next-page")?.addEventListener("click", () => {
    state.currentPage = Math.min(pageTitles.length - 1, state.currentPage + 1);
    render();
  });
  root.querySelector<HTMLButtonElement>("#btn-validate-config")?.addEventListener("click", () => { void onValidateConfig(); });
  root.querySelector<HTMLButtonElement>("#btn-probe-cli")?.addEventListener("click", () => { void onProbeCliEngines(); });
  root.querySelector<HTMLButtonElement>("#btn-refresh-validation")?.addEventListener("click", () => { void onRefreshValidationReport(); });
  root.querySelector<HTMLButtonElement>("#btn-client-claude")?.addEventListener("click", () => { state.mcpClient = "claude_desktop"; render(); });
  root.querySelector<HTMLButtonElement>("#btn-client-generic")?.addEventListener("click", () => { state.mcpClient = "generic_stdio"; render(); });
  root.querySelector<HTMLButtonElement>("#btn-gen-snippet")?.addEventListener("click", () => { void onGenerateSnippet(state.mcpClient); });
  root.querySelector<HTMLButtonElement>("#btn-copy-snippet")?.addEventListener("click", () => { void onCopySnippet(); });
  root.querySelector<HTMLInputElement>("#chk-copy")?.addEventListener("change", (e) => { state.mcpChecklist.copied = (e.target as HTMLInputElement).checked; });
  root.querySelector<HTMLInputElement>("#chk-paste")?.addEventListener("change", (e) => { state.mcpChecklist.pasted = (e.target as HTMLInputElement).checked; });
  root.querySelector<HTMLInputElement>("#chk-restart")?.addEventListener("change", (e) => { state.mcpChecklist.restarted = (e.target as HTMLInputElement).checked; });
  root.querySelector<HTMLInputElement>("#chk-verify")?.addEventListener("change", (e) => { state.mcpChecklist.verified = (e.target as HTMLInputElement).checked; });
  root.querySelector<HTMLButtonElement>("#btn-export-diagnostics")?.addEventListener("click", () => { void onExportDiagnostics(); });
  root.querySelector<HTMLButtonElement>("#btn-copy-diagnostics")?.addEventListener("click", () => { void onCopyDiagnostics(); });
  root.querySelector<HTMLButtonElement>("#btn-download-diagnostics")?.addEventListener("click", () => { onDownloadDiagnostics(); });
  root.querySelectorAll<HTMLButtonElement>(".btn-copy-inline").forEach((button) => {
    button.addEventListener("click", () => {
      const text = button.dataset["copy"] ?? "";
      if (!text) return;
      navigator.clipboard.writeText(text).then(() => {
        const orig = button.textContent;
        button.textContent = "Copied!";
        setTimeout(() => { button.textContent = orig; }, 1500);
      }).catch(() => {
        setActionMessage("Clipboard write failed. Copy manually.");
        render();
      });
    });
  });
}

// ——— Data loading ———

async function loadInitialData(): Promise<void> {
  state.loading = true;
  render();
  try {
    const [systemStatus, configStatus, providers, cliEngines, validations, mcpResources, snippet] =
      await Promise.all([
        invoke<AnyObject>("get_system_status"),
        invoke<AnyObject>("get_config_status"),
        invoke<AnyObject[]>("list_providers"),
        invoke<AnyObject[]>("list_cli_engines"),
        invoke<AnyObject[]>("get_cli_engine_validations", { limit: 25 }),
        invoke<string[]>("list_mcp_resources"),
        invoke<AnyObject>("generate_mcp_config_snippet", { client: "claude_desktop" }),
      ]);
    state.systemStatus = systemStatus;
    state.configStatus = configStatus;
    state.providers = providers;
    state.cliEngines = cliEngines;
    state.validations = validations;
    state.mcpResources = mcpResources;
    state.mcpSnippet = snippet;
    state.mcpSnippetRaw = sanitizeSnippetRaw(JSON.stringify(snippet, null, 2));
    updateProgress();
    setActionMessage("Setup data loaded.");
  } catch (error) {
    setActionMessage("Failed to load wizard data: " + String(error));
  } finally {
    state.loading = false;
    render();
  }
}

void loadInitialData();
