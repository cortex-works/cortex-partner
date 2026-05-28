import type {
  ApiErrorShape,
  BenchmarkCompareResponse,
  BenchmarkPartnersResponse,
  BenchmarkRecommendRequest,
  BenchmarkRecommendResponse,
  CacheRefreshResponse,
  CacheStatusResponse,
  CliEngineValidationsResponse,
  CliEnginesResponse,
  ConfigStatusResponse,
  ConfigValidateResponse,
  ContextIngestResponse,
  ContextQueryResponse,
  MatchmakerPlanRequest,
  MatchmakerPlanResponse,
  MixedModeCreatePlanRequest,
  MixedModeCreatePlanResponse,
  MixedModePlanDetail,
  MixedModePlansResponse,
  PlanExecuteRequest,
  PlanExecuteResponse,
  ProviderDefinitionInput,
  ProviderDefinitionMutationResponse,
  ProviderEnabledMutationResponse,
  ProvidersResponse,
  ProviderSelectedModelMutationResponse,
  ProviderSecretMutationResponse,
  ProviderAutoModelMutationResponse,
  SetupActionResponse,
  SetupCliEnginesResponse,
  SetupProvidersResponse,
  StatusResponse,
  AlphaDemoDataClearResponse,
  AlphaDemoDataSeedResponse,
  AlphaDemoDataStatusResponse,
  AlphaDemoFlowCreatePlanResponse,
  AlphaDemoFlowExecuteMockResponse,
  AlphaDemoFlowPreviewResponse,
  AlphaReportResponse,
  AlphaStatusResponse,
  ToolsResponse,
  DynamicToolDefinitionInput,
  DynamicToolDefinitionMutationResponse,
  DynamicToolEnabledMutationResponse,
  DynamicToolsResponse,
  PartnerPlannerGuardrails,
  PartnerBudgetResponse,
  PartnerPlanResponse,
  PartnerRouteResponse,
  ProviderModelsResponse,
  RoutingPlanResponse,
  TokenReportResponse,
  ParityResponse,
  SnapshotStoreStatus,
  SnapshotRecentResponse,
  SnapshotReadResult,
  WorkflowId,
} from "./types";
import { capText, redactSecretLikeText } from "./safety";

const DEFAULT_TIMEOUT_MS = 5000;

export class DashboardApiError extends Error {
  constructor(message: string, readonly status?: number) {
    super(message);
    this.name = "DashboardApiError";
  }
}

function compactErrorMessage(raw: string): string {
  const trimmed = raw.replace(/\s+/g, " ").trim();
  return capText(redactSecretLikeText(trimmed), 220);
}

function extractErrorMessageFromPayload(payload: unknown): string | null {
  if (!payload || typeof payload !== "object") {
    return null;
  }

  const maybe = payload as ApiErrorShape;
  if (typeof maybe.error === "string" && maybe.error.trim().length > 0) {
    return maybe.error;
  }
  if (typeof maybe.message === "string" && maybe.message.trim().length > 0) {
    return maybe.message;
  }
  return null;
}

function safeJsonParse(text: string): { ok: true; value: unknown } | { ok: false } {
  if (!text.trim()) {
    return { ok: true, value: {} };
  }
  try {
    return { ok: true, value: JSON.parse(text) as unknown };
  } catch {
    return { ok: false };
  }
}

async function requestJson<T>(path: string, init?: RequestInit): Promise<T> {
  const controller = new AbortController();
  const timeout = setTimeout(() => controller.abort(), DEFAULT_TIMEOUT_MS);

  try {
    const response = await fetch(path, {
      ...init,
      headers: {
        "content-type": "application/json",
        ...(init?.headers ?? {}),
      },
      signal: controller.signal,
    });

    const text = await response.text();
    const parsed = safeJsonParse(text);

    if (!response.ok) {
      const payloadMessage = parsed.ok ? extractErrorMessageFromPayload(parsed.value) : null;
      const fallbackMessage = text.trim() || `request failed (${response.status})`;
      const message = payloadMessage ?? fallbackMessage;
      throw new DashboardApiError(compactErrorMessage(message), response.status);
    }

    if (!parsed.ok) {
      throw new DashboardApiError("invalid JSON response", response.status);
    }

    return parsed.value as T;
  } catch (error) {
    if (error instanceof DashboardApiError) {
      throw error;
    }
    if (error instanceof DOMException && error.name === "AbortError") {
      throw new DashboardApiError("request timed out");
    }
    const message = error instanceof Error ? error.message : "request failed";
    throw new DashboardApiError(compactErrorMessage(message));
  } finally {
    clearTimeout(timeout);
  }
}

export function getStatus(): Promise<StatusResponse> {
  return requestJson<StatusResponse>("/api/status");
}

export function getConfigStatus(): Promise<ConfigStatusResponse> {
  return requestJson<ConfigStatusResponse>("/api/config/status");
}

export function getProviders(): Promise<ProvidersResponse> {
  return requestJson<ProvidersResponse>("/api/providers");
}

export function postProviderDefinition(
  input: ProviderDefinitionInput,
): Promise<ProviderDefinitionMutationResponse> {
  return requestJson<ProviderDefinitionMutationResponse>("/api/providers", {
    method: "POST",
    body: JSON.stringify(input),
  });
}

export function deleteProviderDefinition(
  providerId: string,
): Promise<ProviderDefinitionMutationResponse> {
  return requestJson<ProviderDefinitionMutationResponse>(
    `/api/providers/${encodeURIComponent(providerId)}`,
    { method: "DELETE" },
  );
}

export function postProviderEnabled(
  providerId: string,
  enabled: boolean,
): Promise<ProviderEnabledMutationResponse> {
  return requestJson<ProviderEnabledMutationResponse>(
    `/api/providers/${encodeURIComponent(providerId)}/enabled`,
    {
      method: "POST",
      body: JSON.stringify({ enabled }),
    },
  );
}

export function postProviderSecret(
  providerId: string,
  apiKey: string,
): Promise<ProviderSecretMutationResponse> {
  return requestJson<ProviderSecretMutationResponse>(
    `/api/providers/${encodeURIComponent(providerId)}/secret`,
    {
      method: "POST",
      body: JSON.stringify({ api_key: apiKey }),
    },
  );
}

export function deleteProviderSecret(
  providerId: string,
): Promise<ProviderSecretMutationResponse> {
  return requestJson<ProviderSecretMutationResponse>(
    `/api/providers/${encodeURIComponent(providerId)}/secret`,
    { method: "DELETE" },
  );
}

export function getCliEngines(): Promise<CliEnginesResponse> {
  return requestJson<CliEnginesResponse>("/api/cli-engines");
}

export function getCliEngineValidations(): Promise<CliEngineValidationsResponse> {
  return requestJson<CliEngineValidationsResponse>("/api/cli-engines/validations");
}

export function getTools(): Promise<ToolsResponse> {
  return requestJson<ToolsResponse>("/api/tools");
}

export function getCacheStatus(): Promise<CacheStatusResponse> {
  return requestJson<CacheStatusResponse>("/api/cache/status");
}

export function postConfigValidate(): Promise<ConfigValidateResponse> {
  return requestJson<ConfigValidateResponse>("/api/config/validate", {
    method: "POST",
    body: JSON.stringify({}),
  });
}

export function postCacheRefresh(): Promise<CacheRefreshResponse> {
  return requestJson<CacheRefreshResponse>("/api/cache/refresh", {
    method: "POST",
    body: JSON.stringify({}),
  });
}

export function getSetupProviders(): Promise<SetupProvidersResponse> {
  return requestJson<SetupProvidersResponse>("/api/setup/providers");
}

export function getSetupCliEngines(): Promise<SetupCliEnginesResponse> {
  return requestJson<SetupCliEnginesResponse>("/api/setup/cli-engines");
}

export function postSetupConfigValidate(): Promise<SetupActionResponse> {
  return requestJson<SetupActionResponse>("/api/setup/config/validate", {
    method: "POST",
    body: JSON.stringify({}),
  });
}

export function postSetupCliProbe(engineId: string): Promise<SetupActionResponse> {
  return requestJson<SetupActionResponse>("/api/setup/cli-engines/probe", {
    method: "POST",
    body: JSON.stringify({ engine_id: engineId }),
  });
}

export function postSetupCacheRefresh(): Promise<SetupActionResponse> {
  return requestJson<SetupActionResponse>("/api/setup/cache/refresh", {
    method: "POST",
    body: JSON.stringify({}),
  });
}

export function getBenchmarkPartners(): Promise<BenchmarkPartnersResponse> {
  return requestJson<BenchmarkPartnersResponse>("/api/benchmarks/partners");
}

export function getBenchmarkCompare(taskRole: string): Promise<BenchmarkCompareResponse> {
  const encoded = encodeURIComponent(taskRole);
  return requestJson<BenchmarkCompareResponse>(`/api/benchmarks/compare?task_role=${encoded}`);
}

export function postBenchmarkRecommend(
  input: BenchmarkRecommendRequest,
): Promise<BenchmarkRecommendResponse> {
  return requestJson<BenchmarkRecommendResponse>("/api/benchmarks/recommend", {
    method: "POST",
    body: JSON.stringify(input),
  });
}

export function postMatchmakerPlan(
  input: MatchmakerPlanRequest,
): Promise<MatchmakerPlanResponse> {
  return requestJson<MatchmakerPlanResponse>("/api/matchmaker/plan", {
    method: "POST",
    body: JSON.stringify(input),
  });
}

export function postMatchmakerCreatePlan(
  input: MixedModeCreatePlanRequest,
): Promise<MixedModeCreatePlanResponse> {
  return requestJson<MixedModeCreatePlanResponse>("/api/matchmaker/create-plan", {
    method: "POST",
    body: JSON.stringify(input),
  });
}

export function getMatchmakerPlans(): Promise<MixedModePlansResponse> {
  return requestJson<MixedModePlansResponse>("/api/matchmaker/plans");
}

export function getMatchmakerPlan(planId: string): Promise<MixedModePlanDetail> {
  return requestJson<MixedModePlanDetail>(`/api/matchmaker/plans/${encodeURIComponent(planId)}`);
}

export function postMatchmakerPlanCancel(planId: string): Promise<{ ok: boolean; message: string }> {
  return requestJson<{ ok: boolean; message: string }>(
    `/api/matchmaker/plans/${encodeURIComponent(planId)}/cancel`,
    { method: "POST", body: JSON.stringify({}) },
  );
}

export function postMatchmakerPlanExecute(
  planId: string,
  input: PlanExecuteRequest,
): Promise<PlanExecuteResponse> {
  return requestJson<PlanExecuteResponse>(
    `/api/matchmaker/plans/${encodeURIComponent(planId)}/execute`,
    { method: "POST", body: JSON.stringify(input) },
  );
}

export function getAlphaStatus(): Promise<AlphaStatusResponse> {
  return requestJson<AlphaStatusResponse>("/api/alpha/status");
}

export function getAlphaReport(): Promise<AlphaReportResponse> {
  return requestJson<AlphaReportResponse>("/api/alpha/report");
}

export function getAlphaDemoDataStatus(): Promise<AlphaDemoDataStatusResponse> {
  return requestJson<AlphaDemoDataStatusResponse>("/api/alpha/demo-data/status");
}

export function postAlphaSeedDemoData(): Promise<AlphaDemoDataSeedResponse> {
  return requestJson<AlphaDemoDataSeedResponse>("/api/alpha/demo-data/seed", {
    method: "POST",
  });
}

export function postAlphaClearDemoData(): Promise<AlphaDemoDataClearResponse> {
  return requestJson<AlphaDemoDataClearResponse>("/api/alpha/demo-data/clear", {
    method: "POST",
  });
}

export function postAlphaDemoFlowPreview(): Promise<AlphaDemoFlowPreviewResponse> {
  return requestJson<AlphaDemoFlowPreviewResponse>(
    "/api/alpha/demo-flow/preview",
    { method: "POST" },
  );
}

export function postAlphaDemoFlowCreatePlan(): Promise<AlphaDemoFlowCreatePlanResponse> {
  return requestJson<AlphaDemoFlowCreatePlanResponse>(
    "/api/alpha/demo-flow/create-plan",
    { method: "POST" },
  );
}

export function postAlphaDemoFlowExecuteMock(input?: {
  plan_id?: string;
}): Promise<AlphaDemoFlowExecuteMockResponse> {
  return requestJson<AlphaDemoFlowExecuteMockResponse>(
    "/api/alpha/demo-flow/execute-mock",
    { method: "POST", body: JSON.stringify(input) },
  );
}

export function getModels(): Promise<ProviderModelsResponse> {
  return requestJson<ProviderModelsResponse>("/api/models").catch(() => ({ ok: true, providers: [] }));
}

export function postProviderSelectedModel(
  providerId: string,
  modelId: string,
): Promise<ProviderSelectedModelMutationResponse> {
  return requestJson<ProviderSelectedModelMutationResponse>(
    `/api/models/${encodeURIComponent(providerId)}/selected`,
    {
      method: "POST",
      body: JSON.stringify({ model_id: modelId }),
    },
  );
}

export function deleteProviderSelectedModel(
  providerId: string,
): Promise<ProviderSelectedModelMutationResponse> {
  return requestJson<ProviderSelectedModelMutationResponse>(
    `/api/models/${encodeURIComponent(providerId)}/selected`,
    { method: "DELETE" },
  );
}

export function postProviderAutoModel(
  providerId: string,
  enabled: boolean,
): Promise<ProviderAutoModelMutationResponse> {
  return requestJson<ProviderAutoModelMutationResponse>(
    `/api/models/${encodeURIComponent(providerId)}/auto`,
    {
      method: "POST",
      body: JSON.stringify({ enabled }),
    },
  );
}

export function getDynamicTools(): Promise<DynamicToolsResponse> {
  return requestJson<DynamicToolsResponse>("/api/tools/dynamic").catch(() => ({ ok: true, tools: [] }));
}

export function postDynamicToolEnabled(
  toolId: string,
  enabled: boolean,
): Promise<DynamicToolEnabledMutationResponse> {
  return requestJson<DynamicToolEnabledMutationResponse>(
    `/api/tools/dynamic/${encodeURIComponent(toolId)}/enabled`,
    {
      method: "POST",
      body: JSON.stringify({ enabled }),
    },
  );
}

export function postDynamicToolDefinition(
  input: DynamicToolDefinitionInput,
): Promise<DynamicToolDefinitionMutationResponse> {
  return requestJson<DynamicToolDefinitionMutationResponse>("/api/tools/dynamic", {
    method: "POST",
    body: JSON.stringify(input),
  });
}

export function deleteDynamicToolDefinition(
  toolId: string,
): Promise<DynamicToolDefinitionMutationResponse> {
  return requestJson<DynamicToolDefinitionMutationResponse>(
    `/api/tools/dynamic/${encodeURIComponent(toolId)}`,
    { method: "DELETE" },
  );
}

export function getRoutingPlan(params: string): Promise<RoutingPlanResponse> {
  return requestJson<RoutingPlanResponse>(`/api/partner/${params}`).catch(() => ({ ok: true }));
}

function partnerPlannerPath(
  endpoint: "plan" | "budget" | "route",
  workflow: WorkflowId | string,
  guardrails?: PartnerPlannerGuardrails,
): string {
  const queryParts = [`workflow=${encodeURIComponent(String(workflow))}`];

  if (guardrails) {
    for (const [key, value] of Object.entries(guardrails)) {
      if (value === undefined || value === null || Number.isNaN(value)) {
        continue;
      }
      queryParts.push(`${encodeURIComponent(key)}=${encodeURIComponent(String(value))}`);
    }
  }

  return `/api/partner/${endpoint}?${queryParts.join("&")}`;
}

export function getPartnerPlan(
  workflow: WorkflowId | string,
  guardrails?: PartnerPlannerGuardrails,
): Promise<PartnerPlanResponse> {
  return requestJson<PartnerPlanResponse>(partnerPlannerPath("plan", workflow, guardrails));
}
export function getPartnerBudget(
  workflow: WorkflowId | string,
  guardrails?: PartnerPlannerGuardrails,
): Promise<PartnerBudgetResponse> {
  return requestJson<PartnerBudgetResponse>(partnerPlannerPath("budget", workflow, guardrails));
}
export function getPartnerRoute(
  workflow: WorkflowId | string,
  guardrails?: PartnerPlannerGuardrails,
): Promise<PartnerRouteResponse> {
  return requestJson<PartnerRouteResponse>(partnerPlannerPath("route", workflow, guardrails));
}
export function postContextIngest(
  workflow: WorkflowId | string,
  projectId: string,
  guardrails?: PartnerPlannerGuardrails,
): Promise<ContextIngestResponse> {
  return requestJson<ContextIngestResponse>("/api/context/ingest", {
    method: "POST",
    body: JSON.stringify({
      workflow,
      project_id: projectId,
      ...guardrails,
    }),
  });
}
export function getContextQuery(
  projectId: string,
  text: string,
  limit = 5,
): Promise<ContextQueryResponse> {
  const params = new URLSearchParams({
    project_id: projectId,
    text,
    limit: String(limit),
  });
  return requestJson<ContextQueryResponse>(`/api/context/query?${params.toString()}`);
}
export function getTokenReport(): Promise<TokenReportResponse> {
  return requestJson<TokenReportResponse>("/api/partner/token-report").catch(() => ({ ok: true }));
}
export function getProviderParity(): Promise<ParityResponse> {
  return requestJson<ParityResponse>("/api/partner/provider-parity").catch(() => ({ ok: true }));
}

export function getSnapshotStatus(): Promise<SnapshotStoreStatus> {
  return requestJson<SnapshotStoreStatus>("/api/tools/snapshots/status");
}

export function getSnapshotRecent(limit?: number): Promise<SnapshotRecentResponse> {
  const q = limit !== undefined ? `?limit=${encodeURIComponent(limit)}` : "";
  return requestJson<SnapshotRecentResponse>(`/api/tools/snapshots/recent${q}`);
}

export function getSnapshotRead(id: string): Promise<SnapshotReadResult> {
  return requestJson<SnapshotReadResult>(`/api/tools/snapshots/read?id=${encodeURIComponent(id)}`);
}
