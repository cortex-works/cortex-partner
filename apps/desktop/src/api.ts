import { invoke } from "@tauri-apps/api/core";

import type {
  CliEngineRecord,
  ConfigSummary,
  ControlRoomSnapshot,
  DynamicToolDefinitionDraft,
  DynamicToolRecord,
  EngineValidation,
  McpResourceSetting,
  McpClient,
  McpSnippet,
  ProviderDefinitionDraft,
  ProviderRecord,
  RuntimeMode,
  SystemSummary,
} from "./types";

type TauriSystemStatus = {
  os: string;
  arch: string;
  data_dir: string;
  db_path: string;
  db_exists: boolean;
  provider_config_path: string;
  cli_engine_config_path: string;
  cortex_binary_path?: string | null;
  cortex_mcp_binary_path?: string | null;
};

type TauriConfigStatus = {
  provider_config_exists: boolean;
  provider_config_valid: boolean;
  provider_count: number;
  cli_engine_config_exists: boolean;
  cli_engine_config_valid: boolean;
  cli_engine_count: number;
  cli_engine_warnings: string[];
};

type TauriProviderSummary = {
  provider_id: string;
  display_name: string;
  kind: string;
  class: string;
  base_url?: string | null;
  management_origin: string;
  enabled: boolean;
  model_count: number;
  api_key_env?: string | null;
  api_key_present: boolean;
  api_key_source?: string;
};

type TauriSetupProvidersResponse = {
  providers: Array<{
    provider_id: string;
    display_name: string;
    kind: string;
    class: string;
    base_url?: string | null;
    management_origin: string;
    enabled: boolean;
    model_count: number;
    api_key_env?: string | null;
    api_key_present: boolean;
    api_key_source?: string;
    status: string;
    setup_hint: string;
    export_command_template?: string | null;
    docs_url?: string | null;
    warnings: string[];
  }>;
  summary: {
    actions_required: number;
  };
};

type TauriCliEngineSummary = {
  engine_id: string;
  kind: string;
  display_name: string;
  enabled: boolean;
  executable: string;
  mutation_guard: boolean;
  allow_mutation: boolean;
};

type TauriSetupCliEnginesResponse = {
  engines: Array<{
    engine_id: string;
    display_name: string;
    kind: string;
    enabled: boolean;
    executable: string;
    executable_available?: boolean | null;
    validation_level?: string | null;
    version?: string | null;
    status: string;
    setup_hint: string;
    warnings: string[];
    probe_command_template: string;
    validation_command_template: string;
    prompt_validation_command_template: string;
  }>;
  summary: {
    actions_required: number;
  };
};

type TauriProviderModelsResponse = {
  providers: Array<{
    provider_id: string;
    display_name: string;
    key_present: boolean;
    models: Array<{
      model_id: string;
      supports_tools: boolean;
      class_name: string;
      class: string;
      tags: string[];
    }>;
    selected_model?: string | null;
    auto_model_enabled: boolean;
    recommended_model?: string | null;
    recommendation_reason?: string | null;
  }>;
};

type TauriCliEngineValidation = {
  validation_id: string;
  engine_id: string;
  validation_level: string;
  executable_available: boolean;
  version?: string | null;
  probe_status: string;
  prompt_status: string;
  mutation_guard_status: string;
  latency_ms: number;
  created_at: string;
};

type TauriMcpSnippet = {
  client: McpClient;
  snippet_json: string;
  command_path: string;
};

type TauriMcpResourceSetting = {
  resource_uri: string;
  label: string;
  enabled: boolean;
};

type TauriDynamicToolRecord = {
  tool_id: string;
  display_name: string;
  description: string;
  category: string;
  safety_level: string;
  enabled_by_default: boolean;
  enabled: boolean;
  mcp_exposed: boolean;
  management_origin: string;
  delegate_tool_id: string;
};

type TauriProviderEnabledMutation = {
  provider_id: string;
  enabled: boolean;
};

type TauriCliEngineEnabledMutation = {
  engine_id: string;
  enabled: boolean;
};

type TauriDynamicToolMutation = {
  tool_id: string;
  enabled: boolean;
};

type TauriDynamicToolDefinitionMutation = {
  tool_id: string;
  deleted: boolean;
};

type BrowserStatusResponse = {
  app: string;
  version: string;
  uptime_seconds: number;
  db_path: string;
  feature_flags: Record<string, boolean>;
};

type BrowserConfigStatusResponse = {
  provider_config: {
    loaded: boolean;
    provider_count: number;
  };
  cli_engine_config: {
    loaded: boolean;
    engine_count: number;
    warnings: string[];
  };
  warnings: string[];
};

type BrowserProvidersResponse = {
  providers: Array<{
    provider_id: string;
    display_name: string;
    kind: string;
    class: string;
    base_url?: string | null;
    management_origin: string;
    enabled: boolean;
    model_count: number;
    api_key_env?: string | null;
    api_key_present: boolean;
    api_key_source?: string;
  }>;
};

type BrowserCliEnginesResponse = {
  engines: Array<{
    engine_id: string;
    display_name: string;
    kind: string;
    enabled: boolean;
    executable: string;
    probe_required: boolean;
  }>;
};

type BrowserDynamicToolsResponse = {
  ok: boolean;
  tools: Array<{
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
  }>;
};

type BrowserCliEngineValidationsResponse = {
  validations: Array<{
    validation_id: string;
    engine_id: string;
    validation_level: string;
    version?: string | null;
    executable_available: boolean;
    probe_status: string;
    prompt_smoke_status: string;
    mutation_guard_status: string;
    latency_ms: number;
    created_at: string;
  }>;
};

type BrowserSetupProvidersResponse = {
  providers: Array<{
    provider_id: string;
    display_name: string;
    kind: string;
    class: string;
    base_url?: string | null;
    management_origin: string;
    model_count: number;
    enabled: boolean;
    api_key_env?: string | null;
    api_key_present: boolean;
    api_key_source?: string;
    status: string;
    setup_hint: string;
    export_command_template?: string | null;
    docs_url?: string | null;
    warnings: string[];
  }>;
  summary: {
    actions_required: number;
  };
};

type BrowserSetupCliEnginesResponse = {
  engines: Array<{
    engine_id: string;
    display_name: string;
    kind: string;
    enabled: boolean;
    executable: string;
    status: string;
    setup_hint: string;
    warnings: string[];
    probe_command_template: string;
    validation_command_template: string;
    prompt_validation_command_template: string;
  }>;
  summary: {
    actions_required: number;
  };
};

type BrowserProviderModelsResponse = {
  providers: Array<{
    provider_id: string;
    display_name: string;
    key_present: boolean;
    models: Array<{
      provider: string;
      model: string;
      status: string;
      quality: string;
      notes: string;
      deprecation_note?: string;
    }>;
    selected_model?: string;
    auto_model_enabled?: boolean;
    recommended_model?: string;
    recommendation_reason?: string;
  }>;
};

type BrowserConfigValidateResponse = {
  provider_config_loaded: boolean;
  cli_engine_config_loaded: boolean;
  warnings: string[];
};

type BrowserMcpResourcesResponse = {
  ok: boolean;
  resources: Array<{
    resource_uri: string;
    label: string;
    enabled: boolean;
  }>;
};

const DEFAULT_TIMEOUT_MS = 8000;

function detectRuntimeMode(): RuntimeMode {
  const candidate = window as Window & {
    __TAURI__?: unknown;
    __TAURI_INTERNALS__?: unknown;
  };
  return candidate.__TAURI__ || candidate.__TAURI_INTERNALS__ ? "tauri" : "browser-preview";
}

function compactErrorMessage(raw: string): string {
  const collapsed = raw.replace(/\s+/g, " ").trim();
  return collapsed.length <= 220 ? collapsed : `${collapsed.slice(0, 220)}...`;
}

async function requestJson<T>(path: string, init?: RequestInit): Promise<T> {
  const controller = new AbortController();
  const timeout = window.setTimeout(() => controller.abort(), DEFAULT_TIMEOUT_MS);

  try {
    const response = await fetch(path, {
      ...init,
      headers: {
        "content-type": "application/json",
        ...(init?.headers ?? {}),
      },
      signal: controller.signal,
    });

    if (!response.ok) {
      const text = await response.text();
      throw new Error(compactErrorMessage(text || `request failed (${response.status})`));
    }

    return (await response.json()) as T;
  } catch (error) {
    if (error instanceof DOMException && error.name === "AbortError") {
      throw new Error("request timed out");
    }
    throw error instanceof Error ? error : new Error("request failed");
  } finally {
    clearTimeout(timeout);
  }
}

function deriveBrowserSnippet(client: McpClient): McpSnippet {
  const payload = client === "generic_stdio"
    ? {
        server: {
          name: "cortex-partner",
          command: "./scripts/run-cortex-mcp.sh",
          args: [],
        },
      }
    : {
        mcpServers: {
          "cortex-partner": {
            command: "./scripts/run-cortex-mcp.sh",
            args: [],
          },
        },
      };

  return {
    client,
    commandPath: "./scripts/run-cortex-mcp.sh",
    snippetJson: JSON.stringify(payload, null, 2),
    note: "Browser preview shows the recommended launcher command. Run the desktop shell to resolve local binary paths automatically.",
  };
}

function normalizeValidation(record: TauriCliEngineValidation | BrowserCliEngineValidationsResponse["validations"][number]): EngineValidation {
  return {
    validationId: record.validation_id,
    engineId: record.engine_id,
    validationLevel: record.validation_level,
    executableAvailable: record.executable_available,
    version: record.version ?? null,
    probeStatus: record.probe_status,
    promptStatus: "prompt_status" in record ? record.prompt_status : record.prompt_smoke_status,
    mutationGuardStatus: record.mutation_guard_status,
    latencyMs: record.latency_ms,
    createdAt: record.created_at,
  };
}

function normalizeTauriConfig(
  status: TauriConfigStatus,
  providerActionsRequired: number,
  engineActionsRequired: number,
): ConfigSummary {
  return {
    providerConfigExists: status.provider_config_exists,
    providerConfigValid: status.provider_config_valid,
    providerCount: status.provider_count,
    cliEngineConfigExists: status.cli_engine_config_exists,
    cliEngineConfigValid: status.cli_engine_config_valid,
    cliEngineCount: status.cli_engine_count,
    cliEngineWarnings: status.cli_engine_warnings,
    warnings: status.cli_engine_warnings,
    actionsRequired: providerActionsRequired + engineActionsRequired,
  };
}

function normalizeBrowserConfig(
  status: BrowserConfigStatusResponse,
  providerActionsRequired: number,
  engineActionsRequired: number,
): ConfigSummary {
  return {
    providerConfigExists: status.provider_config.loaded,
    providerConfigValid: status.provider_config.loaded,
    providerCount: status.provider_config.provider_count,
    cliEngineConfigExists: status.cli_engine_config.loaded,
    cliEngineConfigValid: status.cli_engine_config.loaded,
    cliEngineCount: status.cli_engine_config.engine_count,
    cliEngineWarnings: status.cli_engine_config.warnings,
    warnings: status.warnings,
    actionsRequired: providerActionsRequired + engineActionsRequired,
  };
}

function normalizeTauriSystem(status: TauriSystemStatus): SystemSummary {
  return {
    appName: "Cortex Partner Control Room",
    os: status.os,
    arch: status.arch,
    dataDir: status.data_dir,
    dbPath: status.db_path,
    dbExists: status.db_exists,
    providerConfigPath: status.provider_config_path,
    cliEngineConfigPath: status.cli_engine_config_path,
    cortexBinaryPath: status.cortex_binary_path ?? null,
    cortexMcpBinaryPath: status.cortex_mcp_binary_path ?? null,
  };
}

function normalizeBrowserSystem(status: BrowserStatusResponse): SystemSummary {
  return {
    appName: status.app,
    version: status.version,
    os: "browser-preview",
    dbPath: status.db_path,
    uptimeSeconds: status.uptime_seconds,
    featureFlags: status.feature_flags,
  };
}

function normalizeTauriModel(model: TauriProviderModelsResponse["providers"][number]["models"][number]) {
  return {
    modelId: model.model_id,
    supportsTools: model.supports_tools,
    quality: model.supports_tools ? "tool_ready" : "text_only",
    notes: model.tags.length > 0 ? model.tags.join(" · ") : undefined,
    className: model.class_name,
    tags: model.tags,
  };
}

function normalizeBrowserModel(model: BrowserProviderModelsResponse["providers"][number]["models"][number]) {
  return {
    modelId: model.model,
    supportsTools: model.quality !== "unsupported_tools",
    quality: model.quality,
    notes: model.deprecation_note ?? model.notes,
    tags: [],
  };
}

function normalizeMcpResourceSetting(setting: TauriMcpResourceSetting): McpResourceSetting {
  return {
    resourceUri: setting.resource_uri,
    label: setting.label,
    enabled: setting.enabled,
  };
}

function normalizeDynamicTool(record: TauriDynamicToolRecord | BrowserDynamicToolsResponse["tools"][number]): DynamicToolRecord {
  return {
    toolId: record.tool_id,
    displayName: record.display_name,
    description: record.description,
    category: record.category,
    safetyLevel: record.safety_level,
    enabledByDefault: record.enabled_by_default,
    enabled: record.enabled,
    mcpExposed: record.mcp_exposed,
    managementOrigin: record.management_origin,
    delegateToolId: record.delegate_tool_id,
  };
}

function identityKey(value: string | null | undefined): string {
  return (value ?? "")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "")
    .trim();
}

async function loadTauriSnapshot(client: McpClient): Promise<ControlRoomSnapshot> {
  const [
    systemStatus,
    configStatus,
    providers,
    setupProviders,
    cliEngines,
    setupCliEngines,
    providerModels,
    validations,
    dynamicTools,
    mcpResources,
    mcpResourceSettings,
    mcpSnippet,
    diagnostics,
  ] = await Promise.all([
    invoke<TauriSystemStatus>("get_system_status"),
    invoke<TauriConfigStatus>("get_config_status"),
    invoke<TauriProviderSummary[]>("list_providers"),
    invoke<TauriSetupProvidersResponse>("list_setup_providers"),
    invoke<TauriCliEngineSummary[]>("list_cli_engines"),
    invoke<TauriSetupCliEnginesResponse>("list_setup_cli_engines"),
    invoke<TauriProviderModelsResponse>("list_provider_models"),
    invoke<TauriCliEngineValidation[]>("get_cli_engine_validations", { limit: 25 }),
    invoke<TauriDynamicToolRecord[]>("list_dynamic_tools"),
    invoke<string[]>("list_mcp_resources"),
    invoke<TauriMcpResourceSetting[]>("list_mcp_resource_settings"),
    invoke<TauriMcpSnippet>("generate_mcp_config_snippet", { client }),
    invoke<unknown>("export_setup_diagnostics", { limit: 25 }),
  ]);

  const normalizedValidations = validations.map(normalizeValidation);
  const validationMap = new Map(normalizedValidations.map((entry) => [entry.engineId, entry]));
  const providerBaseMap = new Map(providers.map((entry) => [entry.provider_id, entry]));
  const providerSetupMap = new Map(setupProviders.providers.map((entry) => [entry.provider_id, entry]));
  const providerModelMap = new Map(providerModels.providers.map((entry) => [entry.provider_id, entry]));
  const engineBaseMap = new Map(cliEngines.map((entry) => [entry.engine_id, entry]));
  const engineSetupMap = new Map(setupCliEngines.engines.map((entry) => [entry.engine_id, entry]));
  const providerIds = new Set([...providerBaseMap.keys(), ...providerSetupMap.keys(), ...providerModelMap.keys()]);
  const engineIds = new Set([...engineBaseMap.keys(), ...engineSetupMap.keys()]);

  return {
    runtimeMode: "tauri",
    system: normalizeTauriSystem(systemStatus),
    config: normalizeTauriConfig(
      configStatus,
      setupProviders.summary.actions_required,
      setupCliEngines.summary.actions_required,
    ),
    providers: [...providerIds].map<ProviderRecord>((providerId) => {
      const base = providerBaseMap.get(providerId);
      const setup = providerSetupMap.get(providerId);
      const modelState = providerModelMap.get(providerId);

      return {
        providerId,
        displayName: modelState?.display_name ?? setup?.display_name ?? base?.display_name ?? providerId,
        kind: setup?.kind ?? base?.kind ?? "unknown",
        className: setup?.class ?? base?.class ?? "provider",
        baseUrl: setup?.base_url ?? base?.base_url ?? null,
        managementOrigin: setup?.management_origin ?? base?.management_origin ?? "builtin",
        enabled: setup?.enabled ?? base?.enabled ?? true,
        modelCount: modelState?.models.length ?? setup?.model_count ?? base?.model_count ?? 0,
        apiKeyEnv: setup?.api_key_env ?? base?.api_key_env ?? null,
        apiKeyPresent: setup?.api_key_present ?? base?.api_key_present ?? modelState?.key_present ?? false,
        apiKeySource: setup?.api_key_source ?? base?.api_key_source ?? "missing",
        status: setup?.status ?? (base?.enabled ? (base.api_key_present || !base.api_key_env ? "ready" : "missing_api_key") : "disabled"),
        setupHint: setup?.setup_hint,
        docsUrl: setup?.docs_url ?? null,
        exportCommandTemplate: setup?.export_command_template ?? undefined,
        models: modelState?.models.map(normalizeTauriModel) ?? [],
        selectedModel: modelState?.selected_model ?? null,
        autoModelEnabled: modelState?.auto_model_enabled ?? true,
        recommendedModel: modelState?.recommended_model ?? null,
        recommendationReason: modelState?.recommendation_reason ?? null,
        warnings: setup?.warnings ?? [],
      };
    }),
    cliEngines: [...engineIds].map<CliEngineRecord>((engineId) => {
      const base = engineBaseMap.get(engineId);
      const setup = engineSetupMap.get(engineId);

      return {
        engineId,
        displayName: setup?.display_name ?? base?.display_name ?? engineId,
        kind: setup?.kind ?? base?.kind ?? "unknown",
        enabled: setup?.enabled ?? base?.enabled ?? false,
        executable: setup?.executable ?? base?.executable ?? "unknown",
        mutationGuard: base?.mutation_guard ?? false,
        allowMutation: base?.allow_mutation ?? false,
        probeRequired: true,
        status: setup?.status ?? validationMap.get(engineId)?.probeStatus ?? "not_run",
        setupHint: setup?.setup_hint,
        probeCommand: setup?.probe_command_template,
        validationCommand: setup?.validation_command_template,
        promptValidationCommand: setup?.prompt_validation_command_template,
        warnings: setup?.warnings ?? [],
        validation: validationMap.get(engineId) ?? null,
      };
    }),
    dynamicTools: dynamicTools.map(normalizeDynamicTool),
    validations: normalizedValidations,
    mcpResources,
    mcpResourceSettings: mcpResourceSettings.map(normalizeMcpResourceSetting),
    mcpSnippet: {
      client: mcpSnippet.client,
      snippetJson: mcpSnippet.snippet_json,
      commandPath: mcpSnippet.command_path,
    },
    diagnostics,
  };
}

async function loadBrowserSnapshot(client: McpClient): Promise<ControlRoomSnapshot> {
  const [status, configStatus, providers, cliEngines, validations, setupProviders, setupCliEngines, providerModels, dynamicTools, mcpResources] = await Promise.all([
    requestJson<BrowserStatusResponse>("/api/status"),
    requestJson<BrowserConfigStatusResponse>("/api/config/status"),
    requestJson<BrowserProvidersResponse>("/api/providers"),
    requestJson<BrowserCliEnginesResponse>("/api/cli-engines"),
    requestJson<BrowserCliEngineValidationsResponse>("/api/cli-engines/validations"),
    requestJson<BrowserSetupProvidersResponse>("/api/setup/providers"),
    requestJson<BrowserSetupCliEnginesResponse>("/api/setup/cli-engines"),
    requestJson<BrowserProviderModelsResponse>("/api/models").catch(() => ({ providers: [] })),
    requestJson<BrowserDynamicToolsResponse>("/api/tools/dynamic").catch(() => ({ ok: true, tools: [] })),
    requestJson<BrowserMcpResourcesResponse>("/api/mcp/resources").catch(() => ({ ok: true, resources: [] })),
  ]);

  const normalizedValidations = validations.validations.map(normalizeValidation);
  const validationMap = new Map(normalizedValidations.map((entry) => [entry.engineId, entry]));
  const providerSetupMap = new Map(setupProviders.providers.map((entry) => [entry.provider_id, entry]));
  const providerBaseMap = new Map(providers.providers.map((entry) => [entry.provider_id, entry]));
  const providerModelMap = new Map(providerModels.providers.map((entry) => [entry.provider_id, entry]));
  const providerModelDisplayMap = new Map(
    providerModels.providers.map((entry) => [identityKey(entry.display_name), entry]),
  );
  const engineSetupMap = new Map(setupCliEngines.engines.map((entry) => [entry.engine_id, entry]));
  const engineBaseMap = new Map(cliEngines.engines.map((entry) => [entry.engine_id, entry]));

  const providerIds = new Set([...providerBaseMap.keys(), ...providerSetupMap.keys(), ...providerModelMap.keys()]);
  const engineIds = new Set([...engineBaseMap.keys(), ...engineSetupMap.keys()]);

  return {
    runtimeMode: "browser-preview",
    system: normalizeBrowserSystem(status),
    config: normalizeBrowserConfig(
      configStatus,
      setupProviders.summary.actions_required,
      setupCliEngines.summary.actions_required,
    ),
    providers: [...providerIds].map<ProviderRecord>((providerId) => {
      const base = providerBaseMap.get(providerId);
      const setup = providerSetupMap.get(providerId);
      const modelState = providerModelMap.get(providerId)
        ?? providerModelDisplayMap.get(identityKey(setup?.display_name ?? base?.display_name ?? providerId));

      return {
        providerId,
        displayName: modelState?.display_name ?? setup?.display_name ?? base?.display_name ?? providerId,
        kind: setup?.kind ?? base?.kind ?? "unknown",
        className: setup?.class ?? base?.class ?? "provider",
        baseUrl: setup?.base_url ?? base?.base_url ?? null,
        managementOrigin: setup?.management_origin ?? base?.management_origin ?? "builtin",
        enabled: setup?.enabled ?? base?.enabled ?? true,
        modelCount: modelState?.models.length ?? setup?.model_count ?? base?.model_count ?? 0,
        apiKeyEnv: setup?.api_key_env ?? base?.api_key_env ?? null,
        apiKeyPresent: setup?.api_key_present ?? base?.api_key_present ?? modelState?.key_present ?? false,
        apiKeySource: setup?.api_key_source ?? base?.api_key_source ?? "missing",
        status: setup?.status ?? "unknown",
        setupHint: setup?.setup_hint,
        docsUrl: setup?.docs_url ?? null,
        exportCommandTemplate: setup?.export_command_template ?? undefined,
        models: modelState?.models.map(normalizeBrowserModel) ?? [],
        selectedModel: modelState?.selected_model ?? null,
        autoModelEnabled: modelState?.auto_model_enabled ?? true,
        recommendedModel: modelState?.recommended_model ?? null,
        recommendationReason: modelState?.recommendation_reason ?? null,
        warnings: setup?.warnings ?? [],
      };
    }),
    cliEngines: [...engineIds].map<CliEngineRecord>((engineId) => {
      const base = engineBaseMap.get(engineId);
      const setup = engineSetupMap.get(engineId);
      const validation = validationMap.get(engineId) ?? null;

      return {
        engineId,
        displayName: setup?.display_name ?? base?.display_name ?? engineId,
        kind: setup?.kind ?? base?.kind ?? "unknown",
        enabled: setup?.enabled ?? base?.enabled ?? false,
        executable: setup?.executable ?? base?.executable ?? "unknown",
        mutationGuard: false,
        allowMutation: false,
        probeRequired: base?.probe_required ?? false,
        status: setup?.status ?? validation?.probeStatus ?? "not_run",
        setupHint: setup?.setup_hint,
        probeCommand: setup?.probe_command_template,
        validationCommand: setup?.validation_command_template,
        promptValidationCommand: setup?.prompt_validation_command_template,
        warnings: setup?.warnings ?? [],
        validation,
      };
    }),
    dynamicTools: dynamicTools.tools.map(normalizeDynamicTool),
    validations: normalizedValidations,
    mcpResources: mcpResources.resources.filter((resource) => resource.enabled).map((resource) => resource.resource_uri),
    mcpResourceSettings: mcpResources.resources.map((resource) => ({
      resourceUri: resource.resource_uri,
      label: resource.label,
      enabled: resource.enabled,
    })),
    mcpSnippet: deriveBrowserSnippet(client),
    diagnostics: {
      runtime_mode: "browser-preview",
      feature_flags: status.feature_flags,
      config_warnings: configStatus.warnings,
      provider_actions_required: setupProviders.summary.actions_required,
      cli_actions_required: setupCliEngines.summary.actions_required,
    },
  };
}

export async function loadControlRoom(client: McpClient): Promise<ControlRoomSnapshot> {
  return detectRuntimeMode() === "tauri"
    ? loadTauriSnapshot(client)
    : loadBrowserSnapshot(client);
}

export async function validateControlRoom(client: McpClient): Promise<ControlRoomSnapshot> {
  if (detectRuntimeMode() === "tauri") {
    await invoke<TauriConfigStatus>("validate_config");
  } else {
    await requestJson<BrowserConfigValidateResponse>("/api/config/validate", {
      method: "POST",
      body: JSON.stringify({}),
    });
  }
  return loadControlRoom(client);
}

export async function refreshValidationSnapshot(client: McpClient): Promise<ControlRoomSnapshot> {
  if (detectRuntimeMode() === "tauri") {
    await invoke<TauriCliEngineValidation[]>("refresh_validation_report", { limit: 25 });
  }
  return loadControlRoom(client);
}

export async function exportDiagnostics(client: McpClient, current: unknown): Promise<unknown> {
  if (detectRuntimeMode() === "tauri") {
    return invoke<unknown>("export_setup_diagnostics", { limit: 25 });
  }
  return current ?? (await loadBrowserSnapshot(client)).diagnostics;
}

export async function generateSnippet(client: McpClient): Promise<McpSnippet> {
  if (detectRuntimeMode() === "tauri") {
    const snippet = await invoke<TauriMcpSnippet>("generate_mcp_config_snippet", { client });
    return {
      client: snippet.client,
      snippetJson: snippet.snippet_json,
      commandPath: snippet.command_path,
    };
  }
  return deriveBrowserSnippet(client);
}

export async function setProviderSelectedModel(providerId: string, modelId: string | null): Promise<void> {
  if (detectRuntimeMode() === "tauri") {
    await invoke("set_provider_selected_model", { provider_id: providerId, model_id: modelId });
    return;
  }

  const path = `/api/models/${encodeURIComponent(providerId)}/selected`;
  if (modelId) {
    await requestJson(path, {
      method: "POST",
      body: JSON.stringify({ model_id: modelId }),
    });
    return;
  }

  await requestJson(path, { method: "DELETE" });
}

export async function setProviderAutoModel(providerId: string, enabled: boolean): Promise<void> {
  if (detectRuntimeMode() === "tauri") {
    await invoke("set_provider_auto_model", { provider_id: providerId, enabled });
    return;
  }

  await requestJson(`/api/models/${encodeURIComponent(providerId)}/auto`, {
    method: "POST",
    body: JSON.stringify({ enabled }),
  });
}

export async function setProviderEnabled(providerId: string, enabled: boolean): Promise<void> {
  if (detectRuntimeMode() === "tauri") {
    await invoke<TauriProviderEnabledMutation>("set_provider_enabled", { provider_id: providerId, enabled });
    return;
  }

  await requestJson(`/api/providers/${encodeURIComponent(providerId)}/enabled`, {
    method: "POST",
    body: JSON.stringify({ enabled }),
  });
}

export async function setCliEngineEnabled(engineId: string, enabled: boolean): Promise<void> {
  if (detectRuntimeMode() === "tauri") {
    await invoke<TauriCliEngineEnabledMutation>("set_cli_engine_enabled", { engine_id: engineId, enabled });
    return;
  }

  await requestJson(`/api/cli-engines/${encodeURIComponent(engineId)}/enabled`, {
    method: "POST",
    body: JSON.stringify({ enabled }),
  });
}

export async function setDynamicToolEnabled(toolId: string, enabled: boolean): Promise<void> {
  if (detectRuntimeMode() === "tauri") {
    await invoke<TauriDynamicToolMutation>("set_dynamic_tool_enabled", { tool_id: toolId, enabled });
    return;
  }

  await requestJson(`/api/tools/dynamic/${encodeURIComponent(toolId)}/enabled`, {
    method: "POST",
    body: JSON.stringify({ enabled }),
  });
}

export async function upsertDynamicToolDefinition(definition: DynamicToolDefinitionDraft): Promise<void> {
  const payload = {
    tool_id: definition.toolId,
    display_name: definition.displayName,
    description: definition.description,
    category: definition.category,
    delegate_tool_id: definition.delegateToolId,
    enabled_by_default: definition.enabledByDefault,
  };

  if (detectRuntimeMode() === "tauri") {
    await invoke<TauriDynamicToolDefinitionMutation>("upsert_dynamic_tool_definition", { definition: payload });
    return;
  }

  await requestJson("/api/tools/dynamic", {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export async function deleteDynamicToolDefinition(toolId: string): Promise<void> {
  if (detectRuntimeMode() === "tauri") {
    await invoke<TauriDynamicToolDefinitionMutation>("delete_dynamic_tool_definition", { tool_id: toolId });
    return;
  }

  await requestJson(`/api/tools/dynamic/${encodeURIComponent(toolId)}`, {
    method: "DELETE",
  });
}

export async function upsertProviderDefinition(definition: ProviderDefinitionDraft): Promise<void> {
  const payload = {
    provider_id: definition.providerId,
    display_name: definition.displayName,
    base_url: definition.baseUrl,
    api_key_env: definition.apiKeyEnv,
    model_ids: definition.modelIds,
    class: definition.className,
    supports_tools: definition.supportsTools,
  };

  if (detectRuntimeMode() === "tauri") {
    await invoke("upsert_provider_definition", { definition: payload });
    return;
  }

  await requestJson("/api/providers", {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export async function deleteProviderDefinition(providerId: string): Promise<void> {
  if (detectRuntimeMode() === "tauri") {
    await invoke("delete_provider_definition", { provider_id: providerId });
    return;
  }

  await requestJson(`/api/providers/${encodeURIComponent(providerId)}`, {
    method: "DELETE",
  });
}

export async function setProviderApiKey(providerId: string, apiKey: string): Promise<void> {
  if (detectRuntimeMode() === "tauri") {
    await invoke("set_provider_api_key", { provider_id: providerId, api_key: apiKey });
    return;
  }

  await requestJson(`/api/providers/${encodeURIComponent(providerId)}/secret`, {
    method: "POST",
    body: JSON.stringify({ api_key: apiKey }),
  });
}

export async function deleteProviderApiKey(providerId: string): Promise<void> {
  if (detectRuntimeMode() === "tauri") {
    await invoke("delete_provider_api_key", { provider_id: providerId });
    return;
  }

  await requestJson(`/api/providers/${encodeURIComponent(providerId)}/secret`, {
    method: "DELETE",
  });
}

export async function setMcpResourceEnabled(resourceUri: string, enabled: boolean): Promise<void> {
  if (detectRuntimeMode() === "tauri") {
    await invoke("set_mcp_resource_enabled", { resource_uri: resourceUri, enabled });
    return;
  }

  await requestJson("/api/mcp/resources/enabled", {
    method: "POST",
    body: JSON.stringify({ resource_uri: resourceUri, enabled }),
  });
}

export function runtimeLabel(runtimeMode: RuntimeMode): string {
  return runtimeMode === "tauri" ? "Tauri desktop" : "Browser preview";
}