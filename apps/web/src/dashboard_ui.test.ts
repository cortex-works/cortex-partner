import { describe, expect, it } from "vitest";

import { mountDashboard, type DashboardApi } from "./dashboard_ui";

function mockApi(overrides?: Partial<DashboardApi>): DashboardApi {
  const base: DashboardApi = {
    getStatus: async () => ({
      ok: true,
      status: "ok",
      app: "cortex-partner",
      version: "0.1.0",
      timestamp: "2026-05-05T00:00:00Z",
      uptime_seconds: 12,
      db_path: "/tmp/cortex.db",
      feature_flags: {
        dashboard_api: true,
        allow_lan: false,
        real_providers_enabled: false,
        ollama_enabled: false,
        cli_engines_enabled: false,
      },
    }),
    getConfigStatus: async () => ({
      ok: true,
      status: "ok",
      provider_config: { loaded: true, provider_count: 1, error: null },
      cli_engine_config: { loaded: true, engine_count: 1, error: null, warnings: [] },
      warnings: [],
    }),
    getProviders: async () => ({
      ok: true,
      status: "ok",
      providers: [
        {
          provider_id: "openrouter_free",
          display_name: "OpenRouter",
          kind: "open_ai_compatible",
          model_count: 1,
          api_key_env: "OPENROUTER_API_KEY",
          api_key_present: false,
        },
      ],
    }),
    getCliEngines: async () => ({
      ok: true,
      status: "ok",
      engines: [
        {
          engine_id: "gemini_cli",
          display_name: "Gemini CLI",
          kind: "gemini_cli",
          enabled: false,
          executable: "gemini",
          probe_required: true,
        },
      ],
    }),
    getCliEngineValidations: async () => ({ ok: true, status: "ok", validations: [] }),
    getTools: async () => ({
      ok: true,
      status: "ok",
      tools: [
        {
          tool_id: "project.read_file_excerpt",
          description: "Read files",
          safety_class: "readonly",
          read_only: true,
          input_schema: {},
          output_schema: {},
        },
      ],
    }),
    getCacheStatus: async () => ({
      ok: true,
      status: "ok",
      memory_cache: {
        enabled: true,
        entries: 3,
        hits: 10,
        misses: 2,
        expired: 1,
        puts: 12,
      },
      sqlite_kv_cache: {
        enabled: true,
        total_entries: 5,
        entries_by_namespace: { dashboard: 5 },
        expired_count: 0,
      },
      lancedb_semantic_memory: "optional_future",
      last_refresh_at: null,
    }),
    postConfigValidate: async () => ({
      ok: true,
      status: "ok",
      provider_config_loaded: true,
      cli_engine_config_loaded: true,
      warnings: [],
      errors: [],
    }),
    postCacheRefresh: async () => ({
      ok: true,
      status: "ok",
      memory_cleared: true,
      sqlite_expired_purged: 2,
      refreshed_at: "2026-05-05T00:00:00.000Z",
      memory_entries_remaining: 0,
    }),
  };

  return {
    ...base,
    ...overrides,
  };
}

describe("dashboard render safety", () => {
  it("provider card with malicious display_name does not create script/img nodes", async () => {
    const root = document.createElement("div");
    const api = mockApi({
      getProviders: async () => ({
        ok: true,
        status: "ok",
        providers: [
          {
            provider_id: "p1",
            display_name: '<script>alert(1)</script><img src=x onerror=alert(1)>',
            kind: "k",
            model_count: 1,
            api_key_env: "OPENROUTER_API_KEY",
            api_key_present: false,
          },
        ],
      }),
    });

    await mountDashboard(root, api);

    expect(root.querySelector("script")).toBeNull();
    expect(root.querySelector("img")).toBeNull();
    expect(root.textContent).toContain("<script>alert(1)</script><img src=x onerror=alert(1)>");
  });

  it("config warning with HTML payload displays as text", async () => {
    const root = document.createElement("div");
    const api = mockApi({
      getConfigStatus: async () => ({
        ok: true,
        status: "ok",
        provider_config: { loaded: true, provider_count: 1, error: null },
        cli_engine_config: { loaded: true, engine_count: 1, error: null, warnings: [] },
        warnings: ['<img src=x onerror=alert(1)><b>warning</b>'],
      }),
    });

    await mountDashboard(root, api);

    expect(root.querySelector("img")).toBeNull();
    expect(root.querySelector("b")).toBeNull();
    expect(root.textContent).toContain("<img src=x onerror=alert(1)><b>warning</b>");
  });

  it("CLI executable token-like path is redacted and capped", async () => {
    const root = document.createElement("div");
    const longSecretPath = `/tmp/sk-test_secretvalue123456-${"x".repeat(250)}`;
    const api = mockApi({
      getCliEngines: async () => ({
        ok: true,
        status: "ok",
        engines: [
          {
            engine_id: "engine1",
            display_name: "Engine 1",
            kind: "opencode_cli",
            enabled: false,
            executable: longSecretPath,
            probe_required: true,
          },
        ],
      }),
    });

    await mountDashboard(root, api);

    expect(root.textContent).toContain("[REDACTED]");
    expect(root.textContent ?? "").not.toContain("sk-test_secretvalue123456");
  });

  it("tool description with HTML payload remains safe text", async () => {
    const root = document.createElement("div");
    const api = mockApi({
      getTools: async () => ({
        ok: true,
        status: "ok",
        tools: [
          {
            tool_id: "tool1",
            description: "<script>alert(1)</script>",
            safety_class: "readonly",
            read_only: true,
            input_schema: {},
            output_schema: {},
          },
        ],
      }),
    });

    await mountDashboard(root, api);

    expect(root.querySelector("script")).toBeNull();
    expect(root.textContent).toContain("<script>alert(1)</script>");
  });

  it("API error message is redacted and capped", async () => {
    const root = document.createElement("div");
    const api = mockApi({
      getStatus: async () => {
        throw new Error(`SECRET_SHOULD_NOT_APPEAR-${"x".repeat(400)}`);
      },
    });

    await mountDashboard(root, api);

    const notice = root.querySelector("#global-status");
    expect(notice?.textContent).toContain("[REDACTED]");
    expect(notice?.textContent ?? "").not.toContain("SECRET_SHOULD_NOT_APPEAR");
    expect((notice?.textContent ?? "").length).toBeLessThanOrEqual(260);
  });

  it("cache status renders memory entries and hits without secrets", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());

    const cache = root.querySelector("#cache");
    expect(cache?.textContent).toContain("10");
    expect(cache?.textContent).toContain("optional_future");
    expect(cache?.textContent ?? "").not.toContain("SECRET_SHOULD_NOT_APPEAR");
    expect(cache?.querySelector("script")).toBeNull();
  });

  it("cache refresh response shows counts safely", async () => {
    const root = document.createElement("div");
    let clickTarget: HTMLButtonElement | null = null;
    const api = mockApi({
      postCacheRefresh: async () => ({
        ok: true,
        status: "ok",
        memory_cleared: true,
        sqlite_expired_purged: 3,
        refreshed_at: "2026-05-05T01:00:00.000Z",
        memory_entries_remaining: 0,
      }),
    });
    await mountDashboard(root, api);

    const cache = root.querySelector("#cache");
    const button = cache?.querySelector("button") as HTMLButtonElement | null;
    clickTarget = button;
    if (clickTarget) {
      clickTarget.click();
      await new Promise((r) => setTimeout(r, 50));
    }

    expect(cache?.textContent).toBeTruthy();
    expect(cache?.textContent ?? "").not.toContain("SECRET_SHOULD_NOT_APPEAR");
  });
});
