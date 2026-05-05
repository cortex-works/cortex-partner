export interface FeatureFlags {
  dashboard_api: boolean;
  allow_lan: boolean;
  real_providers_enabled: boolean;
  ollama_enabled: boolean;
  cli_engines_enabled: boolean;
}

export interface StatusResponse {
  ok: boolean;
  status: string;
  app: string;
  version: string;
  timestamp: string;
  uptime_seconds: number;
  db_path: string;
  feature_flags: FeatureFlags;
}

export interface ApiErrorShape {
  ok?: boolean;
  status?: string;
  error?: string;
  message?: string;
}
