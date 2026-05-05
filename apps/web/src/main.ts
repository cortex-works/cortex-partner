import {
  getCacheStatus,
  getCliEngineValidations,
  getCliEngines,
  getConfigStatus,
  getProviders,
  getStatus,
  getTools,
  postCacheRefresh,
  postConfigValidate,
} from "./api";
import type {
  CacheRefreshResponse,
  ConfigValidateResponse,
  StatusResponse,
} from "./types";
import "./styles.css";

const app = document.querySelector<HTMLDivElement>("#app");

if (!app) {
  throw new Error("dashboard root not found");
}

app.innerHTML = `
  <main class="shell">
    <header class="hero">
      <h1>Cortex Partner Dashboard</h1>
      <p class="subtitle">Phase 1.21 Browser Dashboard MVP</p>
      <p class="hint">Local API at /api/*, browser UI at /</p>
    </header>
    <section id="global-status" class="notice">Loading dashboard data...</section>
    <section id="overview" class="card"></section>
    <section id="config" class="card"></section>
    <section id="providers" class="card"></section>
    <section id="cli-engines" class="card"></section>
    <section id="tools" class="card"></section>
    <section id="cache" class="card"></section>
    <section id="safety" class="card"></section>
  </main>
`;

const globalStatus = document.querySelector<HTMLElement>("#global-status");
const overviewEl = document.querySelector<HTMLElement>("#overview");
const configEl = document.querySelector<HTMLElement>("#config");
const providersEl = document.querySelector<HTMLElement>("#providers");
const cliEnginesEl = document.querySelector<HTMLElement>("#cli-engines");
const toolsEl = document.querySelector<HTMLElement>("#tools");
const cacheEl = document.querySelector<HTMLElement>("#cache");
const safetyEl = document.querySelector<HTMLElement>("#safety");

function setNotice(message: string, isError = false): void {
  if (!globalStatus) {
    return;
  }
  globalStatus.textContent = message;
  globalStatus.classList.toggle("error", isError);
}

function renderOverview(status: StatusResponse): void {
  if (!overviewEl) {
    return;
  }

  const flags = Object.entries(status.feature_flags)
    .map(([name, value]) => `<li><strong>${name}</strong>: ${value}</li>`)
    .join("");

  overviewEl.innerHTML = `
    <h2>Overview</h2>
    <div class="grid two-col">
      <p><strong>API status:</strong> ${status.status}</p>
      <p><strong>App version:</strong> ${status.version}</p>
      <p><strong>Uptime:</strong> ${status.uptime_seconds}s</p>
      <p><strong>Timestamp:</strong> ${status.timestamp}</p>
    </div>
    <h3>Feature Flags</h3>
    <ul>${flags}</ul>
  `;
}

function renderSafety(): void {
  if (!safetyEl) {
    return;
  }

  safetyEl.innerHTML = `
    <h2>Safety</h2>
    <ul>
      <li>No secrets are displayed in this UI.</li>
      <li>No provider completion execution by default.</li>
      <li>No CLI prompt execution by default.</li>
      <li>Localhost-only default binding remains enforced.</li>
      <li>Desktop/Tauri path is frozen in this phase.</li>
    </ul>
  `;
}

async function refreshDashboard(): Promise<void> {
  try {
    const [status, config, providers, cliEngines, validations, tools, cache] =
      await Promise.all([
        getStatus(),
        getConfigStatus(),
        getProviders(),
        getCliEngines(),
        getCliEngineValidations(),
        getTools(),
        getCacheStatus(),
      ]);

    setNotice("Dashboard data loaded.");
    renderOverview(status);
    renderSafety();

    if (configEl) {
      const warnings = config.warnings
        .map((warning) => `<li>${warning}</li>`)
        .join("");
      configEl.innerHTML = `
        <h2>Config</h2>
        <p><strong>Provider config loaded:</strong> ${config.provider_config.loaded}</p>
        <p><strong>CLI config loaded:</strong> ${config.cli_engine_config.loaded}</p>
        <p><strong>Provider count:</strong> ${config.provider_config.provider_count}</p>
        <p><strong>CLI engine count:</strong> ${config.cli_engine_config.engine_count}</p>
        <p><strong>Warnings:</strong></p>
        <ul>${warnings || "<li>None</li>"}</ul>
        <button id="validate-config" type="button">Validate Config</button>
        <div id="validate-config-result" class="muted"></div>
      `;

      const validateButton = document.querySelector<HTMLButtonElement>(
        "#validate-config",
      );
      const validateResult = document.querySelector<HTMLElement>(
        "#validate-config-result",
      );
      validateButton?.addEventListener("click", async () => {
        validateButton.disabled = true;
        validateResult && (validateResult.textContent = "Validating...");
        try {
          const result = await postConfigValidate();
          renderValidateConfigResult(result, validateResult);
        } catch (error) {
          const message = error instanceof Error ? error.message : "request failed";
          validateResult && (validateResult.textContent = `Validation failed: ${message}`);
        } finally {
          validateButton.disabled = false;
        }
      });
    }

    if (providersEl) {
      const cards = providers.providers
        .map(
          (provider) => `
            <article class="item-card">
              <h3>${provider.display_name}</h3>
              <p><strong>ID:</strong> ${provider.provider_id}</p>
              <p><strong>api_key_env:</strong> ${provider.api_key_env ?? "none"}</p>
              <p><strong>api_key_present:</strong> ${provider.api_key_present}</p>
              <p><strong>model_count:</strong> ${provider.model_count}</p>
            </article>
          `,
        )
        .join("");
      providersEl.innerHTML = `<h2>Providers</h2><div class="grid three-col">${cards || "<p>No providers available.</p>"}</div>`;
    }

    if (cliEnginesEl) {
      const latestByEngine = new Map(
        validations.validations.map((row) => [row.engine_id, row]),
      );
      const cards = cliEngines.engines
        .map((engine) => {
          const latest = latestByEngine.get(engine.engine_id);
          return `
            <article class="item-card">
              <h3>${engine.display_name}</h3>
              <p><strong>ID:</strong> ${engine.engine_id}</p>
              <p><strong>enabled:</strong> ${engine.enabled}</p>
              <p><strong>executable:</strong> ${engine.executable}</p>
              <p><strong>validation level:</strong> ${engine.validation_level ?? "unknown"}</p>
              <p><strong>latest probe status:</strong> ${latest?.probe_status ?? engine.last_probe_status ?? "none"}</p>
            </article>
          `;
        })
        .join("");
      cliEnginesEl.innerHTML = `<h2>CLI Engines</h2><div class="grid three-col">${cards || "<p>No engines available.</p>"}</div>`;
    }

    if (toolsEl) {
      const toolRows = tools.tools
        .map(
          (tool) =>
            `<li><strong>${tool.tool_id}</strong> (${tool.safety_class}) - ${tool.description}</li>`,
        )
        .join("");
      toolsEl.innerHTML = `<h2>Tools</h2><ul>${toolRows || "<li>No tools found.</li>"}</ul>`;
    }

    if (cacheEl) {
      cacheEl.innerHTML = `
        <h2>Cache</h2>
        <p><strong>enabled:</strong> ${cache.enabled}</p>
        <p><strong>memory cache:</strong> ${cache.memory_cache}</p>
        <p><strong>sqlite kv cache:</strong> ${cache.sqlite_kv_cache}</p>
        <p><strong>semantic memory:</strong> ${cache.lancedb_semantic_memory}</p>
        <button id="refresh-cache" type="button">Refresh Cache (Placeholder)</button>
        <div id="refresh-cache-result" class="muted"></div>
      `;

      const refreshButton = document.querySelector<HTMLButtonElement>("#refresh-cache");
      const refreshResult = document.querySelector<HTMLElement>("#refresh-cache-result");
      refreshButton?.addEventListener("click", async () => {
        refreshButton.disabled = true;
        refreshResult && (refreshResult.textContent = "Refreshing...");
        try {
          const result = await postCacheRefresh();
          renderCacheRefreshResult(result, refreshResult);
        } catch (error) {
          const message = error instanceof Error ? error.message : "request failed";
          refreshResult && (refreshResult.textContent = `Refresh failed: ${message}`);
        } finally {
          refreshButton.disabled = false;
        }
      });
    }
  } catch (error) {
    const message = error instanceof Error ? error.message : "unknown error";
    setNotice(`Unable to load dashboard data: ${message}`, true);
  }
}

function renderValidateConfigResult(
  result: ConfigValidateResponse,
  target: HTMLElement | null,
): void {
  if (!target) {
    return;
  }

  target.textContent = `Validate result: status=${result.status}, provider_config_loaded=${result.provider_config_loaded}, cli_engine_config_loaded=${result.cli_engine_config_loaded}`;
}

function renderCacheRefreshResult(
  result: CacheRefreshResponse,
  target: HTMLElement | null,
): void {
  if (!target) {
    return;
  }

  target.textContent = `Cache refresh result: ${result.message}`;
}

void refreshDashboard();
