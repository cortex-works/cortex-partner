import { startTransition, useDeferredValue, useEffect, useState } from "react";

import {
  exportDiagnostics,
  generateSnippet,
  loadControlRoom,
  refreshValidationSnapshot,
  runtimeLabel,
  validateControlRoom,
} from "./api";
import type {
  CliEngineRecord,
  ConfigSummary,
  ControlRoomSnapshot,
  ControlRoomView,
  McpClient,
  ProviderRecord,
} from "./types";

const VIEWS: Array<{ id: ControlRoomView; label: string; eyebrow: string; title: string; description: string }> = [
  {
    id: "overview",
    label: "Overview",
    eyebrow: "Mission",
    title: "Control room for provider and CLI onboarding",
    description: "A React-first desktop shell for reviewing config health, provider readiness, CLI engine validation, and MCP setup without digging through a frozen prototype wizard.",
  },
  {
    id: "providers",
    label: "Providers",
    eyebrow: "Config",
    title: "Provider readiness, API env posture, and docs hints",
    description: "See which providers are enabled, which keys are present, and where the next fix should happen without exposing secrets.",
  },
  {
    id: "engines",
    label: "CLI Engines",
    eyebrow: "Execution",
    title: "Executable availability, validation signals, and guard posture",
    description: "Track CLI engine readiness with the latest probe and validation state instead of reading raw JSON dumps.",
  },
  {
    id: "mcp",
    label: "MCP",
    eyebrow: "Desktop handoff",
    title: "Launcher snippet and resource surface",
    description: "Generate MCP client snippets, inspect launcher commands, and keep the stdio setup path visible from the same control surface.",
  },
  {
    id: "diagnostics",
    label: "Diagnostics",
    eyebrow: "Evidence",
    title: "Paths, warnings, and exported diagnostic payloads",
    description: "Keep the full setup evidence nearby for review, copy-paste, and release prep without sacrificing the cleaner operator UI.",
  },
];

function formatNumber(value: number): string {
  return new Intl.NumberFormat().format(value);
}

function statusTone(valid: boolean, warnings: number): "success" | "warning" | "danger" {
  if (!valid) {
    return "danger";
  }
  return warnings > 0 ? "warning" : "success";
}

function engineTone(engine: CliEngineRecord): "success" | "warning" | "danger" {
  if (!engine.enabled) {
    return "warning";
  }
  if (engine.validation?.executableAvailable === false) {
    return "danger";
  }
  if ((engine.warnings?.length ?? 0) > 0) {
    return "warning";
  }
  return "success";
}

function providerTone(provider: ProviderRecord): "success" | "warning" | "danger" {
  if (!provider.enabled) {
    return "warning";
  }
  if (provider.apiKeyEnv && !provider.apiKeyPresent) {
    return "danger";
  }
  return (provider.warnings?.length ?? 0) > 0 ? "warning" : "success";
}

function summarizeConfig(config: ConfigSummary): string {
  if (!config.providerConfigValid || !config.cliEngineConfigValid) {
    return "Configuration needs repair before this machine is ready for live review.";
  }
  if (config.actionsRequired > 0) {
    return `${config.actionsRequired} follow-up action${config.actionsRequired === 1 ? "" : "s"} remain before setup is clean.`;
  }
  return "Provider and CLI configuration are readable and the local setup surface is stable.";
}

function copyText(text: string): Promise<void> {
  if (!navigator.clipboard?.writeText) {
    return Promise.reject(new Error("clipboard unavailable"));
  }
  return navigator.clipboard.writeText(text);
}

function App() {
  const [snapshot, setSnapshot] = useState<ControlRoomSnapshot | null>(null);
  const [activeView, setActiveView] = useState<ControlRoomView>("overview");
  const [mcpClient, setMcpClient] = useState<McpClient>("claude_desktop");
  const [providerQuery, setProviderQuery] = useState("");
  const [engineQuery, setEngineQuery] = useState("");
  const [loading, setLoading] = useState(true);
  const [message, setMessage] = useState("Loading control room...");
  const [error, setError] = useState<string | null>(null);
  const [diagnostics, setDiagnostics] = useState<unknown>(null);

  const deferredProviderQuery = useDeferredValue(providerQuery.trim().toLowerCase());
  const deferredEngineQuery = useDeferredValue(engineQuery.trim().toLowerCase());

  const currentView = VIEWS.find((view) => view.id === activeView) ?? VIEWS[0];

  useEffect(() => {
    let cancelled = false;

    const run = async () => {
      setLoading(true);
      setError(null);
      try {
        const next = await loadControlRoom(mcpClient);
        if (cancelled) {
          return;
        }
        startTransition(() => {
          setSnapshot(next);
          setDiagnostics(next.diagnostics);
        });
        setMessage(`Loaded ${runtimeLabel(next.runtimeMode)} data.`);
      } catch (caught) {
        if (!cancelled) {
          setError(caught instanceof Error ? caught.message : "Unable to load control room");
          setMessage("Control room load failed.");
        }
      } finally {
        if (!cancelled) {
          setLoading(false);
        }
      }
    };

    void run();
    return () => {
      cancelled = true;
    };
  }, [mcpClient]);

  const handleRefresh = async () => {
    setLoading(true);
    setError(null);
    try {
      const next = await loadControlRoom(mcpClient);
      startTransition(() => {
        setSnapshot(next);
        setDiagnostics(next.diagnostics);
      });
      setMessage(`Refreshed ${runtimeLabel(next.runtimeMode)} data.`);
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : "Refresh failed");
      setMessage("Refresh failed.");
    } finally {
      setLoading(false);
    }
  };

  const handleValidate = async () => {
    setLoading(true);
    setError(null);
    try {
      const next = await validateControlRoom(mcpClient);
      startTransition(() => {
        setSnapshot(next);
        setDiagnostics(next.diagnostics);
      });
      setMessage(`Config validated from ${runtimeLabel(next.runtimeMode)}.`);
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : "Validation failed");
      setMessage("Config validation failed.");
    } finally {
      setLoading(false);
    }
  };

  const handleRefreshValidations = async () => {
    setLoading(true);
    setError(null);
    try {
      const next = await refreshValidationSnapshot(mcpClient);
      startTransition(() => {
        setSnapshot(next);
        setDiagnostics(next.diagnostics);
      });
      setMessage("Validation report refreshed.");
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : "Validation refresh failed");
      setMessage("Validation refresh failed.");
    } finally {
      setLoading(false);
    }
  };

  const handleSnippetRefresh = async () => {
    if (!snapshot) {
      return;
    }
    setLoading(true);
    setError(null);
    try {
      const snippet = await generateSnippet(mcpClient);
      startTransition(() => {
        setSnapshot({ ...snapshot, mcpSnippet: snippet });
      });
      setMessage("MCP snippet refreshed.");
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : "Snippet refresh failed");
      setMessage("MCP snippet refresh failed.");
    } finally {
      setLoading(false);
    }
  };

  const handleExportDiagnostics = async () => {
    if (!snapshot) {
      return;
    }
    setLoading(true);
    setError(null);
    try {
      const exported = await exportDiagnostics(mcpClient, diagnostics ?? snapshot.diagnostics);
      startTransition(() => {
        setDiagnostics(exported);
        setActiveView("diagnostics");
      });
      setMessage("Diagnostics exported into the review panel.");
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : "Diagnostics export failed");
      setMessage("Diagnostics export failed.");
    } finally {
      setLoading(false);
    }
  };

  const handleCopySnippet = async () => {
    if (!snapshot?.mcpSnippet?.snippetJson) {
      return;
    }
    try {
      await copyText(snapshot.mcpSnippet.snippetJson);
      setMessage("MCP snippet copied.");
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : "Copy failed");
      setMessage("Unable to copy MCP snippet.");
    }
  };

  const handleCopyDiagnostics = async () => {
    if (!diagnostics) {
      return;
    }
    try {
      await copyText(JSON.stringify(diagnostics, null, 2));
      setMessage("Diagnostics copied.");
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : "Copy failed");
      setMessage("Unable to copy diagnostics.");
    }
  };

  const providerRecords = snapshot?.providers ?? [];
  const engineRecords = snapshot?.cliEngines ?? [];
  const visibleProviders = providerRecords.filter((provider) => {
    if (!deferredProviderQuery) {
      return true;
    }
    return [provider.displayName, provider.providerId, provider.kind, provider.apiKeyEnv ?? ""].join(" ").toLowerCase().includes(deferredProviderQuery);
  });
  const visibleEngines = engineRecords.filter((engine) => {
    if (!deferredEngineQuery) {
      return true;
    }
    return [engine.displayName, engine.engineId, engine.kind, engine.executable].join(" ").toLowerCase().includes(deferredEngineQuery);
  });

  const runtimeMode = snapshot?.runtimeMode ?? "tauri";
  const config = snapshot?.config;
  const diagnosticsText = diagnostics ? JSON.stringify(diagnostics, null, 2) : "No diagnostics exported yet.";

  return (
    <main className="control-room-shell" data-testid="control-room-root">
      <aside className="control-room-sidebar">
        <div className="sidebar-brand">
          <p className="sidebar-eyebrow">Cortex Partner</p>
          <h1>Control Room</h1>
          <p>
            A React-first Tauri shell for setup, config review, CLI readiness, and MCP onboarding.
          </p>
        </div>

        <nav className="sidebar-nav" data-testid="desktop-view-nav">
          {VIEWS.map((view) => (
            <button
              key={view.id}
              type="button"
              className={`sidebar-nav-button${view.id === activeView ? " is-active" : ""}`}
              data-testid={`view-${view.id}`}
              onClick={() => {
                startTransition(() => {
                  setActiveView(view.id);
                });
              }}
            >
              <span>{view.label}</span>
              <small>{view.title}</small>
            </button>
          ))}
        </nav>

        <div className="sidebar-note">
          <span className={`mode-badge mode-${runtimeMode}`} data-testid="runtime-mode-badge">{runtimeLabel(runtimeMode)}</span>
          <p>
            {runtimeMode === "tauri"
              ? "Live desktop mode through Tauri commands."
              : "Browser preview connected to the live dashboard API for Playwright and design review."}
          </p>
        </div>
      </aside>

      <section className="control-room-stage">
        <header className="hero-panel">
          <div>
            <p className="hero-eyebrow">{currentView.eyebrow}</p>
            <h2>{currentView.title}</h2>
            <p className="hero-copy">{currentView.description}</p>
          </div>
          <div className="hero-actions">
            <button type="button" data-testid="action-refresh" onClick={handleRefresh} disabled={loading}>Refresh</button>
            <button type="button" data-testid="action-validate" onClick={handleValidate} disabled={loading}>Validate Config</button>
            <button type="button" data-testid="action-refresh-validations" onClick={handleRefreshValidations} disabled={loading}>Refresh Validations</button>
            <button type="button" className="button-secondary" data-testid="action-export-diagnostics" onClick={handleExportDiagnostics} disabled={loading}>Diagnostics</button>
          </div>
        </header>

        <section className={`status-banner${error ? " is-error" : ""}`} data-testid="action-status">
          <span>{message}</span>
          {error ? <strong>{error}</strong> : null}
        </section>

        <section className="metric-strip">
          <article className={`metric-card tone-${config ? statusTone(config.providerConfigValid && config.cliEngineConfigValid, config.warnings.length + config.cliEngineWarnings.length) : "warning"}`}>
            <span>Config posture</span>
            <strong>{config ? summarizeConfig(config) : "Loading config posture..."}</strong>
          </article>
          <article className="metric-card tone-success">
            <span>Providers</span>
            <strong>{snapshot ? formatNumber(snapshot.providers.length) : "--"}</strong>
          </article>
          <article className="metric-card tone-success">
            <span>CLI engines</span>
            <strong>{snapshot ? formatNumber(snapshot.cliEngines.length) : "--"}</strong>
          </article>
          <article className={`metric-card tone-${config && config.actionsRequired > 0 ? "warning" : "success"}`}>
            <span>Actions required</span>
            <strong>{config ? formatNumber(config.actionsRequired) : "--"}</strong>
          </article>
        </section>

        {activeView === "overview" && snapshot ? (
          <div className="content-grid two-up">
            <section className="panel-card spotlight-card" data-testid="overview-spotlight">
              <div className="panel-header">
                <div>
                  <p className="panel-eyebrow">Setup posture</p>
                  <h3>Control room status</h3>
                </div>
                <span className={`tone-pill tone-${statusTone(config?.providerConfigValid ?? false, (config?.warnings.length ?? 0) + (config?.cliEngineWarnings.length ?? 0))}`}>{runtimeLabel(runtimeMode)}</span>
              </div>
              <p>{summarizeConfig(snapshot.config)}</p>
              <div className="pill-row">
                <span className="tone-pill tone-success">React shell</span>
                <span className="tone-pill tone-accent">Tauri ready</span>
                <span className="tone-pill tone-neutral">playwright previewable</span>
              </div>
            </section>

            <section className="panel-card" data-testid="overview-config-card">
              <div className="panel-header">
                <div>
                  <p className="panel-eyebrow">Configuration</p>
                  <h3>Config health</h3>
                </div>
              </div>
              <dl className="definition-grid">
                <div>
                  <dt>Provider config</dt>
                  <dd>{snapshot.config.providerConfigValid ? "valid" : "needs attention"}</dd>
                </div>
                <div>
                  <dt>CLI config</dt>
                  <dd>{snapshot.config.cliEngineConfigValid ? "valid" : "needs attention"}</dd>
                </div>
                <div>
                  <dt>Provider count</dt>
                  <dd>{formatNumber(snapshot.config.providerCount)}</dd>
                </div>
                <div>
                  <dt>CLI engine count</dt>
                  <dd>{formatNumber(snapshot.config.cliEngineCount)}</dd>
                </div>
              </dl>
            </section>

            <section className="panel-card" data-testid="overview-system-card">
              <div className="panel-header">
                <div>
                  <p className="panel-eyebrow">System</p>
                  <h3>Environment</h3>
                </div>
              </div>
              <dl className="definition-grid">
                <div>
                  <dt>App</dt>
                  <dd>{snapshot.system.appName}</dd>
                </div>
                <div>
                  <dt>Version</dt>
                  <dd>{snapshot.system.version ?? "desktop-mode"}</dd>
                </div>
                <div>
                  <dt>DB path</dt>
                  <dd>{snapshot.system.dbPath ?? "unavailable"}</dd>
                </div>
                <div>
                  <dt>Data dir</dt>
                  <dd>{snapshot.system.dataDir ?? "preview through dashboard API"}</dd>
                </div>
              </dl>
            </section>

            <section className="panel-card" data-testid="overview-flags-card">
              <div className="panel-header">
                <div>
                  <p className="panel-eyebrow">Feature flags</p>
                  <h3>Runtime policy</h3>
                </div>
              </div>
              {snapshot.system.featureFlags ? (
                <div className="pill-row">
                  {Object.entries(snapshot.system.featureFlags).map(([flag, enabled]) => (
                    <span key={flag} className={`tone-pill tone-${enabled ? "success" : "neutral"}`}>{flag.replace(/_/g, " ")}</span>
                  ))}
                </div>
              ) : (
                <p className="muted-copy">Desktop mode relies on the local Tauri command surface instead of dashboard HTTP feature flags.</p>
              )}
            </section>
          </div>
        ) : null}

        {activeView === "providers" && snapshot ? (
          <div className="content-grid">
            <section className="toolbar-card">
              <div>
                <p className="panel-eyebrow">Filter</p>
                <h3>Provider readiness</h3>
              </div>
              <input
                type="search"
                value={providerQuery}
                onChange={(event) => setProviderQuery(event.target.value)}
                placeholder="Search provider, env var, or kind"
                data-testid="providers-search"
              />
            </section>

            <div className="card-grid" data-testid="providers-grid">
              {visibleProviders.map((provider) => (
                <article key={provider.providerId} className={`panel-card provider-card tone-${providerTone(provider)}`} data-testid={`provider-card-${provider.providerId}`}>
                  <div className="panel-header">
                    <div>
                      <p className="panel-eyebrow">{provider.kind}</p>
                      <h3>{provider.displayName}</h3>
                    </div>
                    <span className={`tone-pill tone-${providerTone(provider)}`}>{provider.status.replace(/_/g, " ")}</span>
                  </div>
                  <dl className="definition-stack">
                    <div><dt>ID</dt><dd>{provider.providerId}</dd></div>
                    <div><dt>Class</dt><dd>{provider.className}</dd></div>
                    <div><dt>Models</dt><dd>{formatNumber(provider.modelCount)}</dd></div>
                    <div><dt>API env</dt><dd>{provider.apiKeyEnv ?? "none"}</dd></div>
                    <div><dt>Key present</dt><dd>{provider.apiKeyPresent ? "yes" : "no"}</dd></div>
                  </dl>
                  {provider.setupHint ? <p className="muted-copy">{provider.setupHint}</p> : null}
                  {provider.docsUrl ? <a className="text-link" href={provider.docsUrl} target="_blank" rel="noreferrer">Provider docs</a> : null}
                  {provider.warnings.length > 0 ? (
                    <ul className="warning-list">
                      {provider.warnings.map((warning) => <li key={warning}>{warning}</li>)}
                    </ul>
                  ) : null}
                </article>
              ))}
            </div>
          </div>
        ) : null}

        {activeView === "engines" && snapshot ? (
          <div className="content-grid">
            <section className="toolbar-card">
              <div>
                <p className="panel-eyebrow">Filter</p>
                <h3>CLI engine posture</h3>
              </div>
              <input
                type="search"
                value={engineQuery}
                onChange={(event) => setEngineQuery(event.target.value)}
                placeholder="Search engine, executable, or kind"
                data-testid="engines-search"
              />
            </section>

            <div className="card-grid" data-testid="engines-grid">
              {visibleEngines.map((engine) => (
                <article key={engine.engineId} className={`panel-card engine-card tone-${engineTone(engine)}`} data-testid={`engine-card-${engine.engineId}`}>
                  <div className="panel-header">
                    <div>
                      <p className="panel-eyebrow">{engine.kind}</p>
                      <h3>{engine.displayName}</h3>
                    </div>
                    <span className={`tone-pill tone-${engineTone(engine)}`}>{engine.status.replace(/_/g, " ")}</span>
                  </div>
                  <dl className="definition-stack">
                    <div><dt>Executable</dt><dd>{engine.executable}</dd></div>
                    <div><dt>Enabled</dt><dd>{engine.enabled ? "yes" : "no"}</dd></div>
                    <div><dt>Mutation guard</dt><dd>{engine.mutationGuard ? "on" : "off"}</dd></div>
                    <div><dt>Validation level</dt><dd>{engine.validation?.validationLevel ?? "not run"}</dd></div>
                    <div><dt>Probe status</dt><dd>{engine.validation?.probeStatus ?? "not run"}</dd></div>
                    <div><dt>Prompt check</dt><dd>{engine.validation?.promptStatus ?? "not run"}</dd></div>
                  </dl>
                  {engine.setupHint ? <p className="muted-copy">{engine.setupHint}</p> : null}
                  {engine.probeCommand ? <code className="inline-command">{engine.probeCommand}</code> : null}
                  {engine.warnings.length > 0 ? (
                    <ul className="warning-list">
                      {engine.warnings.map((warning) => <li key={warning}>{warning}</li>)}
                    </ul>
                  ) : null}
                </article>
              ))}
            </div>
          </div>
        ) : null}

        {activeView === "mcp" && snapshot ? (
          <div className="content-grid two-up">
            <section className="panel-card" data-testid="mcp-snippet-card">
              <div className="panel-header">
                <div>
                  <p className="panel-eyebrow">Client config</p>
                  <h3>MCP snippet</h3>
                </div>
                <select value={mcpClient} onChange={(event) => setMcpClient(event.target.value as McpClient)} data-testid="mcp-client-select">
                  <option value="claude_desktop">Claude Desktop</option>
                  <option value="generic_stdio">Generic stdio</option>
                </select>
              </div>
              <div className="button-row">
                <button type="button" onClick={handleSnippetRefresh} disabled={loading}>Refresh snippet</button>
                <button type="button" className="button-secondary" onClick={handleCopySnippet} disabled={!snapshot.mcpSnippet}>Copy snippet</button>
              </div>
              {snapshot.mcpSnippet?.note ? <p className="muted-copy">{snapshot.mcpSnippet.note}</p> : null}
              <pre className="json-block" data-testid="mcp-snippet">{snapshot.mcpSnippet?.snippetJson ?? "No snippet available."}</pre>
            </section>

            <section className="panel-card" data-testid="mcp-resources-card">
              <div className="panel-header">
                <div>
                  <p className="panel-eyebrow">Resources</p>
                  <h3>MCP surface</h3>
                </div>
              </div>
              {snapshot.mcpResources.length > 0 ? (
                <ul className="warning-list">
                  {snapshot.mcpResources.map((resource) => <li key={resource}>{resource}</li>)}
                </ul>
              ) : (
                <p className="muted-copy">Browser preview does not enumerate MCP resources. Open the Tauri desktop shell for the local resource list.</p>
              )}
            </section>
          </div>
        ) : null}

        {activeView === "diagnostics" && snapshot ? (
          <div className="content-grid two-up">
            <section className="panel-card" data-testid="diagnostics-paths-card">
              <div className="panel-header">
                <div>
                  <p className="panel-eyebrow">Paths and binaries</p>
                  <h3>System evidence</h3>
                </div>
              </div>
              <dl className="definition-stack">
                <div><dt>DB path</dt><dd>{snapshot.system.dbPath ?? "unavailable"}</dd></div>
                <div><dt>Provider config</dt><dd>{snapshot.system.providerConfigPath ?? "preview via dashboard API"}</dd></div>
                <div><dt>CLI config</dt><dd>{snapshot.system.cliEngineConfigPath ?? "preview via dashboard API"}</dd></div>
                <div><dt>Cortex binary</dt><dd>{snapshot.system.cortexBinaryPath ?? "resolved by runtime"}</dd></div>
                <div><dt>MCP launcher</dt><dd>{snapshot.system.cortexMcpBinaryPath ?? snapshot.mcpSnippet?.commandPath ?? "./scripts/run-cortex-mcp.sh"}</dd></div>
              </dl>
            </section>

            <section className="panel-card" data-testid="diagnostics-json-card">
              <div className="panel-header">
                <div>
                  <p className="panel-eyebrow">Diagnostic payload</p>
                  <h3>Export view</h3>
                </div>
                <button type="button" className="button-secondary" onClick={handleCopyDiagnostics}>Copy JSON</button>
              </div>
              <pre className="json-block" data-testid="diagnostics-json">{diagnosticsText}</pre>
            </section>
          </div>
        ) : null}
      </section>
    </main>
  );
}

export default App;