export type RuntimeMode = "tauri" | "browser-preview";

export type ControlRoomView = "overview" | "providers" | "engines" | "tools" | "mcp" | "diagnostics";

export type McpClient = "claude_desktop" | "generic_stdio";

export interface SystemSummary {
  appName: string;
  version?: string;
  os?: string;
  arch?: string;
  dataDir?: string;
  dbPath?: string;
  dbExists?: boolean;
  providerConfigPath?: string;
  cliEngineConfigPath?: string;
  cortexBinaryPath?: string | null;
  cortexMcpBinaryPath?: string | null;
  uptimeSeconds?: number;
  featureFlags?: Record<string, boolean>;
}

export interface ConfigSummary {
  providerConfigExists: boolean;
  providerConfigValid: boolean;
  providerCount: number;
  cliEngineConfigExists: boolean;
  cliEngineConfigValid: boolean;
  cliEngineCount: number;
  cliEngineWarnings: string[];
  warnings: string[];
  actionsRequired: number;
}

export interface EngineValidation {
  validationId: string;
  engineId: string;
  validationLevel: string;
  executableAvailable: boolean;
  version?: string | null;
  probeStatus: string;
  promptStatus: string;
  mutationGuardStatus: string;
  latencyMs: number;
  createdAt: string;
}

export interface ProviderModelOption {
  modelId: string;
  supportsTools: boolean;
  quality?: string;
  notes?: string;
  className?: string;
  tags: string[];
}

export interface ProviderRecord {
  providerId: string;
  displayName: string;
  kind: string;
  className: string;
  baseUrl?: string | null;
  managementOrigin: string;
  enabled: boolean;
  modelCount: number;
  apiKeyEnv?: string | null;
  apiKeyPresent: boolean;
  apiKeySource?: string;
  status: string;
  setupHint?: string;
  docsUrl?: string | null;
  exportCommandTemplate?: string;
  models: ProviderModelOption[];
  selectedModel?: string | null;
  autoModelEnabled?: boolean;
  recommendedModel?: string | null;
  recommendationReason?: string | null;
  warnings: string[];
}

export interface ProviderDefinitionDraft {
  providerId: string;
  displayName: string;
  baseUrl: string;
  apiKeyEnv: string;
  modelIds: string[];
  className: string;
  supportsTools: boolean;
}

export interface McpResourceSetting {
  resourceUri: string;
  label: string;
  enabled: boolean;
}

export interface DynamicToolRecord {
  toolId: string;
  displayName: string;
  description: string;
  category: string;
  safetyLevel: string;
  enabledByDefault: boolean;
  enabled: boolean;
  mcpExposed: boolean;
  managementOrigin: string;
  delegateToolId: string;
}

export interface DynamicToolDefinitionDraft {
  toolId: string;
  displayName: string;
  description: string;
  category: string;
  delegateToolId: string;
  enabledByDefault: boolean;
}

export interface CliEngineRecord {
  engineId: string;
  displayName: string;
  kind: string;
  enabled: boolean;
  executable: string;
  mutationGuard: boolean;
  allowMutation: boolean;
  probeRequired: boolean;
  status: string;
  setupHint?: string;
  probeCommand?: string;
  validationCommand?: string;
  promptValidationCommand?: string;
  warnings: string[];
  validation?: EngineValidation | null;
}

export interface McpSnippet {
  client: McpClient;
  snippetJson: string;
  commandPath: string;
  note?: string;
}

export interface ControlRoomSnapshot {
  runtimeMode: RuntimeMode;
  system: SystemSummary;
  config: ConfigSummary;
  providers: ProviderRecord[];
  cliEngines: CliEngineRecord[];
  dynamicTools: DynamicToolRecord[];
  validations: EngineValidation[];
  mcpResources: string[];
  mcpResourceSettings: McpResourceSetting[];
  mcpSnippet: McpSnippet | null;
  diagnostics: unknown;
}