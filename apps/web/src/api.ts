import type {
  ApiErrorShape,
  CacheRefreshResponse,
  CacheStatusResponse,
  CliEngineValidationsResponse,
  CliEnginesResponse,
  ConfigStatusResponse,
  ConfigValidateResponse,
  ProvidersResponse,
  StatusResponse,
  ToolsResponse,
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
    const json = text ? (JSON.parse(text) as unknown) : {};

    if (!response.ok) {
      const err = json as ApiErrorShape;
      const message = err.error ?? err.message ?? `request failed (${response.status})`;
      throw new DashboardApiError(compactErrorMessage(message), response.status);
    }

    return json as T;
  } catch (error) {
    if (error instanceof DashboardApiError) {
      throw error;
    }
    if (error instanceof DOMException && error.name === "AbortError") {
      throw new DashboardApiError("request timed out");
    }
    throw new DashboardApiError("request failed");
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
