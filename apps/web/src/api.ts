import type { ApiErrorShape, StatusResponse } from "./types";

const DEFAULT_TIMEOUT_MS = 5000;

export class DashboardApiError extends Error {
  constructor(message: string, readonly status?: number) {
    super(message);
    this.name = "DashboardApiError";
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
    const json = text ? (JSON.parse(text) as unknown) : {};

    if (!response.ok) {
      const err = json as ApiErrorShape;
      throw new DashboardApiError(
        err.error ?? err.message ?? `request failed (${response.status})`,
        response.status,
      );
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
