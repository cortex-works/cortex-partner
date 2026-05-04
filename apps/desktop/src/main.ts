import "./styles.css";
import { invoke } from "@tauri-apps/api/core";

const rootElement = document.querySelector("#app");
if (!rootElement) {
  throw new Error("Missing app root element");
}
const root = rootElement as HTMLDivElement;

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
  diagnosticsRaw: string;
  loading: boolean;
  actionMessage: string;
  currentPage: number;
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
  diagnosticsRaw: "",
  loading: true,
  actionMessage: "",
  currentPage: 0,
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

function escapeHtml(input: string): string {
  return input
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/\"/g, "&quot;")
    .replace(/'/g, "&#39;");
}

function sanitizeUiText(input: unknown, maxChars: number): string {
  const raw = String(input ?? "");
  return capDisplayText(raw.split(SECRET_LITERAL).join("[REDACTED_SECRET]"), maxChars);
}

function capDisplayText(input: string, maxChars: number): string {
  if (input.length <= maxChars) {
    return input;
  }
  return `${input.slice(0, maxChars)}...`;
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

function jsonBlock(value: unknown): string {
  return `<pre class="json">${escapeHtml(JSON.stringify(value, null, 2))}</pre>`;
}

function formatStatusBadge(flag: unknown): string {
  const value = Boolean(flag);
  const cls = value ? "badge ok" : "badge warn";
  const label = value ? "yes" : "no";
  return `<span class="${cls}">${label}</span>`;
}

function renderProviders(): string {
  if (state.providers.length === 0) {
    return `<p class="muted">No providers found in config.</p>`;
  }
  return `
    <div class="list">
      ${state.providers
        .map(
          (provider) => `
            <article class="card">
              <h3>${escapeHtml(String(provider.display_name ?? provider.provider_id ?? "unknown"))}</h3>
              <p>id: ${escapeHtml(String(provider.provider_id ?? "unknown"))}</p>
              <p>kind: ${escapeHtml(String(provider.kind ?? "unknown"))}</p>
              <p>class: ${escapeHtml(String(provider.class ?? "unknown"))}</p>
              <p>enabled: ${formatStatusBadge(provider.enabled)}</p>
              <p>api key env: ${escapeHtml(String(provider.api_key_env ?? "none"))}</p>
              <p>api key present: ${formatStatusBadge(provider.api_key_present)}</p>
            </article>
          `,
        )
        .join("")}
    </div>
  `;
}

function renderCliEngines(): string {
  const cards = state.cliEngines
    .map(
      (engine) => `
      <article class="card">
        <h3>${escapeHtml(String(engine.display_name ?? engine.engine_id ?? "unknown"))}</h3>
        <p>id: ${escapeHtml(String(engine.engine_id ?? "unknown"))}</p>
        <p>kind: ${escapeHtml(String(engine.kind ?? "unknown"))}</p>
        <p>enabled: ${formatStatusBadge(engine.enabled)}</p>
        <p>executable: ${escapeHtml(String(engine.executable ?? "unknown"))}</p>
      </article>
    `,
    )
    .join("");

  const validationRows =
    state.validations.length === 0
      ? `<p class="muted">No validation summaries persisted yet.</p>`
      : `<div class="list">${state.validations
          .map(
            (row) => `
              <article class="card compact">
                <h4>${escapeHtml(String(row.engine_id ?? "unknown"))}</h4>
                <p>level: ${escapeHtml(String(row.validation_level ?? "unknown"))}</p>
                <p>probe: ${escapeHtml(String(row.probe_status ?? "unknown"))}</p>
                <p>prompt: ${escapeHtml(String(row.prompt_status ?? "not_run"))}</p>
                <p>version: ${escapeHtml(String(row.version ?? "unknown"))}</p>
              </article>
            `,
          )
          .join("")}</div>`;

  const probeRows =
    state.cliEngineProbes.length === 0
      ? `<p class="muted">No manual probe has been run in this UI session.</p>`
      : `<div class="list">${state.cliEngineProbes
          .map(
            (probe) => `
            <article class="card compact">
              <h4>${escapeHtml(String(probe.engine_id ?? "unknown"))}</h4>
              <p>available: ${formatStatusBadge(probe.available)}</p>
              <p>version: ${escapeHtml(String(probe.version ?? "unknown"))}</p>
              <p>safety: ${escapeHtml(String(probe.safety_status ?? "unknown"))}</p>
              <p>latency_ms: ${escapeHtml(String(probe.latency_ms ?? 0))}</p>
              <p>reason: ${escapeHtml(sanitizeDisplayText(probe.reason ?? "ok", MAX_UI_REASON_CHARS))}</p>
              <p>warnings: ${escapeHtml(
                Array.isArray(probe.warnings)
                  ? probe.warnings
                      .slice(0, 5)
                      .map((warning) => sanitizeDisplayText(warning, MAX_UI_WARNING_CHARS))
                      .join(" | ") || "none"
                  : "none",
              )}</p>
            </article>
          `,
          )
          .join("")}</div>`;

  return `
    <section>
      <div class="actions">
        <button id="btn-probe-cli" type="button">Probe CLI Engines</button>
        <button id="btn-refresh-validation" type="button">Refresh Validation Report</button>
      </div>
      <h3>Configured Engines</h3>
      <div class="list">${cards || `<p class="muted">No engines configured.</p>`}</div>
      <h3>Validation Summaries</h3>
      ${validationRows}
      <h3>Probe Output</h3>
      ${probeRows}
    </section>
  `;
}

function renderMcpSetup(): string {
  return `
    <section>
      <div class="actions">
        <button id="btn-gen-claude" type="button">Generate Claude Desktop Snippet</button>
        <button id="btn-gen-generic" type="button">Generate Generic MCP Snippet</button>
        <button id="btn-copy-snippet" type="button">Copy Snippet</button>
        <button id="btn-export-diagnostics" type="button">Export Diagnostics</button>
        <button id="btn-copy-diagnostics" type="button">Copy Diagnostics</button>
        <button id="btn-download-diagnostics" type="button">Download Diagnostics</button>
      </div>
      <h3>Known MCP Resources</h3>
      ${jsonBlock(state.mcpResources)}
      <h3>Snippet</h3>
      ${state.mcpSnippetRaw ? `<pre class="json">${escapeHtml(state.mcpSnippetRaw)}</pre>` : `<p class="muted">Generate a snippet to view copy-ready JSON.</p>`}
      <h3>Diagnostics</h3>
      ${state.diagnosticsRaw ? `<pre class="json">${escapeHtml(state.diagnosticsRaw)}</pre>` : `<p class="muted">Export diagnostics to view secret-safe setup JSON.</p>`}
    </section>
  `;
}

function renderSafety(): string {
  const readonlyReady = state.mcpResources.includes("cortex://capabilities/local-readonly-tools");
  return `
    <section>
      <ul class="safety-list">
        <li>No write-capable setup action is exposed in this MVP.</li>
        <li>No provider completion execution is triggered by default.</li>
        <li>No CLI engine prompt run is triggered by default.</li>
        <li>No raw API key values are displayed.</li>
        <li>Read-only tool broker capability resource visible: ${formatStatusBadge(readonlyReady)}</li>
      </ul>
      <p class="muted">This setup wizard is intentionally read-only for Phase 1.15.</p>
    </section>
  `;
}

function renderFinish(): string {
  return `
    <section>
      <h3>Suggested Next Commands</h3>
      <pre class="json">cargo run --bin cortex -- config validate
cargo run --bin cortex -- provider list
cargo run --bin cortex -- cli-engine doctor
cargo run --bin cortex -- cli-engine validation-report --limit 10
./scripts/desktop-smoke.sh</pre>
      <p class="muted">Next recommended phase: Phase 1.16 Setup Wizard QC + real packaging.</p>
    </section>
  `;
}

function renderPageBody(): string {
  if (state.loading) {
    return `<p>Loading setup data...</p>`;
  }
  if (state.currentPage === 0) {
    return `
      <section>
        <p>Cortex Partner routes routine coding tasks to cheaper/local models while keeping frontier model time for complex reasoning.</p>
        <p>This wizard is a setup assistant for read-only diagnostics and MCP configuration.</p>
      </section>
    `;
  }
  if (state.currentPage === 1) {
    return `
      <section>
        <div class="actions">
          <button id="btn-validate-config" type="button">Validate Config</button>
        </div>
        <h3>System Status</h3>
        ${jsonBlock(state.systemStatus)}
        <h3>Config Status</h3>
        ${jsonBlock(state.configStatus)}
      </section>
    `;
  }
  if (state.currentPage === 2) {
    return renderProviders();
  }
  if (state.currentPage === 3) {
    return renderCliEngines();
  }
  if (state.currentPage === 4) {
    return renderMcpSetup();
  }
  if (state.currentPage === 5) {
    return renderSafety();
  }
  return renderFinish();
}

function render(): void {
  root.innerHTML = `
    <main class="container">
      <header>
        <h1>Cortex Partner Setup Wizard</h1>
        <p>Phase 1.15 MVP • Read-only setup flow</p>
      </header>
      <nav class="tabs">
        ${pageTitles
          .map(
            (title, index) =>
              `<button class="tab ${index === state.currentPage ? "active" : ""}" data-page="${index}">${title}</button>`,
          )
          .join("")}
      </nav>
      <section class="panel">${renderPageBody()}</section>
      <footer class="footer">
        <div>${escapeHtml(state.actionMessage)}</div>
        <div class="pager">
          <button id="prev-page" type="button" ${state.currentPage === 0 ? "disabled" : ""}>Previous</button>
          <button id="next-page" type="button" ${state.currentPage === pageTitles.length - 1 ? "disabled" : ""}>Next</button>
        </div>
      </footer>
    </main>
  `;

  bindUiEvents();
}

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
    setActionMessage("Setup data loaded.");
  } catch (error) {
    setActionMessage(`Failed to load wizard data: ${String(error)}`);
  } finally {
    state.loading = false;
    render();
  }
}

async function onValidateConfig(): Promise<void> {
  try {
    state.configStatus = await invoke<AnyObject>("validate_config");
    setActionMessage("Config validation refreshed.");
  } catch (error) {
    setActionMessage(`Config validation failed: ${String(error)}`);
  }
  render();
}

async function onProbeCliEngines(): Promise<void> {
  try {
    state.cliEngineProbes = await invoke<AnyObject[]>("probe_cli_engines");
    setActionMessage("CLI probe completed.");
  } catch (error) {
    setActionMessage(`CLI probe failed: ${String(error)}`);
  }
  render();
}

async function onRefreshValidationReport(): Promise<void> {
  try {
    state.validations = await invoke<AnyObject[]>("refresh_validation_report", { limit: 25 });
    setActionMessage("Validation summaries refreshed.");
  } catch (error) {
    setActionMessage(`Refresh failed: ${String(error)}`);
  }
  render();
}

async function onGenerateSnippet(client: "claude_desktop" | "generic_stdio"): Promise<void> {
  try {
    state.mcpSnippet = await invoke<AnyObject>("generate_mcp_config_snippet", { client });
    state.mcpSnippetRaw = sanitizeSnippetRaw(JSON.stringify(state.mcpSnippet, null, 2));
    setActionMessage(`Generated ${client} MCP snippet.`);
  } catch (error) {
    setActionMessage(`Snippet generation failed: ${String(error)}`);
  }
  render();
}

async function onCopySnippet(): Promise<void> {
  if (!state.mcpSnippetRaw) {
    setActionMessage("No snippet to copy yet.");
    render();
    return;
  }
  try {
    await navigator.clipboard.writeText(state.mcpSnippetRaw);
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
    setActionMessage(`Diagnostics export failed: ${String(error)}`);
  }
  render();
}

async function onCopyDiagnostics(): Promise<void> {
  if (!state.diagnosticsRaw) {
    setActionMessage("No diagnostics export to copy yet.");
    render();
    return;
  }

  try {
    await navigator.clipboard.writeText(state.diagnosticsRaw);
    setActionMessage("Diagnostics copied to clipboard.");
  } catch {
    setActionMessage("Diagnostics copy failed. Copy manually from the diagnostics panel.");
  }
  render();
}

function onDownloadDiagnostics(): void {
  if (!state.diagnosticsRaw) {
    setActionMessage("No diagnostics export to download yet.");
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
      const nextPage = Number(button.dataset.page ?? "0");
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

  root.querySelector<HTMLButtonElement>("#btn-validate-config")?.addEventListener("click", () => {
    void onValidateConfig();
  });
  root.querySelector<HTMLButtonElement>("#btn-probe-cli")?.addEventListener("click", () => {
    void onProbeCliEngines();
  });
  root
    .querySelector<HTMLButtonElement>("#btn-refresh-validation")
    ?.addEventListener("click", () => {
      void onRefreshValidationReport();
    });
  root.querySelector<HTMLButtonElement>("#btn-gen-claude")?.addEventListener("click", () => {
    void onGenerateSnippet("claude_desktop");
  });
  root.querySelector<HTMLButtonElement>("#btn-gen-generic")?.addEventListener("click", () => {
    void onGenerateSnippet("generic_stdio");
  });
  root.querySelector<HTMLButtonElement>("#btn-copy-snippet")?.addEventListener("click", () => {
    void onCopySnippet();
  });
  root
    .querySelector<HTMLButtonElement>("#btn-export-diagnostics")
    ?.addEventListener("click", () => {
      void onExportDiagnostics();
    });
  root
    .querySelector<HTMLButtonElement>("#btn-copy-diagnostics")
    ?.addEventListener("click", () => {
      void onCopyDiagnostics();
    });
  root
    .querySelector<HTMLButtonElement>("#btn-download-diagnostics")
    ?.addEventListener("click", () => {
      onDownloadDiagnostics();
    });
}

void loadInitialData();
