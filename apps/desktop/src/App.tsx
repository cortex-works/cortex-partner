import { startTransition, useDeferredValue, useEffect, useState } from "react";

import {
  deleteDynamicToolDefinition,
  deleteProviderDefinition,
  deleteProviderApiKey,
  exportDiagnostics,
  generateSnippet,
  loadControlRoom,
  refreshValidationSnapshot,
  runtimeLabel,
  setMcpResourceEnabled,
  setCliEngineEnabled,
  setDynamicToolEnabled,
  setProviderEnabled,
  setProviderApiKey,
  setProviderAutoModel,
  setProviderSelectedModel,
  upsertDynamicToolDefinition,
  upsertProviderDefinition,
  validateControlRoom,
} from "./api";
import type {
  CliEngineRecord,
  ConfigSummary,
  ControlRoomSnapshot,
  ControlRoomView,
  DynamicToolDefinitionDraft,
  DynamicToolRecord,
  EngineValidation,
  McpClient,
  ProviderDefinitionDraft,
  ProviderRecord,
} from "./types";

type SurfaceTone = "success" | "warning" | "danger" | "neutral" | "accent";

const CUSTOM_PROVIDER_CLASS_OPTIONS = [
  { value: "free_cloud", label: "Free cloud" },
  { value: "cheap_cloud", label: "Cheap cloud" },
  { value: "premium", label: "Premium cloud" },
  { value: "local", label: "Local" },
];

function emptyProviderDraft(): ProviderDefinitionDraft {
  return {
    providerId: "",
    displayName: "",
    baseUrl: "",
    apiKeyEnv: "",
    modelIds: [],
    className: "premium",
    supportsTools: true,
  };
}

function normalizeProviderClassValue(value?: string | null): string {
  const normalized = (value ?? "").replace(/[^a-z]/gi, "").toLowerCase();
  switch (normalized) {
    case "freecloud":
      return "free_cloud";
    case "cheapcloud":
      return "cheap_cloud";
    case "local":
      return "local";
    case "cli":
      return "local";
    default:
      return "premium";
  }
}

function providerDraftFromRecord(provider: ProviderRecord): ProviderDefinitionDraft {
  return {
    providerId: provider.providerId,
    displayName: provider.displayName,
    baseUrl: provider.baseUrl ?? "",
    apiKeyEnv: provider.apiKeyEnv ?? "",
    modelIds: provider.models.map((model) => model.modelId),
    className: normalizeProviderClassValue(provider.className),
    supportsTools: provider.models.some((model) => model.supportsTools),
  };
}

function emptyToolDraft(): DynamicToolDefinitionDraft {
  return {
    toolId: "",
    displayName: "",
    description: "",
    category: "custom_readonly",
    delegateToolId: "project.files.read",
    enabledByDefault: true,
  };
}

function toolDraftFromRecord(tool: DynamicToolRecord): DynamicToolDefinitionDraft {
  return {
    toolId: tool.toolId,
    displayName: tool.displayName,
    description: tool.description,
    category: tool.category,
    delegateToolId: tool.delegateToolId,
    enabledByDefault: tool.enabledByDefault,
  };
}

const VIEWS: Array<{
  id: ControlRoomView;
  group: "environment" | "access";
  icon: string;
  label: string;
  navNote: string;
  eyebrow: string;
  title: string;
  description: string;
}> = [
  {
    id: "overview",
    group: "environment",
    icon: "O",
    label: "Overview",
    navNote: "Machine status and next actions",
    eyebrow: "Mission",
    title: "Workspace overview and operator posture",
    description: "See the current machine state, action queue, runtime posture, and validation evidence without digging through stacked prototype panels.",
  },
  {
    id: "providers",
    group: "environment",
    icon: "P",
    label: "Providers",
    navNote: "Keys, models, docs, and readiness",
    eyebrow: "Config",
    title: "Provider secrets, routing, and readiness management",
    description: "Manage encrypted API keys, enablement, model routing, and provider setup from one operator workspace instead of juggling env files.",
  },
  {
    id: "engines",
    group: "environment",
    icon: "C",
    label: "CLI Engines",
    navNote: "Executables, probes, and validation",
    eyebrow: "Execution",
    title: "Executable availability, validation signals, and guard posture",
    description: "Manage engine availability, probe signals, and validation hooks from a denser control surface built for day-to-day ops.",
  },
  {
    id: "tools",
    group: "environment",
    icon: "T",
    label: "Tools",
    navNote: "Dynamic tool exposure and safety",
    eyebrow: "Automation",
    title: "Dynamic tool exposure, safety classes, and MCP visibility",
    description: "Manage which dynamic tools are enabled and exposed to MCP from a page built for operational control instead of buried toggles.",
  },
  {
    id: "mcp",
    group: "access",
    icon: "M",
    label: "MCP",
    navNote: "Snippets, launcher path, resources",
    eyebrow: "Desktop handoff",
    title: "MCP launcher snippet and resource surface",
    description: "Manage launcher snippets and MCP resource exposure from a dedicated management page instead of scattered status cards.",
  },
  {
    id: "diagnostics",
    group: "access",
    icon: "D",
    label: "Diagnostics",
    navNote: "Paths, warnings, and exported payloads",
    eyebrow: "Evidence",
    title: "Paths, warnings, and exported diagnostic payloads",
    description: "Use a dedicated evidence panel for system paths, warning counts, and exportable JSON instead of burying them below the setup UI.",
  },
];

const VIEW_GROUPS: Array<{ id: "environment" | "access"; label: string }> = [
  { id: "environment", label: "Environment" },
  { id: "access", label: "Access & Evidence" },
];

function formatNumber(value: number): string {
  return new Intl.NumberFormat().format(value);
}

function tokenizeLabel(value: string): string[] {
  return value
    .replace(/openaicompatible/gi, "openai compatible")
    .replace(/localollama/gi, "local ollama")
    .replace(/([a-z0-9])([A-Z])/g, "$1 $2")
    .replace(/[_-]+/g, " ")
    .trim()
    .split(/\s+/)
    .filter(Boolean);
}

function formatHumanLabel(value: string, style: "title" | "lower" = "lower"): string {
  const dictionary = new Map([
    ["api", "API"],
    ["cli", "CLI"],
    ["db", "DB"],
    ["id", "ID"],
    ["json", "JSON"],
    ["mcp", "MCP"],
    ["openai", "OpenAI"],
    ["os", "OS"],
    ["ui", "UI"],
    ["ux", "UX"],
  ]);

  return tokenizeLabel(value)
    .map((token) => {
      const lower = token.toLowerCase();
      const special = dictionary.get(lower);

      if (special) {
        return special;
      }

      return style === "title"
        ? `${lower.slice(0, 1).toUpperCase()}${lower.slice(1)}`
        : lower;
    })
    .join(" ");
}

function formatStatusText(value: string): string {
  return formatHumanLabel(value, "lower");
}

function formatEntityText(value: string): string {
  return formatHumanLabel(value, "title");
}

function statusTone(valid: boolean, warnings: number): SurfaceTone {
  if (!valid) {
    return "danger";
  }
  return warnings > 0 ? "warning" : "success";
}

function engineTone(engine: CliEngineRecord): SurfaceTone {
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

function providerTone(provider: ProviderRecord): SurfaceTone {
  if (!provider.enabled) {
    return "warning";
  }
  if (provider.apiKeyEnv && !provider.apiKeyPresent) {
    return "danger";
  }
  return (provider.warnings?.length ?? 0) > 0 ? "warning" : "success";
}

function toolTone(tool: DynamicToolRecord): SurfaceTone {
  if (!tool.enabled) {
    return "warning";
  }
  if (tool.safetyLevel !== "readonly") {
    return "accent";
  }
  return tool.mcpExposed ? "success" : "neutral";
}

function toolIssueCount(tool: DynamicToolRecord): number {
  return tool.enabled ? 0 : 1;
}

function validationTone(validation: EngineValidation): SurfaceTone {
  if (!validation.executableAvailable) {
    return "danger";
  }

  const probe = validation.probeStatus.toLowerCase();
  const prompt = validation.promptStatus.toLowerCase();

  if (probe.includes("fail") || probe.includes("error") || prompt.includes("fail") || prompt.includes("error")) {
    return "danger";
  }

  if (probe.includes("pass") && prompt.includes("pass")) {
    return "success";
  }

  return "warning";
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

function formatUptime(seconds?: number): string {
  if (seconds == null) {
    return "Not reported";
  }
  if (seconds < 60) {
    return `${seconds}s`;
  }

  const minutes = Math.floor(seconds / 60);
  const hours = Math.floor(minutes / 60);
  const remainingMinutes = minutes % 60;

  if (hours > 0) {
    return `${hours}h ${remainingMinutes}m`;
  }

  return `${minutes}m`;
}

function formatRuntimeContext(snapshot: ControlRoomSnapshot): string {
  if (snapshot.runtimeMode === "browser-preview") {
    return "Dashboard proxy";
  }

  const label = [snapshot.system.os, snapshot.system.arch].filter(Boolean).join(" / ");
  return label || "Local runtime";
}

function providerIssueCount(provider: ProviderRecord): number {
  return provider.warnings.length + (provider.enabled && !!provider.apiKeyEnv && !provider.apiKeyPresent ? 1 : 0);
}

function engineIssueCount(engine: CliEngineRecord): number {
  return engine.warnings.length + (engine.enabled && engine.validation?.executableAvailable === false ? 1 : 0);
}

function collectActionQueue(snapshot: ControlRoomSnapshot): string[] {
  const queue = [
    ...snapshot.providers.flatMap((provider) => (
      provider.enabled && provider.apiKeyEnv && !provider.apiKeyPresent
        ? [`Set ${provider.apiKeyEnv} for ${provider.displayName}.`]
        : []
    )),
    ...snapshot.cliEngines.flatMap((engine) => (
      engine.enabled && engine.validation?.executableAvailable === false
        ? [`Expose ${engine.executable} for ${engine.displayName}.`]
        : []
    )),
  ];

  return [...new Set(queue)].slice(0, 6);
}

function collectGuardrailNotes(snapshot: ControlRoomSnapshot): string[] {
  const notes = [
    ...snapshot.config.warnings,
    ...snapshot.config.cliEngineWarnings,
    ...snapshot.providers.flatMap((provider) => provider.warnings.map((warning) => `${provider.displayName}: ${warning}`)),
    ...snapshot.cliEngines.flatMap((engine) => engine.warnings.map((warning) => `${engine.displayName}: ${warning}`)),
  ];

  return [...new Set(notes)].slice(0, 6);
}

function viewFromHash(): ControlRoomView {
  const hash = window.location.hash.replace(/^#/, "");
  const candidate = hash as ControlRoomView;
  return VIEWS.some((view) => view.id === candidate) ? candidate : "overview";
}

function App() {
  const [snapshot, setSnapshot] = useState<ControlRoomSnapshot | null>(null);
  const [activeView, setActiveView] = useState<ControlRoomView>(() => viewFromHash());
  const [mcpClient, setMcpClient] = useState<McpClient>("claude_desktop");
  const [selectedProviderId, setSelectedProviderId] = useState<string | null>(null);
  const [selectedEngineId, setSelectedEngineId] = useState<string | null>(null);
  const [selectedToolId, setSelectedToolId] = useState<string | null>(null);
  const [providerApiKeyInput, setProviderApiKeyInput] = useState("");
  const [providerDraft, setProviderDraft] = useState<ProviderDefinitionDraft>(() => emptyProviderDraft());
  const [toolDraft, setToolDraft] = useState<DynamicToolDefinitionDraft>(() => emptyToolDraft());
  const [providerQuery, setProviderQuery] = useState("");
  const [engineQuery, setEngineQuery] = useState("");
  const [loading, setLoading] = useState(true);
  const [message, setMessage] = useState("Loading control room...");
  const [error, setError] = useState<string | null>(null);
  const [diagnostics, setDiagnostics] = useState<unknown>(null);

  const deferredProviderQuery = useDeferredValue(providerQuery.trim().toLowerCase());
  const deferredEngineQuery = useDeferredValue(engineQuery.trim().toLowerCase());

  const currentView = VIEWS.find((view) => view.id === activeView) ?? VIEWS[0];

  const navigateToView = (viewId: ControlRoomView) => {
    window.location.hash = viewId;
  };

  useEffect(() => {
    const syncView = () => setActiveView(viewFromHash());
    syncView();
    window.addEventListener("hashchange", syncView);
    return () => window.removeEventListener("hashchange", syncView);
  }, []);

  useEffect(() => {
    if (window.location.hash.replace(/^#/, "") !== activeView) {
      window.history.replaceState(null, "", `#${activeView}`);
    }
  }, [activeView]);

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
        navigateToView("diagnostics");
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

  const handleProviderModelSelection = async (providerId: string, modelId: string | null) => {
    setLoading(true);
    setError(null);
    try {
      await setProviderSelectedModel(providerId, modelId);
      const next = await loadControlRoom(mcpClient);
      startTransition(() => {
        setSnapshot(next);
        setDiagnostics(next.diagnostics);
      });
      setMessage(modelId ? `Updated provider model for ${providerId}.` : `Cleared provider model for ${providerId}.`);
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : "Provider model update failed");
      setMessage("Provider model update failed.");
    } finally {
      setLoading(false);
    }
  };

  const handleProviderAutoMode = async (providerId: string, enabled: boolean) => {
    setLoading(true);
    setError(null);
    try {
      await setProviderAutoModel(providerId, enabled);
      const next = await loadControlRoom(mcpClient);
      startTransition(() => {
        setSnapshot(next);
        setDiagnostics(next.diagnostics);
      });
      setMessage(`Auto model ${enabled ? "enabled" : "disabled"} for ${providerId}.`);
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : "Provider auto mode update failed");
      setMessage("Provider auto mode update failed.");
    } finally {
      setLoading(false);
    }
  };

  const handleProviderEnabled = async (providerId: string, enabled: boolean) => {
    setLoading(true);
    setError(null);
    try {
      await setProviderEnabled(providerId, enabled);
      const next = await loadControlRoom(mcpClient);
      startTransition(() => {
        setSnapshot(next);
        setDiagnostics(next.diagnostics);
      });
      setMessage(`Provider ${enabled ? "enabled" : "disabled"}: ${providerId}.`);
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : "Provider enablement update failed");
      setMessage("Provider enablement update failed.");
    } finally {
      setLoading(false);
    }
  };

  const handleProviderDraftReset = () => {
    setProviderDraft(emptyProviderDraft());
  };

  const handleProviderDefinitionSave = async () => {
    const providerId = providerDraft.providerId.trim();
    const displayName = providerDraft.displayName.trim();
    const baseUrl = providerDraft.baseUrl.trim();
    const apiKeyEnv = providerDraft.apiKeyEnv.trim();
    const modelIds = providerDraft.modelIds
      .map((modelId) => modelId.trim())
      .filter((modelId) => modelId.length > 0);

    if (!providerId || !displayName || !baseUrl || !apiKeyEnv || modelIds.length === 0) {
      setError("Fill provider id, display name, base URL, API env, and at least one model before saving.");
      setMessage("Provider definition save failed.");
      return;
    }

    setLoading(true);
    setError(null);
    try {
      await upsertProviderDefinition({
        providerId,
        displayName,
        baseUrl,
        apiKeyEnv,
        modelIds,
        className: providerDraft.className,
        supportsTools: providerDraft.supportsTools,
      });
      const next = await loadControlRoom(mcpClient);
      startTransition(() => {
        setSnapshot(next);
        setDiagnostics(next.diagnostics);
      });
      setSelectedProviderId(providerId);
      setMessage(`Saved provider definition for ${providerId}.`);
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : "Provider definition save failed");
      setMessage("Provider definition save failed.");
    } finally {
      setLoading(false);
    }
  };

  const handleProviderDefinitionDelete = async (providerId: string) => {
    setLoading(true);
    setError(null);
    try {
      await deleteProviderDefinition(providerId);
      const next = await loadControlRoom(mcpClient);
      startTransition(() => {
        setSnapshot(next);
        setDiagnostics(next.diagnostics);
      });
      setProviderDraft(emptyProviderDraft());
      setMessage(`Deleted provider definition for ${providerId}.`);
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : "Provider definition delete failed");
      setMessage("Provider definition delete failed.");
    } finally {
      setLoading(false);
    }
  };

  const handleProviderApiKeySave = async (providerId: string) => {
    if (!providerApiKeyInput.trim()) {
      setMessage("Enter an API key value before saving.");
      return;
    }

    setLoading(true);
    setError(null);
    try {
      await setProviderApiKey(providerId, providerApiKeyInput.trim());
      const next = await loadControlRoom(mcpClient);
      startTransition(() => {
        setSnapshot(next);
        setDiagnostics(next.diagnostics);
      });
      setProviderApiKeyInput("");
      setMessage(`Stored encrypted API key for ${providerId}.`);
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : "Provider key save failed");
      setMessage("Provider key save failed.");
    } finally {
      setLoading(false);
    }
  };

  const handleProviderApiKeyDelete = async (providerId: string) => {
    setLoading(true);
    setError(null);
    try {
      await deleteProviderApiKey(providerId);
      const next = await loadControlRoom(mcpClient);
      startTransition(() => {
        setSnapshot(next);
        setDiagnostics(next.diagnostics);
      });
      setProviderApiKeyInput("");
      setMessage(`Deleted stored API key for ${providerId}.`);
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : "Provider key delete failed");
      setMessage("Provider key delete failed.");
    } finally {
      setLoading(false);
    }
  };

  const handleMcpResourceToggle = async (resourceUri: string, enabled: boolean) => {
    setLoading(true);
    setError(null);
    try {
      await setMcpResourceEnabled(resourceUri, enabled);
      const next = await loadControlRoom(mcpClient);
      startTransition(() => {
        setSnapshot(next);
        setDiagnostics(next.diagnostics);
      });
      setMessage(`MCP resource ${enabled ? "enabled" : "disabled"}: ${resourceUri}`);
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : "MCP resource update failed");
      setMessage("MCP resource update failed.");
    } finally {
      setLoading(false);
    }
  };

  const handleCliEngineEnabled = async (engineId: string, enabled: boolean) => {
    setLoading(true);
    setError(null);
    try {
      await setCliEngineEnabled(engineId, enabled);
      const next = await loadControlRoom(mcpClient);
      startTransition(() => {
        setSnapshot(next);
        setDiagnostics(next.diagnostics);
      });
      setMessage(`CLI engine ${enabled ? "enabled" : "disabled"}: ${engineId}.`);
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : "CLI engine enablement update failed");
      setMessage("CLI engine enablement update failed.");
    } finally {
      setLoading(false);
    }
  };

  const handleDynamicToolEnabled = async (toolId: string, enabled: boolean) => {
    setLoading(true);
    setError(null);
    try {
      await setDynamicToolEnabled(toolId, enabled);
      const next = await loadControlRoom(mcpClient);
      startTransition(() => {
        setSnapshot(next);
        setDiagnostics(next.diagnostics);
      });
      setMessage(`Dynamic tool ${enabled ? "enabled" : "disabled"}: ${toolId}.`);
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : "Dynamic tool update failed");
      setMessage("Dynamic tool update failed.");
    } finally {
      setLoading(false);
    }
  };

  const handleToolDraftReset = () => {
    setToolDraft(emptyToolDraft());
    setMessage("Reset dynamic tool definition form.");
  };

  const handleToolDefinitionSave = async () => {
    if (!toolDraft.toolId.trim()) {
      setMessage("Enter a tool ID before saving.");
      return;
    }
    if (!toolDraft.delegateToolId.trim()) {
      setMessage("Choose a delegate handler before saving.");
      return;
    }

    setLoading(true);
    setError(null);
    try {
      await upsertDynamicToolDefinition({
        ...toolDraft,
        toolId: toolDraft.toolId.trim(),
        displayName: toolDraft.displayName.trim(),
        description: toolDraft.description.trim(),
        category: toolDraft.category.trim(),
      });
      const next = await loadControlRoom(mcpClient);
      startTransition(() => {
        setSnapshot(next);
        setDiagnostics(next.diagnostics);
        setSelectedToolId(toolDraft.toolId.trim());
      });
      setMessage(`Saved dynamic tool definition for ${toolDraft.toolId.trim()}.`);
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : "Dynamic tool definition save failed");
      setMessage("Dynamic tool definition save failed.");
    } finally {
      setLoading(false);
    }
  };

  const handleToolDefinitionDelete = async (toolId: string) => {
    if (!toolId.trim()) {
      setMessage("Select a custom tool before deleting.");
      return;
    }

    setLoading(true);
    setError(null);
    try {
      await deleteDynamicToolDefinition(toolId);
      const next = await loadControlRoom(mcpClient);
      startTransition(() => {
        setSnapshot(next);
        setDiagnostics(next.diagnostics);
      });
      setToolDraft(emptyToolDraft());
      setMessage(`Deleted dynamic tool definition for ${toolId}.`);
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : "Dynamic tool definition delete failed");
      setMessage("Dynamic tool definition delete failed.");
    } finally {
      setLoading(false);
    }
  };

  const providerRecords = snapshot?.providers ?? [];
  const engineRecords = snapshot?.cliEngines ?? [];
  const toolRecords = snapshot?.dynamicTools ?? [];
  const builtinToolOptions = toolRecords.filter((tool) => tool.managementOrigin === "builtin");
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

  useEffect(() => {
    if (!visibleProviders.length) {
      if (selectedProviderId !== null) {
        setSelectedProviderId(null);
      }
      return;
    }

    if (!visibleProviders.some((provider) => provider.providerId === selectedProviderId)) {
      setSelectedProviderId(visibleProviders[0].providerId);
    }
  }, [selectedProviderId, visibleProviders]);

  useEffect(() => {
    if (!visibleEngines.length) {
      if (selectedEngineId !== null) {
        setSelectedEngineId(null);
      }
      return;
    }

    if (!visibleEngines.some((engine) => engine.engineId === selectedEngineId)) {
      setSelectedEngineId(visibleEngines[0].engineId);
    }
  }, [selectedEngineId, visibleEngines]);

  useEffect(() => {
    if (!toolRecords.length) {
      if (selectedToolId !== null) {
        setSelectedToolId(null);
      }
      return;
    }

    if (!toolRecords.some((tool) => tool.toolId === selectedToolId)) {
      setSelectedToolId(toolRecords[0].toolId);
    }
  }, [selectedToolId, toolRecords]);

  useEffect(() => {
    setProviderApiKeyInput("");
  }, [selectedProviderId]);

  const runtimeMode = snapshot?.runtimeMode ?? "tauri";
  const config = snapshot?.config;
  const summaryTone = config ? statusTone(config.providerConfigValid && config.cliEngineConfigValid, config.warnings.length + config.cliEngineWarnings.length) : "warning";
  const selectedProvider = visibleProviders.find((provider) => provider.providerId === selectedProviderId) ?? null;
  const selectedEngine = visibleEngines.find((engine) => engine.engineId === selectedEngineId) ?? null;
  const selectedTool = toolRecords.find((tool) => tool.toolId === selectedToolId) ?? null;
  const isEditingCustomProvider = selectedProvider?.managementOrigin === "custom_db"
    && providerDraft.providerId === selectedProvider.providerId;
  const isEditingCustomTool = selectedTool?.managementOrigin === "custom_db"
    && toolDraft.toolId === selectedTool.toolId;
  const providerDraftModelText = providerDraft.modelIds.join("\n");
  const enabledProviderCount = providerRecords.filter((provider) => provider.enabled).length;
  const enabledEngineCount = engineRecords.filter((engine) => engine.enabled).length;
  const enabledToolCount = toolRecords.filter((tool) => tool.enabled).length;
  const providerWarningCount = providerRecords.reduce((total, provider) => total + provider.warnings.length, 0);
  const engineWarningCount = engineRecords.reduce((total, engine) => total + engine.warnings.length, 0);
  const missingProviderKeyCount = providerRecords.filter((provider) => provider.enabled && !!provider.apiKeyEnv && !provider.apiKeyPresent).length;
  const missingExecutableCount = engineRecords.filter((engine) => engine.enabled && engine.validation?.executableAvailable === false).length;
  const latestValidations = snapshot?.validations.slice(0, 4) ?? [];
  const featureFlagEntries = snapshot?.system.featureFlags ? Object.entries(snapshot.system.featureFlags) : [];
  const actionQueue = snapshot ? collectActionQueue(snapshot) : [];
  const guardrailNotes = snapshot ? collectGuardrailNotes(snapshot) : [];
  const platformLabel = snapshot ? formatRuntimeContext(snapshot) : "";
  const diagnosticsText = diagnostics ? JSON.stringify(diagnostics, null, 2) : "No diagnostics exported yet.";

  useEffect(() => {
    if (selectedProvider?.managementOrigin === "custom_db") {
      setProviderDraft(providerDraftFromRecord(selectedProvider));
    }
  }, [selectedProvider]);

  useEffect(() => {
    if (selectedTool?.managementOrigin === "custom_db") {
      setToolDraft(toolDraftFromRecord(selectedTool));
    }
  }, [selectedTool]);

  const renderOverviewMain = () => {
    if (!snapshot || !config) {
      return null;
    }

    return (
      <>
        <section className={`panel-card feature-hero tone-${summaryTone}`} data-testid="overview-spotlight">
          <div className="panel-header">
            <div>
              <p className="panel-eyebrow">Local workspace</p>
              <h3>Operator-ready shell</h3>
            </div>
            <span className={`tone-pill tone-${summaryTone}`}>{config.actionsRequired === 0 ? "clean posture" : `${formatNumber(config.actionsRequired)} pending`}</span>
          </div>
          <div className="feature-hero-grid">
            <div>
              <p className="hero-copy">{summarizeConfig(config)}</p>
              <div className="pill-row">
                <span className={`tone-pill tone-${config.providerConfigValid ? "success" : "danger"}`}>provider config {config.providerConfigValid ? "valid" : "repair"}</span>
                <span className={`tone-pill tone-${config.cliEngineConfigValid ? "success" : "danger"}`}>CLI config {config.cliEngineConfigValid ? "valid" : "repair"}</span>
                <span className={`tone-pill tone-${missingProviderKeyCount > 0 ? "warning" : "success"}`}>{missingProviderKeyCount > 0 ? `${missingProviderKeyCount} key gaps` : "keys present"}</span>
                <span className={`tone-pill tone-${missingExecutableCount > 0 ? "warning" : "success"}`}>{missingExecutableCount > 0 ? `${missingExecutableCount} missing executables` : "CLI probes ready"}</span>
              </div>
            </div>
            <div className="feature-summary-grid">
              <article className="mini-stat-card">
                <span>Runtime</span>
                <strong>{runtimeLabel(runtimeMode)}</strong>
                <small>{platformLabel || "Local runtime"}</small>
              </article>
              <article className="mini-stat-card">
                <span>Session</span>
                <strong>{formatUptime(snapshot.system.uptimeSeconds)}</strong>
                <small>{snapshot.system.version ?? "desktop-mode"}</small>
              </article>
            </div>
          </div>
        </section>

        <div className="workspace-columns">
          <section className="panel-card" data-testid="overview-action-queue">
            <div className="panel-header">
              <div>
                <p className="panel-eyebrow">Action queue</p>
                <h3>What needs attention next</h3>
              </div>
              <span className={`tone-pill tone-${actionQueue.length > 0 ? "warning" : "success"}`}>{actionQueue.length > 0 ? `${actionQueue.length} queued` : "clear"}</span>
            </div>
            {actionQueue.length > 0 ? (
              <ul className="action-list">
                {actionQueue.map((item) => (
                  <li key={item}>{item}</li>
                ))}
              </ul>
            ) : (
              <p className="muted-copy">No immediate configuration or validation warnings are blocking this workspace.</p>
            )}
          </section>

          <section className="panel-card" data-testid="overview-secondary-panel">
            <div className="panel-header">
              <div>
                <p className="panel-eyebrow">{latestValidations.length > 0 ? "Validation activity" : "Guardrail notes"}</p>
                <h3>{latestValidations.length > 0 ? "Latest engine checks" : "Default-disabled and policy reminders"}</h3>
              </div>
              <span className={`tone-pill tone-${latestValidations.length > 0 ? "accent" : guardrailNotes.length > 0 ? "warning" : "neutral"}`}>
                {latestValidations.length > 0 ? `${formatNumber(snapshot.validations.length)} total` : guardrailNotes.length > 0 ? `${guardrailNotes.length} notes` : "none"}
              </span>
            </div>
            {latestValidations.length > 0 ? (
              <div className="stack-list">
                {latestValidations.map((validation) => (
                  <div key={validation.validationId} className="stack-item">
                    <div>
                      <strong>{validation.engineId}</strong>
                      <p className="muted-copy">
                        {validation.validationLevel} · probe {formatStatusText(validation.probeStatus)} · prompt {formatStatusText(validation.promptStatus)}
                      </p>
                    </div>
                    <span className={`tone-pill tone-${validationTone(validation)}`}>
                      {validation.executableAvailable ? `${validation.latencyMs} ms` : "missing executable"}
                    </span>
                  </div>
                ))}
              </div>
            ) : guardrailNotes.length > 0 ? (
              <ul className="warning-list">
                {guardrailNotes.map((note) => (
                  <li key={note}>{note}</li>
                ))}
              </ul>
            ) : (
              <p className="muted-copy">No validation history or guardrail notes are active for this workspace.</p>
            )}
          </section>
        </div>

        <div className="workspace-columns">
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
                <dd>{config.providerConfigValid ? "valid" : "needs attention"}</dd>
              </div>
              <div>
                <dt>CLI config</dt>
                <dd>{config.cliEngineConfigValid ? "valid" : "needs attention"}</dd>
              </div>
              <div>
                <dt>Provider count</dt>
                <dd>{formatNumber(config.providerCount)}</dd>
              </div>
              <div>
                <dt>CLI engine count</dt>
                <dd>{formatNumber(config.cliEngineCount)}</dd>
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
        </div>

        <section className="panel-card" data-testid="overview-flags-card">
          <div className="panel-header">
            <div>
              <p className="panel-eyebrow">Runtime policy</p>
              <h3>Feature switches and safety boundary</h3>
            </div>
          </div>
          <div className="stack-list">
            <div className="inspector-note">
              <strong>Read-first boundary</strong>
              <p className="muted-copy">Real providers remain env-gated and repository write execution stays disabled. This shell is for setup review, validation, and handoff.</p>
            </div>
            {featureFlagEntries.length > 0 ? (
              <div className="pill-row">
                {featureFlagEntries.map(([flag, enabled]) => (
                  <span key={flag} className={`tone-pill tone-${enabled ? "success" : "neutral"}`}>{flag.replace(/_/g, " ")}</span>
                ))}
              </div>
            ) : (
              <p className="muted-copy">Desktop mode relies on local Tauri commands instead of dashboard HTTP feature flag snapshots.</p>
            )}
          </div>
        </section>
      </>
    );
  };

  const renderProvidersMain = () => (
    <>
      <section className="toolbar-card">
        <div>
          <p className="panel-eyebrow">Provider directory</p>
          <h3>Search and compare providers</h3>
          <p className="muted-copy">Pick a provider to manage encrypted keys, availability, model routing, and setup guidance from the editor column.</p>
        </div>
        <input
          type="search"
          value={providerQuery}
          onChange={(event) => setProviderQuery(event.target.value)}
          placeholder="Search provider, key source, or kind"
          data-testid="providers-search"
        />
      </section>

      <section className="panel-card" data-testid="provider-definition-card">
        <div className="panel-header">
          <div>
            <p className="panel-eyebrow">Provider management</p>
            <h3>{isEditingCustomProvider ? `Edit ${selectedProvider?.displayName}` : "Add custom provider"}</h3>
          </div>
          <span className={`tone-pill tone-${isEditingCustomProvider ? "accent" : "neutral"}`}>
            {isEditingCustomProvider ? "db managed" : "new definition"}
          </span>
        </div>
        <div className="workspace-columns compact-columns">
          <div className="inspector-form">
            <label className="control-field">
              <span className="field-label">Provider ID</span>
              <input
                type="text"
                value={providerDraft.providerId}
                onChange={(event) => setProviderDraft((current) => ({ ...current, providerId: event.target.value }))}
                placeholder="openrouter_custom"
                disabled={loading || isEditingCustomProvider}
                data-testid="provider-definition-id"
              />
            </label>
            <label className="control-field">
              <span className="field-label">Display name</span>
              <input
                type="text"
                value={providerDraft.displayName}
                onChange={(event) => setProviderDraft((current) => ({ ...current, displayName: event.target.value }))}
                placeholder="My provider"
                disabled={loading}
                data-testid="provider-definition-name"
              />
            </label>
            <label className="control-field">
              <span className="field-label">Base URL</span>
              <input
                type="url"
                value={providerDraft.baseUrl}
                onChange={(event) => setProviderDraft((current) => ({ ...current, baseUrl: event.target.value }))}
                placeholder="https://api.example.com/v1"
                disabled={loading}
                data-testid="provider-definition-base-url"
              />
            </label>
            <label className="control-field">
              <span className="field-label">API key env name</span>
              <input
                type="text"
                value={providerDraft.apiKeyEnv}
                onChange={(event) => setProviderDraft((current) => ({ ...current, apiKeyEnv: event.target.value }))}
                placeholder="EXAMPLE_API_KEY"
                disabled={loading}
                data-testid="provider-definition-api-env"
              />
            </label>
          </div>
          <div className="inspector-form">
            <label className="control-field">
              <span className="field-label">Models</span>
              <textarea
                value={providerDraftModelText}
                onChange={(event) => setProviderDraft((current) => ({
                  ...current,
                  modelIds: event.target.value
                    .split(/\n|,/)
                    .map((modelId) => modelId.trim())
                    .filter((modelId) => modelId.length > 0),
                }))}
                placeholder={"model-one\nmodel-two"}
                disabled={loading}
                data-testid="provider-definition-models"
              />
            </label>
            <label className="control-field">
              <span className="field-label">Provider class</span>
              <select
                value={providerDraft.className}
                onChange={(event) => setProviderDraft((current) => ({ ...current, className: event.target.value }))}
                disabled={loading}
                data-testid="provider-definition-class"
              >
                {CUSTOM_PROVIDER_CLASS_OPTIONS.map((option) => (
                  <option key={option.value} value={option.value}>{option.label}</option>
                ))}
              </select>
            </label>
            <label className="toggle-card">
              <div>
                <strong>Tool support</strong>
                <p className="muted-copy">Marks all configured models as tool-capable for routing and setup guidance.</p>
              </div>
              <input
                type="checkbox"
                checked={providerDraft.supportsTools}
                onChange={(event) => setProviderDraft((current) => ({ ...current, supportsTools: event.target.checked }))}
                disabled={loading}
                data-testid="provider-definition-supports-tools"
              />
            </label>
          </div>
        </div>
        <div className="button-row">
          <button type="button" onClick={() => void handleProviderDefinitionSave()} disabled={loading} data-testid="provider-definition-save">
            {isEditingCustomProvider ? "Update provider" : "Add provider"}
          </button>
          <button type="button" className="button-secondary" onClick={handleProviderDraftReset} disabled={loading} data-testid="provider-definition-reset">
            New draft
          </button>
          {isEditingCustomProvider && selectedProvider ? (
            <button
              type="button"
              className="button-secondary"
              onClick={() => void handleProviderDefinitionDelete(selectedProvider.providerId)}
              disabled={loading}
              data-testid="provider-definition-delete"
            >
              Delete custom provider
            </button>
          ) : null}
        </div>
        <p className="muted-copy">
          Built-in providers can be enabled, disabled, keyed, and routed from the inspector. This form manages custom OpenAI-compatible providers persisted in the local database so they appear in runtime routing, readiness, and MCP surfaces.
        </p>
      </section>

      <section className="panel-card">
        <div className="pill-row">
          <span className="tone-pill tone-accent">{formatNumber(visibleProviders.length)} shown</span>
          <span className={`tone-pill tone-${visibleProviders.some((provider) => provider.enabled && !!provider.apiKeyEnv && !provider.apiKeyPresent) ? "warning" : "success"}`}>{visibleProviders.filter((provider) => provider.enabled && !!provider.apiKeyEnv && !provider.apiKeyPresent).length > 0 ? `${formatNumber(visibleProviders.filter((provider) => provider.enabled && !!provider.apiKeyEnv && !provider.apiKeyPresent).length)} missing keys` : "keys ready"}</span>
          <span className={`tone-pill tone-${visibleProviders.reduce((total, provider) => total + providerIssueCount(provider), 0) > 0 ? "warning" : "success"}`}>{visibleProviders.reduce((total, provider) => total + providerIssueCount(provider), 0) > 0 ? `${formatNumber(visibleProviders.reduce((total, provider) => total + providerIssueCount(provider), 0))} setup gaps` : "ready to use"}</span>
        </div>
        <div className="record-list" data-testid="providers-grid">
          {visibleProviders.length > 0 ? (
            visibleProviders.map((provider) => (
              <button
                key={provider.providerId}
                type="button"
                className={`record-tile tone-${providerTone(provider)}${selectedProvider?.providerId === provider.providerId ? " is-selected" : ""}`}
                data-testid={`provider-card-${provider.providerId}`}
                onClick={() => setSelectedProviderId(provider.providerId)}
              >
                <div className="record-tile-top">
                  <div className="record-tile-head">
                    <span className="record-icon">{provider.displayName.slice(0, 1).toUpperCase()}</span>
                    <div>
                      <strong>{provider.displayName}</strong>
                      <small>{formatEntityText(provider.kind)}</small>
                    </div>
                  </div>
                  <span className={`tone-pill tone-${providerTone(provider)}`}>{formatStatusText(provider.status)}</span>
                </div>
                <p className="record-summary">{provider.setupHint ?? "No provider-specific setup hint reported."}</p>
                <div className="record-meta">
                  <span className="meta-chip">{formatNumber(provider.modelCount)} models</span>
                  {provider.selectedModel ? <span className="meta-chip">manual {provider.selectedModel}</span> : provider.recommendedModel ? <span className="meta-chip">auto {provider.recommendedModel}</span> : null}
                  <span className="meta-chip">{provider.managementOrigin === "custom_db" ? "custom" : "built-in"}</span>
                  <span className="meta-chip">{provider.apiKeyEnv ?? "no env key"}</span>
                  <span className="meta-chip">{provider.apiKeyEnv ? provider.apiKeyPresent ? "key present" : "key missing" : "key not required"}</span>
                  <span className="meta-chip">source {provider.apiKeySource ?? "missing"}</span>
                  <span className="meta-chip">{providerIssueCount(provider) > 0 ? `${providerIssueCount(provider)} setup gap${providerIssueCount(provider) === 1 ? "" : "s"}` : formatStatusText(provider.status)}</span>
                </div>
              </button>
            ))
          ) : (
            <div className="empty-state">No providers match this filter.</div>
          )}
        </div>
      </section>
    </>
  );

  const renderEnginesMain = () => (
    <>
      <section className="toolbar-card">
        <div>
          <p className="panel-eyebrow">CLI directory</p>
          <h3>Search and compare engines</h3>
          <p className="muted-copy">Use the list for fast scanning, then review probe and validation details in the side inspector.</p>
        </div>
        <input
          type="search"
          value={engineQuery}
          onChange={(event) => setEngineQuery(event.target.value)}
          placeholder="Search engine, executable, or kind"
          data-testid="engines-search"
        />
      </section>

      <section className="panel-card">
        <div className="pill-row">
          <span className="tone-pill tone-accent">{formatNumber(visibleEngines.length)} shown</span>
          <span className={`tone-pill tone-${visibleEngines.some((engine) => engine.enabled && engine.validation?.executableAvailable === false) ? "warning" : "success"}`}>{visibleEngines.filter((engine) => engine.enabled && engine.validation?.executableAvailable === false).length > 0 ? `${formatNumber(visibleEngines.filter((engine) => engine.enabled && engine.validation?.executableAvailable === false).length)} executable gaps` : "executables visible"}</span>
          <span className={`tone-pill tone-${visibleEngines.reduce((total, engine) => total + engineIssueCount(engine), 0) > 0 ? "warning" : "success"}`}>{visibleEngines.reduce((total, engine) => total + engineIssueCount(engine), 0) > 0 ? `${formatNumber(visibleEngines.reduce((total, engine) => total + engineIssueCount(engine), 0))} setup notes` : "ready to use"}</span>
        </div>
        <div className="record-list" data-testid="engines-grid">
          {visibleEngines.length > 0 ? (
            visibleEngines.map((engine) => (
              <button
                key={engine.engineId}
                type="button"
                className={`record-tile tone-${engineTone(engine)}${selectedEngine?.engineId === engine.engineId ? " is-selected" : ""}`}
                data-testid={`engine-card-${engine.engineId}`}
                onClick={() => setSelectedEngineId(engine.engineId)}
              >
                <div className="record-tile-top">
                  <div className="record-tile-head">
                    <span className="record-icon">{engine.displayName.slice(0, 1).toUpperCase()}</span>
                    <div>
                      <strong>{engine.displayName}</strong>
                      <small>{formatEntityText(engine.kind)}</small>
                    </div>
                  </div>
                  <span className={`tone-pill tone-${engineTone(engine)}`}>{formatStatusText(engine.status)}</span>
                </div>
                <p className="record-summary">{engine.setupHint ?? "No engine-specific setup hint reported."}</p>
                <div className="record-meta">
                  <span className="meta-chip">{engine.executable}</span>
                  <span className="meta-chip">{engine.enabled ? "enabled" : "disabled"}</span>
                  <span className="meta-chip">guard {engine.mutationGuard ? "on" : "off"}</span>
                  <span className="meta-chip">{engine.warnings.length > 0 ? `${engine.warnings.length} policy note${engine.warnings.length === 1 ? "" : "s"}` : engine.enabled ? "ready" : "opt-in required"}</span>
                </div>
              </button>
            ))
          ) : (
            <div className="empty-state">No CLI engines match this filter.</div>
          )}
        </div>
      </section>
    </>
  );

  const renderToolsMain = () => (
    <>
      <section className="toolbar-card">
        <div>
          <p className="panel-eyebrow">Dynamic tools</p>
          <h3>Search and compare tools</h3>
          <p className="muted-copy">Control which dynamic tools are enabled and whether they stay MCP-exposed or remain local-only.</p>
        </div>
      </section>

      <section className="panel-card">
        <div className="panel-header">
          <div>
            <p className="panel-eyebrow">Tool management</p>
            <h3>{isEditingCustomTool ? "Edit custom tool" : "Add custom tool"}</h3>
          </div>
          <span className="tone-pill tone-accent">safe alias</span>
        </div>
        <div className="workspace-columns compact-columns">
          <div className="inspector-form">
            <label className="control-field">
              <span className="field-label">Tool ID</span>
              <input
                type="text"
                value={toolDraft.toolId}
                onChange={(event) => setToolDraft((current) => ({ ...current, toolId: event.target.value }))}
                placeholder="custom.read.alias"
                data-testid="tool-definition-id"
              />
            </label>
            <label className="control-field">
              <span className="field-label">Display name</span>
              <input
                type="text"
                value={toolDraft.displayName}
                onChange={(event) => setToolDraft((current) => ({ ...current, displayName: event.target.value }))}
                placeholder="Custom Read Alias"
                data-testid="tool-definition-name"
              />
            </label>
            <label className="control-field">
              <span className="field-label">Category</span>
              <input
                type="text"
                value={toolDraft.category}
                onChange={(event) => setToolDraft((current) => ({ ...current, category: event.target.value }))}
                placeholder="custom_readonly"
                data-testid="tool-definition-category"
              />
            </label>
            <label className="control-field">
              <span className="field-label">Delegate handler</span>
              <select
                value={toolDraft.delegateToolId}
                onChange={(event) => setToolDraft((current) => ({ ...current, delegateToolId: event.target.value }))}
                data-testid="tool-definition-delegate"
              >
                {builtinToolOptions.map((tool) => (
                  <option key={tool.toolId} value={tool.toolId}>{tool.displayName} ({tool.toolId})</option>
                ))}
              </select>
            </label>
            <label className="toggle-card">
              <div>
                <strong>Enabled by default</strong>
                <p className="muted-copy">New workspaces inherit this default until an explicit enablement override is stored.</p>
              </div>
              <input
                type="checkbox"
                checked={toolDraft.enabledByDefault}
                onChange={(event) => setToolDraft((current) => ({ ...current, enabledByDefault: event.target.checked }))}
                data-testid="tool-definition-enabled-default"
              />
            </label>
          </div>
          <div className="inspector-form">
            <label className="control-field">
              <span className="field-label">Description</span>
              <textarea
                value={toolDraft.description}
                onChange={(event) => setToolDraft((current) => ({ ...current, description: event.target.value }))}
                placeholder="Alias around the built-in read tool"
                data-testid="tool-definition-description"
              />
            </label>
            <p className="muted-copy">Custom tools are real DB-backed aliases over built-in handlers. This keeps add/edit/delete usable without opening arbitrary execution paths.</p>
            <div className="button-row">
              <button type="button" onClick={() => void handleToolDefinitionSave()} disabled={loading} data-testid="tool-definition-save">
                Save tool definition
              </button>
              <button type="button" className="button-secondary" onClick={handleToolDraftReset} disabled={loading}>
                Reset
              </button>
              <button
                type="button"
                className="button-secondary"
                onClick={() => void handleToolDefinitionDelete(selectedTool?.managementOrigin === "custom_db" ? selectedTool.toolId : toolDraft.toolId)}
                disabled={loading || !(selectedTool?.managementOrigin === "custom_db" || toolDraft.toolId.trim())}
                data-testid="tool-definition-delete"
              >
                Delete custom tool
              </button>
            </div>
          </div>
        </div>
      </section>

      <section className="panel-card">
        <div className="pill-row">
          <span className="tone-pill tone-accent">{formatNumber(toolRecords.length)} shown</span>
          <span className="tone-pill tone-success">{formatNumber(enabledToolCount)} active</span>
          <span className={`tone-pill tone-${toolRecords.some((tool) => !tool.enabled) ? "warning" : "success"}`}>{toolRecords.some((tool) => !tool.enabled) ? `${formatNumber(toolRecords.filter((tool) => !tool.enabled).length)} disabled` : "all enabled"}</span>
          <span className={`tone-pill tone-${toolRecords.some((tool) => tool.safetyLevel !== "readonly") ? "warning" : "success"}`}>{toolRecords.some((tool) => tool.safetyLevel !== "readonly") ? "write-capable tools included" : "readonly only"}</span>
        </div>
        <div className="record-list" data-testid="tools-grid">
          {toolRecords.length > 0 ? (
            toolRecords.map((tool) => (
              <button
                key={tool.toolId}
                type="button"
                className={`record-tile tone-${toolTone(tool)}${selectedTool?.toolId === tool.toolId ? " is-selected" : ""}`}
                data-testid={`tool-card-${tool.toolId}`}
                onClick={() => setSelectedToolId(tool.toolId)}
              >
                <div className="record-tile-top">
                  <div className="record-tile-head">
                    <span className="record-icon">{tool.displayName.slice(0, 1).toUpperCase()}</span>
                    <div>
                      <strong>{tool.displayName}</strong>
                      <small>{formatEntityText(tool.category)}</small>
                    </div>
                  </div>
                  <span className={`tone-pill tone-${toolTone(tool)}`}>{tool.enabled ? "enabled" : "disabled"}</span>
                </div>
                <p className="record-summary">{tool.description}</p>
                <div className="record-meta">
                  <span className="meta-chip">{tool.toolId}</span>
                  <span className="meta-chip">{tool.safetyLevel}</span>
                  <span className="meta-chip">{tool.managementOrigin === "custom_db" ? "custom" : "built-in"}</span>
                  <span className="meta-chip">{tool.mcpExposed ? "mcp exposed" : "local only"}</span>
                  <span className="meta-chip">{toolIssueCount(tool) > 0 ? "disabled" : "active"}</span>
                </div>
              </button>
            ))
          ) : (
            <div className="empty-state">No dynamic tools were returned by the backend.</div>
          )}
        </div>
      </section>
    </>
  );

  const renderMcpMain = () => {
    if (!snapshot) {
      return null;
    }

    return (
      <>
        <div className="workspace-columns">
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
            {snapshot.mcpSnippet?.note ? <p className="muted-copy">{snapshot.mcpSnippet.note}</p> : null}
            <div className="button-row">
              <button type="button" onClick={handleSnippetRefresh} disabled={loading}>Refresh snippet</button>
              <button type="button" className="button-secondary" onClick={handleCopySnippet} disabled={!snapshot.mcpSnippet}>Copy snippet</button>
            </div>
            <pre className="json-block" data-testid="mcp-snippet">{snapshot.mcpSnippet?.snippetJson ?? "No snippet available."}</pre>
          </section>

          <section className="panel-card" data-testid="mcp-resources-card">
            <div className="panel-header">
              <div>
                <p className="panel-eyebrow">Resource inventory</p>
                <h3>MCP surface and toggles</h3>
              </div>
              <span className="tone-pill tone-accent">{formatNumber(snapshot.mcpResourceSettings.length || snapshot.mcpResources.length)} items</span>
            </div>
            {snapshot.mcpResourceSettings.length > 0 ? (
              <div className="stack-list">
                {snapshot.mcpResourceSettings.map((resource) => (
                  <label key={resource.resourceUri} className="toggle-card">
                    <div>
                      <strong>{resource.label}</strong>
                      <p className="muted-copy">{resource.resourceUri}</p>
                    </div>
                    <input
                      type="checkbox"
                      checked={resource.enabled}
                      onChange={(event) => void handleMcpResourceToggle(resource.resourceUri, event.target.checked)}
                      disabled={loading}
                      data-testid={`mcp-resource-toggle-${resource.resourceUri}`}
                    />
                  </label>
                ))}
              </div>
            ) : snapshot.mcpResources.length > 0 ? (
              <div className="stack-list">
                {snapshot.mcpResources.map((resource) => (
                  <div key={resource} className="stack-item">
                    <div>
                      <strong>{resource}</strong>
                      <p className="muted-copy">Read-only resource surface exposed through the local MCP launcher.</p>
                    </div>
                  </div>
                ))}
              </div>
            ) : (
              <p className="muted-copy">Browser preview does not enumerate MCP resources. Open the Tauri shell to inspect the local resource list.</p>
            )}
          </section>
        </div>

        <section className="panel-card">
          <div className="panel-header">
            <div>
              <p className="panel-eyebrow">Launch surface</p>
              <h3>Desktop handoff details</h3>
            </div>
          </div>
          <dl className="definition-grid">
            <div>
              <dt>Client</dt>
              <dd>{mcpClient === "claude_desktop" ? "Claude Desktop" : "Generic stdio"}</dd>
            </div>
            <div>
              <dt>Runtime</dt>
              <dd>{runtimeLabel(runtimeMode)}</dd>
            </div>
            <div>
              <dt>Command path</dt>
              <dd>{snapshot.mcpSnippet?.commandPath ?? "./scripts/run-cortex-mcp.sh"}</dd>
            </div>
            <div>
              <dt>MCP binary</dt>
              <dd>{snapshot.system.cortexMcpBinaryPath ?? "resolved by launcher"}</dd>
            </div>
          </dl>
        </section>
      </>
    );
  };

  const renderDiagnosticsMain = () => {
    if (!snapshot || !config) {
      return null;
    }

    return (
      <>
        <div className="workspace-columns">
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

          <section className="panel-card">
            <div className="panel-header">
              <div>
                <p className="panel-eyebrow">Warning ledger</p>
                <h3>Current risk snapshot</h3>
              </div>
            </div>
            <div className="stack-list">
              <div className="stack-item">
                <div>
                  <strong>Config warnings</strong>
                  <p className="muted-copy">Provider and CLI config issues reported by the current snapshot.</p>
                </div>
                <span className={`tone-pill tone-${config.warnings.length + config.cliEngineWarnings.length > 0 ? "warning" : "success"}`}>{formatNumber(config.warnings.length + config.cliEngineWarnings.length)}</span>
              </div>
              <div className="stack-item">
                <div>
                  <strong>Provider key gaps</strong>
                  <p className="muted-copy">Enabled providers with configured env names but no present key.</p>
                </div>
                <span className={`tone-pill tone-${missingProviderKeyCount > 0 ? "warning" : "success"}`}>{formatNumber(missingProviderKeyCount)}</span>
              </div>
              <div className="stack-item">
                <div>
                  <strong>Executable gaps</strong>
                  <p className="muted-copy">Enabled engines missing an executable in the latest validation report.</p>
                </div>
                <span className={`tone-pill tone-${missingExecutableCount > 0 ? "warning" : "success"}`}>{formatNumber(missingExecutableCount)}</span>
              </div>
              <div className="stack-item">
                <div>
                  <strong>Diagnostics payload</strong>
                  <p className="muted-copy">Current export view size comes from the latest load, validate, or export action.</p>
                </div>
                <span className="tone-pill tone-accent">{formatNumber(diagnosticsText.length)} chars</span>
              </div>
            </div>
          </section>
        </div>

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
      </>
    );
  };

  const renderToolsInspector = () => {
    if (!selectedTool) {
      return (
        <article className="panel-card inspector-card">
          <div className="panel-header">
            <div>
              <p className="panel-eyebrow">Tools focus</p>
              <h3>Select a tool</h3>
            </div>
          </div>
          <p className="muted-copy">Choose a dynamic tool from the list to inspect safety level, MCP exposure, and enablement controls.</p>
        </article>
      );
    }

    return (
      <>
        <article className="panel-card inspector-card" data-testid="tool-detail-card">
          <div className="panel-header">
            <div>
              <p className="panel-eyebrow">{formatEntityText(selectedTool.category)}</p>
              <h3>{selectedTool.displayName}</h3>
            </div>
            <span className={`tone-pill tone-${toolTone(selectedTool)}`}>{selectedTool.enabled ? "enabled" : "disabled"}</span>
          </div>
          <label className="toggle-card">
            <div>
              <strong>Tool enabled</strong>
              <p className="muted-copy">Disable this tool to remove it from local use without deleting the catalog entry.</p>
            </div>
            <input
              type="checkbox"
              checked={selectedTool.enabled}
              onChange={(event) => void handleDynamicToolEnabled(selectedTool.toolId, event.target.checked)}
              disabled={loading}
              data-testid="tool-enabled-toggle"
            />
          </label>
          <dl className="definition-stack">
            <div><dt>Tool ID</dt><dd>{selectedTool.toolId}</dd></div>
            <div><dt>Safety level</dt><dd>{selectedTool.safetyLevel}</dd></div>
            <div><dt>Management origin</dt><dd>{selectedTool.managementOrigin === "custom_db" ? "custom_db" : "builtin"}</dd></div>
            <div><dt>Delegate handler</dt><dd>{selectedTool.delegateToolId}</dd></div>
            <div><dt>MCP exposure</dt><dd>{selectedTool.mcpExposed ? "exposed" : "local only"}</dd></div>
            <div><dt>Enabled by default</dt><dd>{selectedTool.enabledByDefault ? "yes" : "no"}</dd></div>
          </dl>
        </article>

        <article className="panel-card inspector-card">
          <div className="panel-header">
            <div>
              <p className="panel-eyebrow">Tool summary</p>
              <h3>Operator notes</h3>
            </div>
          </div>
          <p className="muted-copy">{selectedTool.description}</p>
          <div className="pill-row">
            <span className="tone-pill tone-accent">{selectedTool.category}</span>
            <span className={`tone-pill tone-${selectedTool.managementOrigin === "custom_db" ? "accent" : "neutral"}`}>{selectedTool.managementOrigin === "custom_db" ? "custom alias" : "built-in"}</span>
            <span className={`tone-pill tone-${selectedTool.mcpExposed ? "success" : "neutral"}`}>{selectedTool.mcpExposed ? "mcp exposed" : "local only"}</span>
            <span className={`tone-pill tone-${selectedTool.enabled ? "success" : "warning"}`}>{selectedTool.enabled ? "active" : "disabled"}</span>
          </div>
        </article>
      </>
    );
  };

  const renderMainContent = () => {
    if (!snapshot || !config) {
      return (
        <section className="panel-card empty-surface">
          <div className="panel-header">
            <div>
              <p className="panel-eyebrow">Booting workspace</p>
              <h3>Loading local control room</h3>
            </div>
          </div>
          <p className="muted-copy">{message}</p>
        </section>
      );
    }

    switch (activeView) {
      case "overview":
        return renderOverviewMain();
      case "providers":
        return renderProvidersMain();
      case "engines":
        return renderEnginesMain();
      case "tools":
        return renderToolsMain();
      case "mcp":
        return renderMcpMain();
      case "diagnostics":
        return renderDiagnosticsMain();
      default:
        return null;
    }
  };

  const renderOverviewInspector = () => {
    if (!snapshot || !config) {
      return null;
    }

    return (
      <>
        <article className="panel-card inspector-card">
          <div className="panel-header">
            <div>
              <p className="panel-eyebrow">Session</p>
              <h3>Machine snapshot</h3>
            </div>
          </div>
          <dl className="definition-stack">
            <div><dt>Runtime</dt><dd>{runtimeLabel(runtimeMode)}</dd></div>
            <div><dt>Platform</dt><dd>{platformLabel || "Local runtime"}</dd></div>
            <div><dt>App version</dt><dd>{snapshot.system.version ?? "desktop-mode"}</dd></div>
            <div><dt>Uptime</dt><dd>{formatUptime(snapshot.system.uptimeSeconds)}</dd></div>
          </dl>
        </article>

        <article className="panel-card inspector-card">
          <div className="panel-header">
            <div>
              <p className="panel-eyebrow">Safety boundary</p>
              <h3>Read-first posture</h3>
            </div>
          </div>
          <div className="pill-row">
            <span className="tone-pill tone-success">desktop review</span>
            <span className="tone-pill tone-accent">diagnostics export</span>
            <span className="tone-pill tone-warning">real providers gated</span>
            <span className="tone-pill tone-danger">repo writes disabled</span>
          </div>
        </article>

        <article className="panel-card inspector-card">
          <div className="panel-header">
            <div>
              <p className="panel-eyebrow">Recommended flow</p>
              <h3>Operator path</h3>
            </div>
          </div>
          <ol className="step-list">
            <li>Refresh the workspace to confirm current provider and CLI state.</li>
            <li>Run Validate Config before reviewing provider or engine details.</li>
            <li>Open MCP when you are ready to hand the launcher JSON into a client.</li>
          </ol>
        </article>
      </>
    );
  };

  const renderProviderInspector = () => {
    if (!selectedProvider) {
      return (
        <article className="panel-card inspector-card">
          <div className="panel-header">
            <div>
              <p className="panel-eyebrow">Provider focus</p>
              <h3>Select a provider</h3>
            </div>
          </div>
          <p className="muted-copy">Choose a provider from the directory to inspect setup hints, model routing, docs, and warning context.</p>
        </article>
      );
    }

    return (
      <>
        <article className="panel-card inspector-card" data-testid="provider-key-card">
          <div className="panel-header">
            <div>
              <p className="panel-eyebrow">Primary control</p>
              <h3>Provider API key vault</h3>
            </div>
            <span className={`tone-pill tone-${selectedProvider.apiKeyPresent ? "success" : "warning"}`}>
              {selectedProvider.apiKeyPresent ? "configured" : "missing"}
            </span>
          </div>
          {selectedProvider.apiKeyEnv ? (
            <div className="inspector-form">
              <label className="control-field">
                <span className="field-label">Encrypted value for {selectedProvider.apiKeyEnv}</span>
                <input
                  type="password"
                  value={providerApiKeyInput}
                  onChange={(event) => setProviderApiKeyInput(event.target.value)}
                  placeholder="Paste provider API key"
                  autoComplete="off"
                  data-testid="provider-api-key-input"
                />
              </label>
              <div className="button-row">
                <button type="button" onClick={() => void handleProviderApiKeySave(selectedProvider.providerId)} disabled={loading || !providerApiKeyInput.trim()} data-testid="provider-api-key-save">
                  Save encrypted key
                </button>
                <button type="button" className="button-secondary" onClick={() => void handleProviderApiKeyDelete(selectedProvider.providerId)} disabled={loading} data-testid="provider-api-key-delete">
                  Delete stored key
                </button>
              </div>
              <p className="muted-copy">Key material is encrypted before it is stored in the local database. The control room uses this vault as the normal management path; ad-hoc env vars only override it when you explicitly provide them.</p>
            </div>
          ) : (
            <p className="muted-copy">This provider does not require an API key, so vault input is disabled.</p>
          )}
        </article>

        <article className="panel-card inspector-card" data-testid="provider-model-card">
          <div className="panel-header">
            <div>
              <p className="panel-eyebrow">Model routing</p>
              <h3>Provider preference</h3>
            </div>
            <span className={`tone-pill tone-${selectedProvider.autoModelEnabled === false ? "warning" : "accent"}`}>{selectedProvider.autoModelEnabled === false ? "manual override" : "auto recommendation"}</span>
          </div>
          {selectedProvider.models.length > 0 ? (
            <div className="inspector-form">
              <label className="control-field">
                <span className="field-label">Selected model</span>
                <select
                  value={selectedProvider.selectedModel ?? ""}
                  onChange={(event) => void handleProviderModelSelection(selectedProvider.providerId, event.target.value || null)}
                  disabled={loading}
                  data-testid="provider-model-select"
                >
                  <option value="">Auto / none</option>
                  {selectedProvider.models.map((model) => (
                    <option key={model.modelId} value={model.modelId}>
                      {model.modelId}
                      {model.supportsTools ? " · tools" : " · text"}
                      {model.quality ? ` · ${formatStatusText(model.quality)}` : ""}
                    </option>
                  ))}
                </select>
              </label>
              <label className="toggle-card">
                <div>
                  <strong>Auto recommendation</strong>
                  <p className="muted-copy">{selectedProvider.recommendationReason ?? "Keeps this provider on the recommended model until you choose a manual override."}</p>
                </div>
                <input
                  type="checkbox"
                  checked={selectedProvider.autoModelEnabled !== false}
                  onChange={(event) => void handleProviderAutoMode(selectedProvider.providerId, event.target.checked)}
                  disabled={loading}
                  data-testid="provider-auto-model-toggle"
                />
              </label>
              <dl className="definition-stack compact-definition">
                <div><dt>Recommended</dt><dd>{selectedProvider.recommendedModel ?? "none"}</dd></div>
                <div><dt>Mode</dt><dd>{selectedProvider.autoModelEnabled === false ? "manual override" : "auto recommendation"}</dd></div>
              </dl>
              <div className="pill-row">
                {selectedProvider.models.slice(0, 4).map((model) => (
                  <span key={model.modelId} className="meta-chip">{model.modelId}</span>
                ))}
              </div>
            </div>
          ) : (
            <p className="muted-copy">No models are configured for this provider yet.</p>
          )}
        </article>

        <article className="panel-card inspector-card" data-testid="provider-detail-card">
          <div className="panel-header">
            <div>
              <p className="panel-eyebrow">{formatEntityText(selectedProvider.kind)}</p>
              <h3>{selectedProvider.displayName}</h3>
            </div>
            <span className={`tone-pill tone-${providerTone(selectedProvider)}`}>{formatStatusText(selectedProvider.status)}</span>
          </div>
          <label className="toggle-card">
            <div>
              <strong>Provider enabled</strong>
              <p className="muted-copy">Disable this provider to remove it from routing and setup surfaces without deleting its config.</p>
            </div>
            <input
              type="checkbox"
              checked={selectedProvider.enabled}
              onChange={(event) => void handleProviderEnabled(selectedProvider.providerId, event.target.checked)}
              disabled={loading}
              data-testid="provider-enabled-toggle"
            />
          </label>
          <div className="pill-row">
            <span className={`tone-pill tone-${selectedProvider.enabled ? "success" : "neutral"}`}>{selectedProvider.enabled ? "enabled" : "disabled"}</span>
            <span className={`tone-pill tone-${selectedProvider.apiKeyEnv ? selectedProvider.apiKeyPresent ? "success" : "warning" : "neutral"}`}>{selectedProvider.apiKeyEnv ? selectedProvider.apiKeyPresent ? "key present" : "key missing" : "key not required"}</span>
            <span className="tone-pill tone-accent">{selectedProvider.managementOrigin === "custom_db" ? "custom provider" : "built-in provider"}</span>
            {selectedProvider.apiKeyEnv ? <span className="tone-pill tone-accent">source {selectedProvider.apiKeySource ?? "missing"}</span> : null}
          </div>
          <dl className="definition-stack">
            <div><dt>Provider ID</dt><dd>{selectedProvider.providerId}</dd></div>
            <div><dt>Class</dt><dd>{formatEntityText(selectedProvider.className)}</dd></div>
            <div><dt>Base URL</dt><dd>{selectedProvider.baseUrl ?? "managed by runtime"}</dd></div>
            <div><dt>Origin</dt><dd>{selectedProvider.managementOrigin === "custom_db" ? "custom database record" : "built-in config"}</dd></div>
            <div><dt>API env</dt><dd>{selectedProvider.apiKeyEnv ?? "none"}</dd></div>
            <div><dt>Key source</dt><dd>{selectedProvider.apiKeySource ?? "missing"}</dd></div>
            <div><dt>Models</dt><dd>{formatNumber(selectedProvider.modelCount)}</dd></div>
            <div><dt>Selected model</dt><dd>{selectedProvider.selectedModel ?? "auto / none"}</dd></div>
          </dl>
        </article>

        <article className="panel-card inspector-card">
          <div className="panel-header">
            <div>
              <p className="panel-eyebrow">Setup notes</p>
              <h3>Next step</h3>
            </div>
          </div>
          <p className="muted-copy">{selectedProvider.setupHint ?? "No provider-specific setup hint reported."}</p>
          {selectedProvider.exportCommandTemplate ? <code className="inline-command">{selectedProvider.exportCommandTemplate}</code> : null}
          {selectedProvider.docsUrl ? <a className="text-link" href={selectedProvider.docsUrl} target="_blank" rel="noreferrer">Open provider documentation</a> : null}
          {selectedProvider.warnings.length > 0 ? (
            <ul className="warning-list">
              {selectedProvider.warnings.map((warning) => <li key={warning}>{warning}</li>)}
            </ul>
          ) : selectedProvider.enabled && selectedProvider.apiKeyEnv && !selectedProvider.apiKeyPresent ? (
            <p className="muted-copy">This provider is configured but still blocked until a key is stored in the vault or {selectedProvider.apiKeyEnv} is provided explicitly.</p>
          ) : !selectedProvider.apiKeyEnv ? (
            <p className="muted-copy">This provider uses a local connection path and does not require a cloud API key.</p>
          ) : (
            <p className="muted-copy">No provider warnings are currently reported.</p>
          )}
        </article>
      </>
    );
  };

  const renderEngineInspector = () => {
    if (!selectedEngine) {
      return (
        <article className="panel-card inspector-card">
          <div className="panel-header">
            <div>
              <p className="panel-eyebrow">CLI focus</p>
              <h3>Select an engine</h3>
            </div>
          </div>
          <p className="muted-copy">Choose a CLI engine from the directory to inspect its executable, probe status, and validation commands.</p>
        </article>
      );
    }

    return (
      <>
        <article className="panel-card inspector-card" data-testid="engine-detail-card">
          <div className="panel-header">
            <div>
              <p className="panel-eyebrow">{formatEntityText(selectedEngine.kind)}</p>
              <h3>{selectedEngine.displayName}</h3>
            </div>
            <span className={`tone-pill tone-${engineTone(selectedEngine)}`}>{formatStatusText(selectedEngine.status)}</span>
          </div>
          <label className="toggle-card">
            <div>
              <strong>Engine enabled</strong>
              <p className="muted-copy">Disable this engine to hide it from workflow selection while keeping validation history.</p>
            </div>
            <input
              type="checkbox"
              checked={selectedEngine.enabled}
              onChange={(event) => void handleCliEngineEnabled(selectedEngine.engineId, event.target.checked)}
              disabled={loading}
              data-testid="engine-enabled-toggle"
            />
          </label>
          <div className="pill-row">
            <span className={`tone-pill tone-${selectedEngine.enabled ? "success" : "neutral"}`}>{selectedEngine.enabled ? "enabled" : "disabled"}</span>
            <span className={`tone-pill tone-${selectedEngine.mutationGuard ? "success" : "warning"}`}>guard {selectedEngine.mutationGuard ? "on" : "off"}</span>
            <span className={`tone-pill tone-${selectedEngine.validation?.executableAvailable === false ? "danger" : "success"}`}>{selectedEngine.validation?.executableAvailable === false ? "missing executable" : "executable visible"}</span>
          </div>
          <dl className="definition-stack">
            <div><dt>Executable</dt><dd>{selectedEngine.executable}</dd></div>
            <div><dt>Validation level</dt><dd>{selectedEngine.validation?.validationLevel ?? "not run"}</dd></div>
            <div><dt>Probe status</dt><dd>{selectedEngine.validation?.probeStatus ?? "not run"}</dd></div>
            <div><dt>Prompt status</dt><dd>{selectedEngine.validation?.promptStatus ?? "not run"}</dd></div>
          </dl>
        </article>

        <article className="panel-card inspector-card" data-testid="engine-command-card">
          <div className="panel-header">
            <div>
              <p className="panel-eyebrow">Commands</p>
              <h3>Validation hooks</h3>
            </div>
          </div>
          {selectedEngine.probeCommand ? <code className="inline-command">{selectedEngine.probeCommand}</code> : <p className="muted-copy">No probe command is reported for this engine.</p>}
          {selectedEngine.validationCommand ? <code className="inline-command">{selectedEngine.validationCommand}</code> : null}
          {selectedEngine.promptValidationCommand ? <code className="inline-command">{selectedEngine.promptValidationCommand}</code> : null}
          {selectedEngine.warnings.length > 0 ? (
            <ul className="warning-list">
              {selectedEngine.warnings.map((warning) => <li key={warning}>{warning}</li>)}
            </ul>
          ) : !selectedEngine.enabled ? (
            <p className="muted-copy">This engine is intentionally disabled by default and must be explicitly enabled in config before probe or prompt validation matters.</p>
          ) : (
            <p className="muted-copy">No engine warnings are currently reported.</p>
          )}
        </article>
      </>
    );
  };

  const renderMcpInspector = () => {
    if (!snapshot) {
      return null;
    }

    return (
      <>
        <article className="panel-card inspector-card">
          <div className="panel-header">
            <div>
              <p className="panel-eyebrow">Quick setup</p>
              <h3>Client handoff</h3>
            </div>
          </div>
          <ol className="step-list">
            <li>Select the client format you want to generate.</li>
            <li>Refresh and copy the snippet into your editor client config.</li>
            <li>Use the launcher path shown here to keep the local stdio handoff consistent.</li>
          </ol>
        </article>

        <article className="panel-card inspector-card">
          <div className="panel-header">
            <div>
              <p className="panel-eyebrow">Current handoff</p>
              <h3>Launcher details</h3>
            </div>
          </div>
          <dl className="definition-stack">
            <div><dt>Selected client</dt><dd>{mcpClient === "claude_desktop" ? "Claude Desktop" : "Generic stdio"}</dd></div>
            <div><dt>Launcher path</dt><dd>{snapshot.mcpSnippet?.commandPath ?? "./scripts/run-cortex-mcp.sh"}</dd></div>
            <div><dt>Resources</dt><dd>{formatNumber(snapshot.mcpResourceSettings.length || snapshot.mcpResources.length)}</dd></div>
            <div><dt>Runtime</dt><dd>{runtimeLabel(runtimeMode)}</dd></div>
          </dl>
          {snapshot.mcpSnippet?.note ? <p className="muted-copy">{snapshot.mcpSnippet.note}</p> : null}
        </article>
      </>
    );
  };

  const renderDiagnosticsInspector = () => (
    <>
      <article className="panel-card inspector-card">
        <div className="panel-header">
          <div>
            <p className="panel-eyebrow">Export actions</p>
            <h3>Evidence workflow</h3>
          </div>
        </div>
        <div className="button-row inspector-actions">
          <button type="button" className="button-secondary" onClick={handleCopyDiagnostics}>Copy JSON</button>
          <button type="button" onClick={handleExportDiagnostics} disabled={loading}>Refresh export</button>
        </div>
        <p className="muted-copy">Use this panel when you need copy-paste diagnostics, path evidence, or a review-ready JSON payload.</p>
      </article>

      <article className="panel-card inspector-card">
        <div className="panel-header">
          <div>
            <p className="panel-eyebrow">Active warnings</p>
            <h3>Review queue</h3>
          </div>
        </div>
        {actionQueue.length > 0 ? (
          <ul className="warning-list">
            {actionQueue.slice(0, 5).map((item) => <li key={item}>{item}</li>)}
          </ul>
        ) : (
          <p className="muted-copy">No active warning queue is blocking the current control-room snapshot.</p>
        )}
      </article>
    </>
  );

  const renderInspector = () => {
    if (!snapshot || !config) {
      return (
        <article className="panel-card inspector-card">
          <div className="panel-header">
            <div>
              <p className="panel-eyebrow">Workspace status</p>
              <h3>Waiting for snapshot</h3>
            </div>
          </div>
          <p className="muted-copy">The right inspector fills in as soon as the control-room snapshot is loaded.</p>
        </article>
      );
    }

    switch (activeView) {
      case "overview":
        return renderOverviewInspector();
      case "providers":
        return renderProviderInspector();
      case "engines":
        return renderEngineInspector();
      case "tools":
        return renderToolsInspector();
      case "mcp":
        return renderMcpInspector();
      case "diagnostics":
        return renderDiagnosticsInspector();
      default:
        return null;
    }
  };

  return (
    <main className="control-room-shell" data-testid="control-room-root">
      <aside className="control-room-sidebar">
        <div className="sidebar-top">
          <div className="brand-panel">
            <div className="brand-mark">CP</div>
            <div className="sidebar-brand">
              <p className="sidebar-eyebrow">Cortex Partner</p>
              <h1>Control Room</h1>
              <p>A desktop operator shell for provider readiness, CLI posture, and MCP handoff.</p>
            </div>
          </div>

          <div className="workspace-switch">
            <span className="workspace-switch-icon">L</span>
            <div>
              <strong>Local Workspace</strong>
              <small>This machine</small>
            </div>
          </div>
        </div>

        <nav className="sidebar-nav" data-testid="desktop-view-nav">
          {VIEW_GROUPS.map((group) => (
            <section key={group.id} className="nav-group">
              <p className="nav-group-label">{group.label}</p>
              <div className="nav-group-items">
                {VIEWS.filter((view) => view.group === group.id).map((view) => (
                  <button
                    key={view.id}
                    type="button"
                    className={`sidebar-nav-button${view.id === activeView ? " is-active" : ""}`}
                    data-testid={`view-${view.id}`}
                    onClick={() => navigateToView(view.id)}
                  >
                    <span className="nav-icon">{view.icon}</span>
                    <span className="nav-copy">
                      <strong>{view.label}</strong>
                      <small>{view.navNote}</small>
                    </span>
                    <span className="nav-chevron">&gt;</span>
                  </button>
                ))}
              </div>
            </section>
          ))}
        </nav>

        <div className="sidebar-footer">
          <div className="sidebar-note">
            <div className="sidebar-note-top">
              <span className={`mode-badge mode-${runtimeMode}`} data-testid="runtime-mode-badge">{runtimeLabel(runtimeMode)}</span>
              {config ? <span className={`tone-pill tone-${summaryTone}`}>{config.actionsRequired === 0 ? "ready to review" : `${config.actionsRequired} pending`}</span> : null}
            </div>
            <p>
              {runtimeMode === "tauri"
                ? "Native shell connected to local commands and filesystem-aware diagnostics."
                : "Browser preview proxied through the dashboard API for review, Playwright, and design iteration."}
            </p>
          </div>

          <div className="sidebar-stat-grid">
            <article>
              <span>Providers</span>
              <strong>{snapshot ? formatNumber(enabledProviderCount) : "--"}</strong>
              <small>enabled</small>
            </article>
            <article>
              <span>CLI engines</span>
              <strong>{snapshot ? formatNumber(enabledEngineCount) : "--"}</strong>
              <small>enabled</small>
            </article>
          </div>
        </div>
      </aside>

      <section className="workspace-shell">
        <header className="workspace-topbar">
          <div className="workspace-title-block">
            <p className="hero-eyebrow">{currentView.eyebrow}</p>
            <h2>{currentView.title}</h2>
            <p className="hero-copy">{currentView.description}</p>
          </div>
          <div className="workspace-topbar-controls">
            <div className="pill-row">
              <span className={`tone-pill tone-${summaryTone}`}>{config ? summarizeConfig(config) : "Loading local posture..."}</span>
              {platformLabel ? <span className="tone-pill tone-neutral">{platformLabel}</span> : null}
            </div>
            <div className="button-row">
              <button type="button" data-testid="action-refresh" onClick={handleRefresh} disabled={loading}>Refresh</button>
              <button type="button" data-testid="action-validate" onClick={handleValidate} disabled={loading}>Validate Config</button>
              <button type="button" data-testid="action-refresh-validations" onClick={handleRefreshValidations} disabled={loading}>Refresh Validations</button>
              <button type="button" className="button-secondary" data-testid="action-export-diagnostics" onClick={handleExportDiagnostics} disabled={loading}>Diagnostics</button>
            </div>
          </div>
        </header>

        <section className={`status-banner${error ? " is-error" : ""}`} data-testid="action-status">
          <div>
            <span className="status-label">{loading ? "Working" : "Status"}</span>
            <strong>{message}</strong>
          </div>
          {error ? <p className="muted-copy">{error}</p> : <p className="muted-copy">{snapshot ? `${formatNumber(snapshot.validations.length)} validation entries loaded.` : "Booting local snapshot."}</p>}
        </section>

        <section className="workspace-grid">
          <div className="workspace-main">
            <section className="metric-strip">
              <article className={`metric-card tone-${summaryTone}`}>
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

            {renderMainContent()}
          </div>

          <aside className="workspace-inspector">
            {renderInspector()}
          </aside>
        </section>
      </section>
    </main>
  );
}

export default App;