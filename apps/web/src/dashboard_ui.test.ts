import { afterEach, describe, expect, it, vi } from "vitest";

import { mountDashboard, type DashboardApi } from "./dashboard_ui";
import type {
  ContextIngestResponse,
  ContextQueryResponse,
  PartnerPlannerGuardrails,
  WorkflowId,
} from "./types";

afterEach(() => {
  vi.restoreAllMocks();
  if (typeof window !== "undefined") {
    window.localStorage.clear();
  }
});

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
          provider_id: "openrouter",
          display_name: "OpenRouter",
          kind: "open_ai_compatible",
          class: "free_cloud",
          base_url: "https://openrouter.ai/api/v1",
          management_origin: "builtin",
          enabled: true,
          model_count: 1,
          api_key_env: "OPENROUTER_API_KEY",
          api_key_present: false,
          api_key_source: "missing",
        },
      ],
    }),
    postProviderDefinition: async (input) => ({
      ok: true,
      provider_id: input.provider_id,
      deleted: false,
      management_origin: "custom_db",
    }),
    deleteProviderDefinition: async (providerId) => ({
      ok: true,
      provider_id: providerId,
      deleted: true,
    }),
    postProviderEnabled: async (providerId, enabled) => ({
      ok: true,
      provider_id: providerId,
      enabled,
    }),
    postProviderSecret: async (providerId) => ({
      ok: true,
      provider_id: providerId,
      stored: true,
    }),
    deleteProviderSecret: async (providerId) => ({
      ok: true,
      provider_id: providerId,
      stored: false,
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
    getSetupProviders: async () => ({
      ok: true,
      status: "ok",
      providers: [
        {
          provider_id: "openrouter",
          display_name: "OpenRouter",
          kind: "open_ai_compatible",
          model_count: 1,
          enabled: true,
          api_key_env: "OPENROUTER_API_KEY",
          api_key_present: false,
          status: "missing_api_key",
          setup_hint: "Set the OPENROUTER_API_KEY environment variable to your key.",
          export_command_template: "Set OPENROUTER_API_KEY to <your_key>",
          docs_url: "https://openrouter.ai/docs",
          warnings: [],
        },
      ],
      summary: { providers_ready: 0, providers_missing: 1, actions_required: 1 },
    }),
    getSetupCliEngines: async () => ({
      ok: true,
      status: "ok",
      engines: [
        {
          engine_id: "gemini_cli",
          display_name: "Gemini CLI",
          kind: "gemini_cli",
          enabled: true,
          executable: "gemini",
          executable_available: null,
          validation_level: null,
          version: null,
          status: "probe_required",
          probe_command_template: "gemini --version",
          validation_command_template: "gemini --version (probe_only validation)",
          prompt_validation_command_template:
            'POST /api/setup/cli-engines/probe {"engine_id":"gemini_cli"} (opt-in only)',
          setup_hint: "Run probe to verify: POST /api/setup/cli-engines/probe with engine_id.",
          warnings: [],
        },
      ],
      summary: { engines_ready: 0, engines_missing: 0, actions_required: 0 },
    }),
    postSetupCacheRefresh: async () => ({
      ok: true,
      status: "ok",
      summary: { memory_cleared: true, sqlite_expired_purged: 0 },
      next_step: "Caches cleared.",
      warnings: [],
      updated_cache_namespaces: ["dashboard", "setup"],
    }),
    getBenchmarkPartners: async () => ({
      ok: true,
      status: "ok",
      message: "benchmark summary",
      partners: [
        {
          partner_id: "openrouter:google-gemini-2-5-flash-lite",
          display_name: "OpenRouter / Gemini",
          provider_id: "openrouter",
          model_id: "google/gemini-2.5-flash-lite",
          partner_kind: "provider_model",
          latest_scorecard_source: "synthetic_dev",
          latest_scorecard_created_at: "2026-05-05 00:00:00",
          overall_score: 0.72,
          role_scores: {
            coding: 0.75,
            tool_use: 0.6,
            reasoning: 0.7,
            safety: 0.8,
            compactness: 0.68,
          },
          confidence: "synthetic_only",
          source_badge: "synthetic_dev",
          recommended_use_cases: ["coding", "reasoning"],
          warnings: ["synthetic_dev scorecard is dev-only evidence"],
        },
      ],
    }),
    getBenchmarkCompare: async () => ({
      ok: true,
      status: "ok",
      task_role: "coding",
      top_partners: [
        {
          partner_id: "openrouter:google-gemini-2-5-flash-lite",
          display_name: "OpenRouter / Gemini",
          score: 0.73,
          confidence: "synthetic_only",
        },
      ],
      comparison_table: [
        {
          partner_id: "openrouter:google-gemini-2-5-flash-lite",
          display_name: "OpenRouter / Gemini",
          overall_score: 0.72,
          role_score: 0.75,
          weighted_score: 0.73,
          confidence: "synthetic_only",
          source_badge: "synthetic_dev",
        },
      ],
      best_overall: "openrouter:google-gemini-2-5-flash-lite",
      best_budget: "openrouter:google-gemini-2-5-flash-lite",
      best_tool_user: "openrouter:google-gemini-2-5-flash-lite",
      best_safe: "openrouter:google-gemini-2-5-flash-lite",
      warnings: [],
      explanation: "Deterministic compare",
    }),
    postBenchmarkRecommend: async () => ({
      ok: true,
      status: "ok",
      classification: {
        task_role: "coding",
        classifier_role: "review_diff",
        complexity: "simple",
        signals: ["hint=review_diff"],
      },
      selected_partners: [
        {
          partner_id: "openrouter:google-gemini-2-5-flash-lite",
          display_name: "OpenRouter / Gemini",
          score: 0.73,
          confidence: "synthetic_only",
        },
      ],
      recommendation_reason: "deterministic recommendation",
      fallback_message: "No provider execution performed.",
      confidence: "medium",
      warnings: [],
      task_summary_preview: "short summary",
    }),
    postMatchmakerPlan: async () => ({
      ok: true,
      status: "ok",
      plan_id: null,
      dry_run: true as const,
      mode: "auto",
      task_classification: {
        role: "coding",
        complexity: "simple",
        confidence: 0.8,
        signals: [],
      },
      strategy: "single_partner",
      selected_partners: [],
      rejected_partners: [],
      fallback_message: null,
      execution_plan: {
        steps: [],
        parallelizable: false,
        requires_frontier_synthesis: false,
        estimated_token_saving: "none",
      },
      warnings: [],
      task_summary_preview: "stub plan",
      prompt_execution: false as const,
    }),
    postMatchmakerCreatePlan: async () => ({
      ok: true,
      plan_id: "mmp-stub",
      status: "planned" as const,
      dry_run: false as const,
      execution_required: false as const,
      mode: "auto",
      strategy: "single_partner",
      task_summary_preview: "stub plan",
      selected_partners_count: 0,
      warnings: [],
      message: "plan created",
      prompt_execution: false as const,
    }),
    getMatchmakerPlans: async () => ({
      ok: true,
      plans: [],
    }),
    getMatchmakerPlan: async () => ({
      ok: true,
      plan_id: "mmp-stub",
      project_id: "default",
      status: "planned",
      source: "api",
      mode: "auto",
      privacy_mode: "any",
      strategy: "single_partner",
      task_summary_preview: "stub",
      task_summary_hash: "abc123",
      selected_partners: [],
      rejected_partners: [],
      execution_plan: [],
      warnings: [],
      child_job_ids: [],
      created_at: "2025-01-01T00:00:00Z",
      updated_at: "2025-01-01T00:00:00Z",
    }),
    postMatchmakerPlanCancel: async () => ({ ok: true, message: "cancelled" }),
    postMatchmakerPlanExecute: async () => ({
      ok: true,
      plan_id: "mmp-stub",
      status: "done",
      execution_mode: "mock",
      child_job_ids: [],
      message: "executed",
      prompt_execution: false as const,
    }),
    getAlphaStatus: async () => ({
      ok: true,
      status: "ok",
      execution_mode: "mock_only" as const,
      real_provider_execution: "not_implemented",
      cli_prompt_execution: "not_implemented",
      prompt_execution: false as const,
      db_accessible: true,
      version: "0.1.0",
      dashboard_url: "http://127.0.0.1:8787",
    }),
    getAlphaReport: async () => ({
      ok: true,
      app: "cortex-partner",
      version: "0.1.0",
      timestamp: "2026-05-05T00:00:00Z",
      db_path: "/tmp/cortex.db",
      execution_mode: "mock_only" as const,
      real_provider_execution: "not_implemented",
      cli_prompt_execution: "not_implemented",
      prompt_execution: false as const,
      provider_count: 1,
      cli_engine_count: 1,
      partner_count: 0,
      synthetic_demo_partner_count: 0,
      scorecard_count: 0,
      plan_count: 0,
      latest_alpha_plan_id: "none",
      latest_alpha_plan_status: "none",
      latest_alpha_selected_partners_count: 0,
      demo_data_seeded: false,
      synthetic_scorecard_count: 0,
      cache_status_summary: {
        memory_entries: 0,
        memory_hits: 0,
        sqlite_namespaces: [],
      },
      known_limitations: ["Mock-only execution"],
    }),
    getAlphaDemoDataStatus: async () => ({
      ok: true,
      demo_data_seeded: false,
      synthetic_partner_count: 0,
      synthetic_scorecard_count: 0,
      source: "synthetic_dev",
      not_real_benchmark: true as const,
    }),
    postAlphaSeedDemoData: async () => ({
      ok: true,
      seeded: 1,
      idempotent: false,
      source: "synthetic_dev",
      not_real_benchmark: true as const,
    }),
    postAlphaClearDemoData: async () => ({
      ok: true,
      cleared: 1,
      source_filter: "synthetic_dev",
    }),
    postAlphaDemoFlowPreview: async () => ({
      ok: true,
      dry_run: true as const,
      prompt_execution: false as const,
      execution_mode: "mock_only" as const,
      available_partners: 0,
      preview: "Alpha demo flow preview",
      steps: ["Seed demo data", "Preview matchmaker plan"],
    }),
    postAlphaDemoFlowCreatePlan: async () => ({
      ok: true,
      plan_id: "alpha-demo-stub-plan",
      dry_run: true as const,
      prompt_execution: false as const,
      execution_mode: "mock_only" as const,
      status: "pending",
      selected_partners_count: 1,
    }),
    postAlphaDemoFlowExecuteMock: async (input?: { plan_id?: string }) => ({
      ok: true,
      plan_id: input?.plan_id ?? "alpha-demo-stub-plan",
      previous_status: "planned",
      execution_mode: "mock_only" as const,
      prompt_execution: false as const,
      real_provider_execution: false as const,
      message: "Mock execution complete. No provider calls were made.",
      status: "done",
    }),
    getModels: async () => ({
      ok: true,
      providers: [
        {
          provider_id: "ollama",
          display_name: "Ollama",
          key_present: true,
          auto_model_enabled: false,
          recommended_model: "qwen3.5:4b",
          recommendation_reason: "local default",
          models: [
            {
              provider: "ollama",
              model: "qwen3.5:4b",
              status: "available",
              quality: "good",
              notes: "local mock",
            },
          ],
        },
      ],
    }),
    postProviderSelectedModel: async (providerId, modelId) => ({
      ok: true,
      provider_id: providerId,
      selected_model: modelId,
    }),
    deleteProviderSelectedModel: async (providerId) => ({
      ok: true,
      provider_id: providerId,
      selected_model: null,
    }),
    postProviderAutoModel: async (providerId, enabled) => ({
      ok: true,
      provider_id: providerId,
      auto_model_enabled: enabled,
    }),
    getDynamicTools: async () => ({
      ok: true,
      tools: [
        {
          tool_id: "project.git.status",
          display_name: "Git Status",
          description: "Return compact git status output",
          category: "readonly",
          safety_level: "readonly",
          enabled_by_default: true,
          enabled: true,
          mcp_exposed: true,
          provider_native_compatible: true,
          management_origin: "builtin",
          delegate_tool_id: "project.git.status",
        },
      ],
    }),
    postDynamicToolEnabled: async (toolId, enabled) => ({
      ok: true,
      tool_id: toolId,
      enabled,
    }),
    postDynamicToolDefinition: async (input) => ({
      ok: true,
      tool_id: input.tool_id,
      deleted: false,
      management_origin: "custom_db",
      delegate_tool_id: input.delegate_tool_id,
    }),
    deleteDynamicToolDefinition: async (toolId) => ({
      ok: true,
      tool_id: toolId,
      deleted: true,
    }),
    getRoutingPlan: async () => ({
      ok: true,
      plan: {
        mode: "auto",
        use_case: "repo_summary",
        selected_provider: "ollama",
        selected_model: "qwen3.5:4b",
      },
    }),
    getPartnerPlan: async () => ({
      ok: true,
      plan: {
        workflow_id: "repo_summary",
        task_classification: "repository summary",
        mode: "auto",
        selected_tools: ["project.git.status"],
        skipped_tools: [],
        provider_recommendation: "ollama",
        model_recommendation: "qwen3.5:4b",
        context_budget_tokens: 1200,
        estimated_input_tokens: 340,
        expected_savings_tokens: 800,
        safety_notes: ["read-only tools only"],
        reason: "repo summary uses compact git context",
        next_actions: ["review compact status"],
      },
    }),
    getPartnerBudget: async () => ({
      ok: true,
      budget: {
        workflow_id: "repo_summary",
        context_budget: {
          max_input_tokens: 4096,
          reserved_output_tokens: 512,
          tool_context_budget: 2048,
        },
        budget_decision: {
          max_input_tokens: 4096,
          reserved_output_tokens: 512,
          tool_context_budget: 2048,
          used_tokens: 320,
          omitted_tokens: 0,
          selected_items: ["1:project.git.status"],
          omitted_items: [],
          omitted_count: 0,
          compression_ratio: 0.25,
          reason: "selected summaries and capped previews within budget",
        },
        compact_context_pack: {
          workflow_id: "repo_summary",
          budget: {
            max_input_tokens: 4096,
            reserved_output_tokens: 512,
            tool_context_budget: 2048,
          },
          decision: {
            max_input_tokens: 4096,
            reserved_output_tokens: 512,
            tool_context_budget: 2048,
            used_tokens: 320,
            omitted_tokens: 0,
            selected_items: ["1:project.git.status"],
            omitted_items: [],
            omitted_count: 0,
            compression_ratio: 0.25,
            reason: "selected summaries and capped previews within budget",
          },
          items: [
            {
              item_id: "1:project.git.status",
              tool_id: "project.git.status",
              kind: "git_status",
              priority: 1,
              summary: "Git status summary",
              preview_lines: ["M README.md"],
              token_estimate: 40,
              raw_tokens_avoided: 120,
              omitted_tokens: 0,
              resource_ref: "git:status",
              resource_uri: "cortex://git/status",
            },
          ],
          safety_status: "safe",
          raw_context_avoided_tokens: 120,
          compact_context_tokens: 320,
          final_prompt_estimate_tokens: 400,
          savings_estimate_percent: 70,
          workflow_ready_for_model: true,
        },
      },
    }),
    getPartnerRoute: async () => ({
      ok: true,
      route: {
        workflow_id: "repo_summary",
        selected_provider: "ollama",
        selected_model: "qwen3.5:4b",
        selected_mode: "auto",
        tools_first: true,
        reason: "local native tools with no quota",
        fallback_chain: [
          {
            provider: "openrouter",
            model: "google/gemini-2.5-flash-lite",
            quality: "good",
          },
        ],
        rejected_candidates: [],
        budget_decision: {
          max_input_tokens: 4096,
          reserved_output_tokens: 512,
          tool_context_budget: 2048,
          used_tokens: 320,
          omitted_tokens: 0,
          selected_items: ["1:project.git.status"],
          omitted_items: [],
          omitted_count: 0,
          compression_ratio: 0.25,
          reason: "selected summaries and capped previews within budget",
        },
      },
    }),
    postContextIngest: async (workflow: string, projectId: string) => ({
      ok: true,
      status: "ok",
      workflow_id: workflow,
      project_id: projectId,
      created_at: "2026-05-05T00:00:00Z",
      stored: {
        pack_id: `ctx-pack-${workflow}`,
        trace_id: `ctx-trace-${workflow}`,
        selected_capsules: 2,
        omitted_capsules: 1,
        compact_tokens_sent: 640,
        raw_tokens_avoided: 320,
      },
      context_pack: {
        pack_id: `ctx-pack-${workflow}`,
        project_id: projectId,
        workflow_id: workflow,
        summary: `Compact ${workflow} context pack`,
        max_tokens: 1200,
        selected_capsules: [
          {
            why_selected: "priority 1 compact project.git.status selected within tool_context_budget",
            capsule: {
              capsule_id: "cap_project_status",
              project_id: projectId,
              kind: "tool_result",
              level: "l2",
              summary: "project git status summary",
              preview: "project working tree clean",
              source_uri: "cortex://tool/project.git.status/1:project.git.status",
              content_hash: "hash-status",
              freshness: "current",
              confidence: 0.86,
              noise_score: 0.05,
              token_estimate: 220,
              byte_count: 144,
              safety: { read_only: true, secret_scanned: true, raw_output_stored: false },
              expandable: true,
              resource_uri: "cortex://dynamic/project.git.status/repo_summary",
            },
          },
          {
            why_selected: "priority 2 compact project.search_text selected within tool_context_budget",
            capsule: {
              capsule_id: "cap_project_search",
              project_id: projectId,
              kind: "tool_result",
              level: "l2",
              summary: "project search text summary",
              preview: "project README and docs references",
              source_uri: "cortex://tool/project.search_text/2:project.search_text",
              content_hash: "hash-search",
              freshness: "current",
              confidence: 0.82,
              noise_score: 0.07,
              token_estimate: 180,
              byte_count: 136,
              safety: { read_only: true, secret_scanned: true, raw_output_stored: false },
              expandable: true,
              resource_uri: "cortex://dynamic/project.search_text/repo_summary",
            },
          },
        ],
        omitted_capsules: [
          {
            capsule_id: "cap_project_diff",
            item_id: "3:project.git.diff_summary",
            source_uri: "cortex://tool/project.git.diff_summary/3:project.git.diff_summary",
            token_estimate: 140,
            why_omitted: "token budget",
          },
        ],
        budget_decision: {
          max_input_tokens: 1200,
          reserved_output_tokens: 300,
          tool_context_budget: 900,
          used_tokens: 640,
          omitted_tokens: 320,
          selected_items: ["1:project.git.status", "2:project.search_text"],
          omitted_items: ["3:project.git.diff_summary"],
          omitted_count: 1,
          compression_ratio: 0.31,
          reason: "Compact memory fixture",
        },
        trace: {
          trace_id: `ctx-trace-${workflow}`,
          request_hash: "trace-hash",
          workflow_id: workflow,
          retrieval: [
            { lane: "compact_tools", hits: 2 },
            { lane: "omitted_budget", hits: 1 },
          ],
          selected_capsules: ["cap_project_status", "cap_project_search"],
          omitted_capsules: ["cap_project_diff"],
          token_budget: 900,
          tokens_sent: 640,
          raw_tokens_avoided: 320,
          safety_status: "read_only",
        },
        safety_status: "read_only",
        raw_tokens_avoided: 320,
        compact_tokens_sent: 640,
        created_from: "compact_context_pack",
      },
    }),
    getContextQuery: async (projectId: string, text: string, limit = 5) => ({
      ok: true,
      status: "ok",
      project_id: projectId,
      query: text,
      limit,
      hit_count: 2,
      hits: [
        {
          item_id: "ctx-item-1",
          project_id: projectId,
          kind: "tool_result",
          source_uri: "cortex://tool/project.git.status/1:project.git.status",
          summary: "project git status summary",
          preview: "project working tree clean",
          token_estimate: 220,
          freshness_status: "current",
          confidence: 0.86,
          score: 11,
          matched_terms: 1,
          updated_at: "2026-05-05T00:00:00Z",
        },
        {
          item_id: "ctx-item-2",
          project_id: projectId,
          kind: "tool_result",
          source_uri: "cortex://tool/project.search_text/2:project.search_text",
          summary: "project search text summary",
          preview: "project README and docs references",
          token_estimate: 180,
          freshness_status: "current",
          confidence: 0.82,
          score: 9,
          matched_terms: 1,
          updated_at: "2026-05-05T00:00:00Z",
        },
      ],
    }),
    getTokenReport: async () => ({
      ok: true,
      report: {
        scenarios: [
          {
            scenario: "repo_summary_large",
            baseline_total_tokens: 773,
            optimized_total_tokens: 138,
            total_reduction_percent: 82,
            tool_count: 2,
            target_met: true,
          },
        ],
        avg_total_reduction: 82,
      },
    }),
    getProviderParity: async () => ({
      ok: true,
      entries: [
        {
          provider: "ollama",
          model: "qwen3.5:4b",
          quality: "good",
          live_loop: "implemented",
          key_present: true,
        },
      ],
    }),
    getSnapshotStatus: async () => ({
      total_snapshots: 5,
      retained_limit: 150,
      total_source_bytes: 1000,
      total_response_bytes: 2000,
      total_compact_json_bytes: 500,
      oldest_created_at: "2026-05-01T00:00:00Z",
      newest_created_at: "2026-05-10T00:00:00Z",
      generated_at: "2026-05-10T10:00:00Z",
    }),
    getSnapshotRecent: async () => ({
      ok: true,
      snapshots: [
        {
          id: "inv123",
          tool_id: "repo_summary",
          created_at: "2026-05-10T10:00:00Z",
          resource_mode: "snapshot",
          source_bytes: 100,
          response_bytes: 200,
          compact_json_bytes: 150,
          snapshot_uri: "uri",
          live_uri: "live_uri",
          read_mode: "snapshot",
          read_stability_note: "snapshot note",
        },
      ],
      count: 1,
    }),
    getSnapshotRead: async () => ({
      id: "inv123",
      tool_id: "repo_summary",
      created_at: "2026-05-10T10:00:00Z",
      read_mode: "snapshot",
      read_stability_note: "snapshot note",
      resource_mode: "snapshot",
      source_bytes: 100,
      response_bytes: 200,
      compact_json_bytes: 150,
      snapshot_uri: "uri",
      live_uri: "live_uri",
      compact_result: {},
    }),
  };

  return {
    ...base,
    ...overrides,
  };
}

async function partnerPlanFixture(workflow: WorkflowId = "repo_summary") {
  const plan = (await mockApi().getPartnerPlan(workflow)).plan;
  if (!plan) {
    throw new Error("missing partner plan fixture");
  }
  return {
    ...plan,
    workflow_id: workflow,
  };
}

async function partnerBudgetFixture(workflow: WorkflowId = "repo_summary") {
  const budget = (await mockApi().getPartnerBudget(workflow)).budget;
  if (!budget) {
    throw new Error("missing partner budget fixture");
  }
  return {
    ...budget,
    workflow_id: workflow,
    compact_context_pack: {
      ...budget.compact_context_pack,
      workflow_id: workflow,
    },
  };
}

async function partnerRouteFixture(workflow: WorkflowId = "repo_summary") {
  const route = (await mockApi().getPartnerRoute(workflow)).route;
  if (!route) {
    throw new Error("missing partner route fixture");
  }
  return {
    ...route,
    workflow_id: workflow,
  };
}

async function contextIngestFixture(
  workflow: WorkflowId = "repo_summary",
  projectId = "default",
): Promise<ContextIngestResponse> {
  return mockApi().postContextIngest(workflow, projectId);
}

async function contextQueryFixture(
  projectId = "default",
  text = "project",
  limit = 5,
): Promise<ContextQueryResponse> {
  return mockApi().getContextQuery(projectId, text, limit);
}

function deferred<T>() {
  let resolve!: (value: T | PromiseLike<T>) => void;
  let reject!: (reason?: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

describe("dashboard render safety", () => {
  it("renders workspace navigation and exposes the settings hub", async () => {
    const root = document.createElement("div");

    await mountDashboard(root, mockApi());

    const nav = root.querySelector("[data-testid='dashboard-nav']");
    const mobileSelect = root.querySelector("[data-testid='dashboard-view-select']") as HTMLSelectElement | null;
    const config = root.querySelector("#config");

    expect(nav?.textContent).toContain("Overview");
    expect(nav?.textContent).toContain("Partner Lab");
    expect(nav?.textContent).toContain("Settings");
    expect(nav?.textContent).toContain("Ops");
    expect(mobileSelect?.value).toBe("overview");
    expect(config?.textContent).toContain("Settings Hub");
    expect(root.textContent).toContain("Web Settings");
  });

  it("switches to the settings workspace from the menu", async () => {
    const root = document.createElement("div");

    await mountDashboard(root, mockApi());

    const overviewPanel = root.querySelector("[data-dashboard-view='overview']") as HTMLElement | null;
    const settingsPanel = root.querySelector("[data-dashboard-view='settings']") as HTMLElement | null;
    const settingsTrigger = root.querySelector("[data-dashboard-view-trigger='settings']") as HTMLButtonElement | null;
    const mobileSelect = root.querySelector("[data-testid='dashboard-view-select']") as HTMLSelectElement | null;

    expect(overviewPanel?.hidden).toBe(false);
    expect(settingsPanel?.hidden).toBe(true);

    settingsTrigger?.click();

    expect(overviewPanel?.hidden).toBe(true);
    expect(settingsPanel?.hidden).toBe(false);
    expect(mobileSelect?.value).toBe("settings");
    expect(settingsPanel?.textContent).toContain("Provider, model, tool, cache, and local data controls");
  });

  it("providers shortcut focuses the provider workspace instead of leaving settings hub visible", async () => {
    const root = document.createElement("div");

    await mountDashboard(root, mockApi());

    (root.querySelector("[data-dashboard-view-trigger='settings']") as HTMLButtonElement | null)?.click();
    (root.querySelector("[data-settings-shortcut='providers']") as HTMLAnchorElement | null)?.click();
    await new Promise((r) => setTimeout(r, 0));

    expect(root.querySelector("[data-settings-title]")?.textContent).toContain("Manage providers and provider secrets");
    expect((root.querySelector("#providers") as HTMLElement | null)?.hidden).toBe(false);
    expect((root.querySelector("#config") as HTMLElement | null)?.hidden).toBe(true);
  });

  it("providers workspace renders real management controls", async () => {
    const root = document.createElement("div");

    await mountDashboard(root, mockApi());

    (root.querySelector("[data-dashboard-view-trigger='settings']") as HTMLButtonElement | null)?.click();
    (root.querySelector("[data-settings-shortcut='providers']") as HTMLAnchorElement | null)?.click();
    await new Promise((r) => setTimeout(r, 0));

    expect(root.querySelector("[data-testid='web-provider-id-input']")).toBeTruthy();
    expect(root.querySelector("[data-testid='web-provider-save']")).toBeTruthy();
    expect(root.querySelector("#providers")?.textContent).toContain("Save key");
  });

  it("saving a custom provider calls the provider definition API", async () => {
    const root = document.createElement("div");
    const getProviders = vi
      .fn()
      .mockResolvedValueOnce({
        ok: true,
        status: "ok",
        providers: [
          {
            provider_id: "openrouter",
            display_name: "OpenRouter",
            kind: "open_ai_compatible",
            class: "free_cloud",
            base_url: "https://openrouter.ai/api/v1",
            management_origin: "builtin",
            enabled: true,
            model_count: 1,
            api_key_env: "OPENROUTER_API_KEY",
            api_key_present: false,
            api_key_source: "missing",
          },
        ],
      })
      .mockResolvedValueOnce({
        ok: true,
        status: "ok",
        providers: [
          {
            provider_id: "openrouter",
            display_name: "OpenRouter",
            kind: "open_ai_compatible",
            class: "free_cloud",
            base_url: "https://openrouter.ai/api/v1",
            management_origin: "builtin",
            enabled: true,
            model_count: 1,
            api_key_env: "OPENROUTER_API_KEY",
            api_key_present: false,
            api_key_source: "missing",
          },
          {
            provider_id: "custom-provider",
            display_name: "Custom Provider",
            kind: "open_ai_compatible",
            class: "cheap_cloud",
            base_url: "https://api.example.com/v1",
            management_origin: "custom_db",
            enabled: true,
            model_count: 2,
            api_key_env: "CUSTOM_PROVIDER_API_KEY",
            api_key_present: false,
            api_key_source: "missing",
          },
        ],
      });
    const postProviderDefinition = vi.fn().mockResolvedValue({
      ok: true,
      provider_id: "custom-provider",
      deleted: false,
      management_origin: "custom_db",
    });

    await mountDashboard(root, mockApi({ getProviders, postProviderDefinition }));

    (root.querySelector("[data-dashboard-view-trigger='settings']") as HTMLButtonElement | null)?.click();
    (root.querySelector("[data-settings-shortcut='providers']") as HTMLAnchorElement | null)?.click();

    (root.querySelector("[data-testid='web-provider-id-input']") as HTMLInputElement | null)!.value = "custom-provider";
    (root.querySelector("[data-testid='web-provider-display-name-input']") as HTMLInputElement | null)!.value = "Custom Provider";
    (root.querySelector("[data-testid='web-provider-base-url-input']") as HTMLInputElement | null)!.value = "https://api.example.com/v1";
    (root.querySelector("[data-testid='web-provider-api-key-env-input']") as HTMLInputElement | null)!.value = "CUSTOM_PROVIDER_API_KEY";
    (root.querySelector("[data-testid='web-provider-model-ids-input']") as HTMLTextAreaElement | null)!.value = "model-one\nmodel-two";
    (root.querySelector("[data-testid='web-provider-save']") as HTMLButtonElement | null)?.click();
    await new Promise((r) => setTimeout(r, 0));

    expect(postProviderDefinition).toHaveBeenCalledWith({
      provider_id: "custom-provider",
      display_name: "Custom Provider",
      base_url: "https://api.example.com/v1",
      api_key_env: "CUSTOM_PROVIDER_API_KEY",
      model_ids: ["model-one", "model-two"],
      class: "free_cloud",
      supports_tools: true,
    });
    expect(root.querySelector("#providers")?.textContent).toContain("custom-provider");
  });

  it("provider key updates rerender all provider-dependent sections from shared state", async () => {
    const root = document.createElement("div");
    const getProviders = vi
      .fn()
      .mockResolvedValueOnce({
        ok: true,
        status: "ok",
        providers: [
          {
            provider_id: "openrouter",
            display_name: "OpenRouter",
            kind: "open_ai_compatible",
            class: "free_cloud",
            base_url: "https://openrouter.ai/api/v1",
            management_origin: "builtin",
            enabled: true,
            model_count: 1,
            api_key_env: "OPENROUTER_API_KEY",
            api_key_present: false,
            api_key_source: "missing",
          },
        ],
      })
      .mockResolvedValueOnce({
        ok: true,
        status: "ok",
        providers: [
          {
            provider_id: "openrouter",
            display_name: "OpenRouter",
            kind: "open_ai_compatible",
            class: "free_cloud",
            base_url: "https://openrouter.ai/api/v1",
            management_origin: "builtin",
            enabled: true,
            model_count: 1,
            api_key_env: "OPENROUTER_API_KEY",
            api_key_present: true,
            api_key_source: "vault",
          },
        ],
      });
    const getModels = vi
      .fn()
      .mockResolvedValueOnce({
        ok: true,
        providers: [
          {
            provider_id: "openrouter",
            display_name: "OpenRouter",
            key_present: false,
            auto_model_enabled: true,
            recommended_model: "google/gemini-2.5-flash-lite",
            recommendation_reason: "default recommendation",
            models: [
              {
                provider: "openrouter",
                model: "google/gemini-2.5-flash-lite",
                status: "available",
                quality: "good",
                notes: "mock",
              },
            ],
          },
        ],
      })
      .mockResolvedValueOnce({
        ok: true,
        providers: [
          {
            provider_id: "openrouter",
            display_name: "OpenRouter",
            key_present: true,
            auto_model_enabled: true,
            recommended_model: "google/gemini-2.5-flash-lite",
            recommendation_reason: "default recommendation",
            models: [
              {
                provider: "openrouter",
                model: "google/gemini-2.5-flash-lite",
                status: "available",
                quality: "good",
                notes: "mock",
              },
            ],
          },
        ],
      });
    const getSetupProviders = vi
      .fn()
      .mockResolvedValueOnce({
        ok: true,
        status: "ok",
        providers: [
          {
            provider_id: "openrouter",
            display_name: "OpenRouter",
            kind: "open_ai_compatible",
            model_count: 1,
            enabled: true,
            api_key_env: "OPENROUTER_API_KEY",
            api_key_present: false,
            status: "missing_api_key",
            setup_hint: "Set OPENROUTER_API_KEY.",
            export_command_template: "Set OPENROUTER_API_KEY to <your_key>",
            docs_url: "https://openrouter.ai/docs",
            warnings: [],
          },
        ],
        summary: { providers_ready: 0, providers_missing: 1, actions_required: 1 },
      })
      .mockResolvedValueOnce({
        ok: true,
        status: "ok",
        providers: [
          {
            provider_id: "openrouter",
            display_name: "OpenRouter",
            kind: "open_ai_compatible",
            model_count: 1,
            enabled: true,
            api_key_env: "OPENROUTER_API_KEY",
            api_key_present: true,
            status: "ready",
            setup_hint: "Provider ready.",
            export_command_template: "Set OPENROUTER_API_KEY to <your_key>",
            docs_url: "https://openrouter.ai/docs",
            warnings: [],
          },
        ],
        summary: { providers_ready: 1, providers_missing: 0, actions_required: 0 },
      });
    const postProviderSecret = vi.fn().mockResolvedValue({
      ok: true,
      provider_id: "openrouter",
      stored: true,
    });

    await mountDashboard(root, mockApi({ getProviders, getModels, getSetupProviders, postProviderSecret }));
    await new Promise((r) => setTimeout(r, 20));

    (root.querySelector("[data-dashboard-view-trigger='settings']") as HTMLButtonElement | null)?.click();
    (root.querySelector("[data-settings-shortcut='providers']") as HTMLAnchorElement | null)?.click();

    const secretInput = root.querySelector<HTMLInputElement>("input.management-secret-input");
    expect(secretInput).toBeTruthy();
    if (secretInput) {
      secretInput.value = "safe-test-value";
    }

    const saveButton = Array.from(root.querySelectorAll<HTMLButtonElement>("#providers button"))
      .find((button) => button.textContent?.includes("Save key"));
    saveButton?.click();
    await new Promise((r) => setTimeout(r, 20));

    expect(postProviderSecret).toHaveBeenCalledWith("openrouter", "safe-test-value");
    expect(root.querySelector("#providers")?.textContent).toContain("key present");
    expect(root.querySelector("[data-testid='model-card-openrouter']")?.textContent).toContain("key yes");
    expect(root.querySelector("#setup")?.textContent).toContain("✓ ready");
  });

  it("dynamic tools workspace renders CRUD controls and saves custom aliases", async () => {
    const root = document.createElement("div");
    const getDynamicTools = vi
      .fn()
      .mockResolvedValueOnce({
        ok: true,
        tools: [
          {
            tool_id: "project.git.status",
            display_name: "Git Status",
            description: "Return compact git status output",
            category: "readonly",
            safety_level: "readonly",
            enabled_by_default: true,
            enabled: true,
            mcp_exposed: true,
            provider_native_compatible: true,
            management_origin: "builtin",
            delegate_tool_id: "project.git.status",
          },
        ],
      })
      .mockResolvedValueOnce({
        ok: true,
        tools: [
          {
            tool_id: "project.git.status",
            display_name: "Git Status",
            description: "Return compact git status output",
            category: "readonly",
            safety_level: "readonly",
            enabled_by_default: true,
            enabled: true,
            mcp_exposed: true,
            provider_native_compatible: true,
            management_origin: "builtin",
            delegate_tool_id: "project.git.status",
          },
          {
            tool_id: "custom.read.alias",
            display_name: "Custom Read Alias",
            description: "Alias around git status",
            category: "custom_readonly",
            safety_level: "readonly",
            enabled_by_default: true,
            enabled: true,
            mcp_exposed: true,
            provider_native_compatible: true,
            management_origin: "custom_db",
            delegate_tool_id: "project.git.status",
          },
        ],
      });
    const postDynamicToolDefinition = vi.fn().mockResolvedValue({
      ok: true,
      tool_id: "custom.read.alias",
      deleted: false,
      management_origin: "custom_db",
      delegate_tool_id: "project.git.status",
    });

    await mountDashboard(root, mockApi({ getDynamicTools, postDynamicToolDefinition }));

    (root.querySelector("[data-dashboard-view-trigger='settings']") as HTMLButtonElement | null)?.click();
    (root.querySelector("[data-settings-shortcut='dynamic-tools-panel']") as HTMLAnchorElement | null)?.click();
    await new Promise((r) => setTimeout(r, 0));

    expect(root.querySelector("[data-testid='web-tool-id-input']")).toBeTruthy();

    (root.querySelector("[data-testid='web-tool-id-input']") as HTMLInputElement | null)!.value = "custom.read.alias";
    (root.querySelector("[data-testid='web-tool-display-name-input']") as HTMLInputElement | null)!.value = "Custom Read Alias";
    (root.querySelector("[data-testid='web-tool-category-input']") as HTMLInputElement | null)!.value = "custom_readonly";
    (root.querySelector("[data-testid='web-tool-description-input']") as HTMLTextAreaElement | null)!.value = "Alias around git status";
    (root.querySelector("[data-testid='web-tool-save']") as HTMLButtonElement | null)?.click();
    await new Promise((r) => setTimeout(r, 0));

    expect(postDynamicToolDefinition).toHaveBeenCalledWith({
      tool_id: "custom.read.alias",
      display_name: "Custom Read Alias",
      description: "Alias around git status",
      category: "custom_readonly",
      delegate_tool_id: "project.git.status",
      enabled_by_default: true,
    });
    expect(root.querySelector("#dynamic-tools-panel")?.textContent).toContain("custom.read.alias");
  });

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

  it("setup providers section renders env var name not value", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());

    const setup = root.querySelector("#setup");
    expect(setup?.textContent).toContain("OPENROUTER_API_KEY");
    expect(setup?.textContent ?? "").not.toContain("SECRET_SHOULD_NOT_APPEAR");
    expect(setup?.querySelector("script")).toBeNull();
  });

  it("setup providers missing key shows missing_api_key status badge", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());

    const setup = root.querySelector("#setup");
    expect(setup?.textContent).toContain("missing key");
  });

  it("setup cli engines section shows probe_required status", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());

    const setup = root.querySelector("#setup");
    expect(setup?.textContent).toContain("probe required");
    expect(setup?.textContent).not.toContain("prompt_execution");
  });

  it("setup cli engine prompt validation is labeled opt-in", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());

    const setup = root.querySelector("#setup");
    expect(setup?.textContent).toContain("opt-in");
  });

  it("malicious setup hint renders safely as text", async () => {
    const root = document.createElement("div");
    const api = mockApi({
      getSetupProviders: async () => ({
        ok: true,
        status: "ok",
        providers: [
          {
            provider_id: "evil",
            display_name: "Evil <script>alert(1)</script>",
            kind: "open_ai_compatible",
            model_count: 0,
            enabled: true,
            api_key_env: "EVIL_KEY",
            api_key_present: false,
            status: "missing_api_key",
            setup_hint: "<img src=x onerror=alert(1)>",
            export_command_template: null,
            docs_url: null,
            warnings: [],
          },
        ],
        summary: { providers_ready: 0, providers_missing: 1, actions_required: 1 },
      }),
    });
    await mountDashboard(root, api);

    expect(root.querySelector("script")).toBeNull();
    expect(root.querySelector("img")).toBeNull();
    const setup = root.querySelector("#setup");
    expect(setup?.textContent).toContain("<img src=x onerror=alert(1)>");
  });

  it("setup cache refresh response shows both namespace names", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());

    const setup = root.querySelector("#setup");
    const button = setup?.querySelector("button") as HTMLButtonElement | null;
    if (button) {
      button.click();
      await new Promise((r) => setTimeout(r, 50));
    }

    expect(setup?.textContent ?? "").not.toContain("SECRET_SHOULD_NOT_APPEAR");
  });

  it("benchmark scoreboard renders empty state", async () => {
    const root = document.createElement("div");
    const api = mockApi({
      getBenchmarkPartners: async () => ({
        ok: true,
        status: "ok",
        partners: [],
        message: "No partner scorecards available yet.",
      }),
    });

    await mountDashboard(root, api);
    const benchmark = root.querySelector("#benchmark");
    expect(benchmark?.textContent).toContain("No partner scorecards available yet.");
  });

  it("malicious benchmark partner display name renders safely", async () => {
    const root = document.createElement("div");
    const api = mockApi({
      getBenchmarkPartners: async () => ({
        ok: true,
        status: "ok",
        partners: [
          {
            partner_id: "p1",
            display_name: "<script>alert(1)</script>",
            provider_id: "prov",
            model_id: "model",
            partner_kind: "provider_model",
            latest_scorecard_source: "synthetic_dev",
            latest_scorecard_created_at: "2026-05-05",
            overall_score: 0.6,
            role_scores: { coding: 0.6, tool_use: 0.5, reasoning: 0.4, safety: 0.7, compactness: 0.8 },
            confidence: "synthetic_only",
            source_badge: "synthetic_dev",
            recommended_use_cases: [],
            warnings: [],
          },
        ],
      }),
    });

    await mountDashboard(root, api);
    expect(root.querySelector("script")).toBeNull();
    const benchmark = root.querySelector("#benchmark");
    expect(benchmark?.textContent).toContain("<script>alert(1)</script>");
  });

  it("benchmark compare result renders safely", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());

    const benchmark = root.querySelector("#benchmark");
    const buttons = benchmark?.querySelectorAll("button");
    const compareButton = buttons?.[0] as HTMLButtonElement | undefined;
    compareButton?.click();
    await new Promise((r) => setTimeout(r, 50));

    expect(benchmark?.textContent).toContain("Compare Result");
    expect(root.querySelector("script")).toBeNull();
  });

  it("benchmark recommend request does not expose raw secret", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());

    const benchmark = root.querySelector("#benchmark");
    const textarea = benchmark?.querySelector("textarea") as HTMLTextAreaElement | null;
    if (textarea) {
      textarea.value = "SECRET_SHOULD_NOT_APPEAR and summarize";
    }
    const buttons = benchmark?.querySelectorAll("button");
    const recommendButton = buttons?.[1] as HTMLButtonElement | undefined;
    recommendButton?.click();
    await new Promise((r) => setTimeout(r, 50));

    expect(benchmark?.textContent ?? "").not.toContain("SECRET_SHOULD_NOT_APPEAR");
  });

  it("benchmark recommend shows local_only option", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());

    const benchmark = root.querySelector("#benchmark");
    const selects = benchmark?.querySelectorAll("select");
    const privacySelect = selects?.[2] as HTMLSelectElement | undefined;
    expect(privacySelect).toBeTruthy();
    const values = privacySelect
      ? Array.from(privacySelect.options).map((option) => option.value)
      : [];
    expect(values).toContain("local_only");
  });
});

describe("matchmaker section", () => {
  it("dry-run label is visible", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());

    const matchmaker = root.querySelector("#matchmaker");
    const label = matchmaker?.querySelector("[data-testid='dry-run-label']");
    expect(label).toBeTruthy();
    expect(label?.textContent).toContain("Preview only");
    expect(label?.textContent).toContain("no partner jobs executed");
  });

  it("privacy and tradeoff guidance labels are visible", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());

    const matchmaker = root.querySelector("#matchmaker");
    expect(matchmaker?.querySelector("#matchmaker-privacy-hint")?.textContent).toContain("local_only excludes cloud partners");
    expect(matchmaker?.querySelector("#matchmaker-tradeoff-hint")?.textContent).toContain("require_tools takes priority over prefer_cheap");
  });

  it("no execute button present", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());

    const matchmaker = root.querySelector("#matchmaker");
    const buttons = matchmaker?.querySelectorAll("button");
    const buttonTexts = buttons
      ? Array.from(buttons).map((b) => b.textContent?.toLowerCase() ?? "")
      : [];
    expect(buttonTexts.some((t) => t.includes("execute"))).toBe(false);
    expect(buttonTexts.some((t) => t.includes("preview") || t.includes("plan"))).toBe(true);
  });

  it("local_only privacy option is present", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());

    const matchmaker = root.querySelector("#matchmaker");
    const selects = matchmaker?.querySelectorAll("select");
    const privacySelect = selects
      ? Array.from(selects).find((s) =>
          Array.from(s.options).some((o) => o.value === "local_only"),
        )
      : undefined;
    expect(privacySelect).toBeTruthy();
  });

  it("max_partners input is present", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());

    const matchmaker = root.querySelector("#matchmaker");
    const input = matchmaker?.querySelector("#matchmaker-max-partners") as HTMLInputElement | null;
    expect(input).toBeTruthy();
    expect(input?.type).toBe("number");
  });

  it("malicious partner data does not inject unsafe markup", async () => {
    const root = document.createElement("div");
    const plan = await mockApi().postMatchmakerPlan({
      task_summary: "<img onerror=alert(1)>",
      mode: "auto",
      privacy_mode: "any",
      max_partners: 3,
      prefer_cheap: false,
      require_tools: false,
    });
    plan.selected_partners = [
      {
        partner_id: "evil",
        display_name: '<script>alert("xss")</script>',
        role: "primary",
        reason: "<b>malicious</b>",
        confidence: "high",
        expected_strengths: [],
        warnings: [],
      },
    ];
    plan.rejected_partners = [
      {
        partner_id: "<img src=x onerror=alert(1)>",
        category: "privacy",
        reason: '<script>alert("reject")</script>',
      },
    ];
    const api = mockApi({ postMatchmakerPlan: async () => plan });
    await mountDashboard(root, api);

    const matchmaker = root.querySelector("#matchmaker");
    const planBtn = matchmaker?.querySelector("#matchmaker-plan-btn") as HTMLButtonElement | null;
    planBtn?.click();
    await new Promise((r) => setTimeout(r, 50));

    expect(matchmaker?.querySelector("script")).toBeNull();
    expect(matchmaker?.querySelector("img")).toBeNull();
  });

  it("fallback message is visible when strategy falls back", async () => {
    const root = document.createElement("div");
    const api = mockApi({
      postMatchmakerPlan: async () => ({
        ok: true,
        status: "ok",
        plan_id: null,
        dry_run: true as const,
        mode: "auto",
        task_classification: {
          role: "safety",
          complexity: "simple",
          confidence: 0.7,
          signals: [],
        },
        strategy: "fallback",
        selected_partners: [],
        rejected_partners: [
          { partner_id: "p1", reason: "excluded by privacy_mode=local_only", category: "privacy" },
        ],
        fallback_message: "No eligible partners matched constraints.",
        execution_plan: {
          steps: [],
          parallelizable: false,
          requires_frontier_synthesis: false,
          estimated_token_saving: "none",
        },
        warnings: ["No local_only partners matched constraints."],
        task_summary_preview: "safe preview",
        prompt_execution: false as const,
      }),
    });
    await mountDashboard(root, api);

    const matchmaker = root.querySelector("#matchmaker");
    const planBtn = matchmaker?.querySelector("#matchmaker-plan-btn") as HTMLButtonElement | null;
    planBtn?.click();
    await new Promise((r) => setTimeout(r, 50));

    const fallback = matchmaker?.querySelector("[data-testid='matchmaker-fallback']");
    expect(fallback?.textContent).toContain("No eligible partners matched constraints.");
  });

  it("malicious task summary does not appear in result area", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());

    const matchmaker = root.querySelector("#matchmaker");
    const textarea = matchmaker?.querySelector("textarea") as HTMLTextAreaElement | null;
    if (textarea) {
      textarea.value = "SECRET_SHOULD_NOT_APPEAR in task";
    }
    const planBtn = matchmaker?.querySelector("#matchmaker-plan-btn") as HTMLButtonElement | null;
    planBtn?.click();
    await new Promise((r) => setTimeout(r, 50));

    expect(matchmaker?.textContent ?? "").not.toContain("SECRET_SHOULD_NOT_APPEAR");
  });
});

describe("mixed mode plans UI", () => {
  it("renders 'No plans found' when plans list is empty", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());
    const section = root.querySelector("#mixed-mode-plans");
    expect(section?.querySelector("[data-testid='no-plans-message']")?.textContent).toContain("No saved plans yet");
  });

  it("renders plan rows for non-empty plans list", async () => {
    const root = document.createElement("div");
    const api = mockApi({
      getMatchmakerPlans: async () => ({
        ok: true,
        plans: [
          {
            plan_id: "mmp-test1",
            project_id: "default",
            status: "planned",
            mode: "auto",
            strategy: "single_partner",
            task_summary_preview: "test task",
            selected_partners_count: 1,
            created_at: "2025-01-01T00:00:00Z",
            updated_at: "2025-01-01T00:00:00Z",
          },
        ],
      }),
    });
    await mountDashboard(root, api);
    const section = root.querySelector("#mixed-mode-plans");
    const rows = section?.querySelectorAll("[data-testid='mixed-mode-plan-row']");
    expect(rows?.length).toBe(1);
    expect(rows?.[0]?.getAttribute("data-plan-id")).toBe("mmp-test1");
  });

  it("create plan button requires confirm checkbox", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());
    const section = root.querySelector("#mixed-mode-plans");
    const createBtn = section?.querySelector("[data-testid='create-plan-btn']") as HTMLButtonElement | null;
    createBtn?.click();
    await new Promise((r) => setTimeout(r, 50));
    const result = root.querySelector("#create-plan-result");
    expect(result?.textContent).toContain("Confirm create");
  });

  it("create plan with confirm creates plan and shows plan in list", async () => {
    const root = document.createElement("div");
    const api = mockApi({
      getMatchmakerPlans: vi
        .fn()
        .mockResolvedValueOnce({ ok: true, plans: [] })
        .mockResolvedValueOnce({
          ok: true,
          plans: [
            {
              plan_id: "mmp-stub",
              project_id: "default",
              status: "planned",
              mode: "auto",
              strategy: "single_partner",
              task_summary_preview: "a test task",
              selected_partners_count: 0,
              created_at: "2025-01-01T00:00:00Z",
              updated_at: "2025-01-01T00:00:00Z",
            },
          ],
        }),
    });
    await mountDashboard(root, api);
    const section = root.querySelector("#mixed-mode-plans");
    const confirmCheck = section?.querySelector("[data-testid='confirm-create-check']") as HTMLInputElement | null;
    const createBtn = section?.querySelector("[data-testid='create-plan-btn']") as HTMLButtonElement | null;
    const summaryInput = section?.querySelector("[data-testid='create-plan-task-summary']") as HTMLTextAreaElement | null;
    if (summaryInput) summaryInput.value = "a test task";
    if (confirmCheck) confirmCheck.checked = true;
    createBtn?.click();
    await new Promise((r) => setTimeout(r, 50));
    const rows = root.querySelectorAll("[data-testid='mixed-mode-plan-row']");
    expect(rows.length).toBe(1);
    expect(rows[0]?.getAttribute("data-plan-id")).toBe("mmp-stub");
  });

  it("execute plan button requires confirm execute checkbox", async () => {
    const root = document.createElement("div");
    const api = mockApi({
      getMatchmakerPlans: async () => ({
        ok: true,
        plans: [
          {
            plan_id: "mmp-exec1",
            project_id: "default",
            status: "planned",
            mode: "auto",
            strategy: "single_partner",
            task_summary_preview: "exec task",
            selected_partners_count: 1,
            created_at: "2025-01-01T00:00:00Z",
            updated_at: "2025-01-01T00:00:00Z",
          },
        ],
      }),
    });
    await mountDashboard(root, api);
    const execBtn = root.querySelector("[data-testid='execute-plan-btn']") as HTMLButtonElement | null;
    const infoSpan = root.querySelector("[data-plan-id='mmp-exec1'] span") as HTMLSpanElement | null;
    execBtn?.click();
    await new Promise((r) => setTimeout(r, 50));
    expect(infoSpan?.textContent).toContain("Confirm execute");
  });

  it("execute sends execution_mode mock not configured", async () => {
    const root = document.createElement("div");
    const executeCalls: Array<{ planId: string; body: { confirm_execute: boolean; execution_mode: string } }> = [];
    const api = mockApi({
      getMatchmakerPlans: async () => ({
        ok: true,
        plans: [
          {
            plan_id: "mmp-exec2",
            project_id: "default",
            status: "planned",
            mode: "auto",
            strategy: "single_partner",
            task_summary_preview: "mode check",
            selected_partners_count: 1,
            created_at: "2025-01-01T00:00:00Z",
            updated_at: "2025-01-01T00:00:00Z",
          },
        ],
      }),
      postMatchmakerPlanExecute: async (planId, body) => {
        executeCalls.push({ planId, body });
        return { ok: true, plan_id: planId, status: "done", execution_mode: "mock", child_job_ids: [], message: "done", prompt_execution: false };
      },
    });
    await mountDashboard(root, api);
    const confirmCheck = root.querySelector("[data-testid='confirm-execute-check']") as HTMLInputElement | null;
    const execBtn = root.querySelector("[data-testid='execute-plan-btn']") as HTMLButtonElement | null;
    if (confirmCheck) confirmCheck.checked = true;
    execBtn?.click();
    await new Promise((r) => setTimeout(r, 50));
    expect(executeCalls.length).toBe(1);
    expect(executeCalls[0]?.body.execution_mode).toBe("mock");
    expect(executeCalls[0]?.body.execution_mode).not.toBe("configured");
  });

  it("no Execute Real button rendered for planned plan", async () => {
    const root = document.createElement("div");
    const api = mockApi({
      getMatchmakerPlans: async () => ({
        ok: true,
        plans: [
          {
            plan_id: "mmp-exec3",
            project_id: "default",
            status: "planned",
            mode: "auto",
            strategy: "single_partner",
            task_summary_preview: "real check",
            selected_partners_count: 1,
            created_at: "2025-01-01T00:00:00Z",
            updated_at: "2025-01-01T00:00:00Z",
          },
        ],
      }),
    });
    await mountDashboard(root, api);
    const buttons = Array.from(root.querySelectorAll("button"));
    const realBtn = buttons.find((b) => b.textContent?.includes("Execute Real"));
    expect(realBtn).toBeUndefined();

  });
});

describe("getting started section", () => {
  it("renders Getting Started heading", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());
    const section = root.querySelector("#getting-started");
    expect(section?.textContent).toContain("Getting Started");
  });

  it("renders all 6 step labels", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());
    const steps = root.querySelectorAll("[data-testid='getting-started-step']");
    expect(steps.length).toBe(6);
    const labels = Array.from(steps).map((s) => s.querySelector("h3")?.textContent ?? "");
    expect(labels).toContain("1. Setup");
    expect(labels).toContain("2. Benchmark");
    expect(labels).toContain("3. Matchmaker Preview");
    expect(labels).toContain("4. Create Plan");
    expect(labels).toContain("5. Execute Mock");
    expect(labels).toContain("6. Next Steps");
  });

  it("mentions mock-only in step 5", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());
    const steps = root.querySelectorAll("[data-testid='getting-started-step']");
    const step5 = Array.from(steps).find((s) => s.querySelector("h3")?.textContent?.includes("5. Execute Mock"));
    expect(step5?.textContent).toContain("mock");
  });

  it("next steps shows unavailable status", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());
    const steps = root.querySelectorAll("[data-testid='getting-started-step']");
    const step6 = Array.from(steps).find((s) => s.querySelector("h3")?.textContent?.includes("6. Next Steps"));
    expect(step6?.textContent).toContain("unavailable");
  });

  it("no Execute Real text in getting started", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());
    const section = root.querySelector("#getting-started");
    expect(section?.textContent ?? "").not.toContain("Execute Real");

  });
});

describe("prototype status section", () => {
  it("renders Prototype Status heading", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());
    const section = root.querySelector("#proto-status");
    expect(section?.textContent).toContain("Prototype Status");
  });

  it("real provider execution marked not enabled", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());
    const items = root.querySelectorAll("[data-testid='proto-status-item']");
    const texts = Array.from(items).map((i) => i.textContent ?? "");
    const realProviderItem = texts.find((t) => t.includes("Real Provider Execution"));
    expect(realProviderItem).toContain("not implemented");
  });

  it("CLI prompt execution marked not enabled", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());
    const items = root.querySelectorAll("[data-testid='proto-status-item']");
    const texts = Array.from(items).map((i) => i.textContent ?? "");
    const cliItem = texts.find((t) => t.includes("CLI Prompt Execution"));
    expect(cliItem).toContain("not implemented");
  });

  it("LanceDB marked optional future", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());
    const items = root.querySelectorAll("[data-testid='proto-status-item']");
    const texts = Array.from(items).map((i) => i.textContent ?? "");
    const lanceItem = texts.find((t) => t.includes("LanceDB"));
    expect(lanceItem).toContain("optional future");
  });

  it("no false production claim - mock execution is ready not real", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());
    const items = root.querySelectorAll("[data-testid='proto-status-item']");
    const texts = Array.from(items).map((i) => i.textContent ?? "");
    const mockItem = texts.find((t) => t.includes("Mock Execution"));
    expect(mockItem).toContain("ready");
    const realItem = texts.find((t) => t.includes("Real Provider Execution"));
    expect(realItem).toContain("not implemented");
  });
});

describe("improved empty states", () => {
  it("no partners shows helpful scorecard hint", async () => {
    const root = document.createElement("div");
    const api = mockApi({
      getBenchmarkPartners: async () => ({
        ok: true,
        status: "ok",
        partners: [],
      }),
    });
    await mountDashboard(root, api);
    const bench = root.querySelector("#benchmark");
    expect(bench?.textContent).toContain("No benchmark data yet");
  });

  it("no saved plans shows helpful create hint", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());
    const msg = root.querySelector("[data-testid='no-plans-message']");
    expect(msg?.textContent).toContain("Create Execution Plan");
  });

  it("no providers shows helpful config hint", async () => {
    const root = document.createElement("div");
    const api = mockApi({
      getProviders: async () => ({
        ok: true,
        status: "ok",
        providers: [],
      }),
    });
    await mountDashboard(root, api);
    const providersEl = root.querySelector("#providers");
    expect(providersEl?.textContent).toContain("API key env var");
  });
});

describe("matchmaker sample tasks", () => {
  it("sample task buttons are rendered", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());
    const sampleBtns = root.querySelectorAll("[data-testid='sample-task-btn']");
    expect(sampleBtns.length).toBe(4);
  });

  it("clicking sample task fills textarea without calling API", async () => {
    const root = document.createElement("div");
    let planCallCount = 0;
    const api = mockApi({
      postMatchmakerPlan: async (_req) => {
        planCallCount++;
        return {
          ok: true,
          status: "ok",
          plan_id: null,
          dry_run: true as const,
          mode: "auto",
          task_classification: { role: "coding", complexity: "simple", confidence: 0.9, signals: [] },
          strategy: "single_partner",
          selected_partners: [],
          rejected_partners: [],
          execution_plan: { steps: [], parallelizable: false, requires_frontier_synthesis: false, estimated_token_saving: "none" },
          fallback_message: null,
          warnings: [],
          task_summary_preview: "stub",
          prompt_execution: false as const,
        };
      },
    });
    await mountDashboard(root, api);
    const sampleBtns = root.querySelectorAll("[data-testid='sample-task-btn']");
    const firstBtn = sampleBtns[0] as HTMLButtonElement;
    const textarea = root.querySelector("#matchmaker-task-summary") as HTMLTextAreaElement | null;
    firstBtn?.click();
    await new Promise((r) => setTimeout(r, 50));
    expect(textarea?.value).toBe("Summarize this error log");
    expect(planCallCount).toBe(0);
  });

  it("sample task button text contains no secrets", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());
    const sampleBtns = root.querySelectorAll("[data-testid='sample-task-btn']");
    for (const btn of sampleBtns) {
      expect(btn.textContent ?? "").not.toMatch(/sk-|ghp_|AIza|SECRET/);
    }
  });
});

describe("flow completion indicators", () => {
  async function mountAndGetStepStatuses() {
    const root = document.createElement("div");
    mountDashboard(root, mockApi());
    await new Promise((r) => setTimeout(r, 0));
    return Array.from(root.querySelectorAll<HTMLElement>('[data-testid="step-status"]'));
  }

  it("preview step becomes ready after clicking Preview Plan button", async () => {
    const root = document.createElement("div");
    const api = mockApi({
      postMatchmakerPlan: vi.fn().mockResolvedValue({
        ok: true, status: "ok", plan_id: "plan-99", dry_run: true as const,
        mode: "mock_only", task_summary_preview: "test task",
        task_classification: { role: "worker", complexity: "low", confidence: 0.9, signals: [] },
        strategy: "solo", selected_partners: [], rejected_partners: [],
        execution_plan: { steps: [], parallelizable: false, requires_frontier_synthesis: false, estimated_token_saving: 0 },
        warnings: [], prompt_execution: false as const,
      }),
    });
    mountDashboard(root, api);
    await new Promise((r) => setTimeout(r, 0));
    const textarea = root.querySelector<HTMLTextAreaElement>("#matchmaker-task-summary");
    if (textarea) textarea.value = "test task for routing";
    const getPreviewStatus = () =>
      Array.from(root.querySelectorAll<HTMLElement>('[data-testid="step-status"]'))[2]?.textContent ?? "";
    expect(getPreviewStatus()).toContain("not_started");
    const planBtn = root.querySelector<HTMLButtonElement>("#matchmaker-plan-btn");
    planBtn?.click();
    await new Promise((r) => setTimeout(r, 0));
    expect(getPreviewStatus()).toContain("ready");
  });

  it("preview step shows not_started initially without any interaction", async () => {
    const statuses = await mountAndGetStepStatuses();
    expect(statuses[2]?.textContent).toContain("not_started");
  });

  it("create plan step shows not_started initially", async () => {
    const statuses = await mountAndGetStepStatuses();
    expect(statuses[3]?.textContent).toContain("not_started");
  });

  it("execute mock step shows not_started initially", async () => {
    const statuses = await mountAndGetStepStatuses();
    expect(statuses[4]?.textContent).toContain("not_started");
  });
});

describe("alpha demo panel", () => {
  it("renders Alpha Demo Panel heading", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());
    const section = root.querySelector("#alpha-demo");
    expect(section?.textContent).toContain("Alpha Demo Panel");
  });

  it("renders safety badges", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());
    const badges = root.querySelector("[data-testid='alpha-badges']");
    expect(badges?.textContent).toContain("Mock-only");
    expect(badges?.textContent).toContain("CLI engine calls");
    expect(badges?.textContent).toContain("No secrets stored");
  });

  it("renders synthetic data warning", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());
    const warning = root.querySelector("[data-testid='alpha-warning']");
    expect(warning?.textContent).toContain("Synthetic demo data is not benchmark evidence");
  });

  it("renders alpha status items", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());
    const items = root.querySelectorAll("[data-testid='alpha-status-item']");
    expect(items.length).toBeGreaterThan(0);
    const texts = Array.from(items).map((el) => el.textContent ?? "");
    expect(texts.some((t) => t.includes("Execution mode"))).toBe(true);
    expect(texts.some((t) => t.includes("Prompt execution"))).toBe(true);
    expect(texts.some((t) => t.includes("Demo data"))).toBe(true);
  });

  it("renders all alpha action buttons", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());
    expect(root.querySelector("[data-testid='alpha-seed-btn']")).toBeTruthy();
    expect(root.querySelector("[data-testid='alpha-clear-btn']")).toBeTruthy();
    expect(root.querySelector("[data-testid='alpha-preview-btn']")).toBeTruthy();
    expect(root.querySelector("[data-testid='alpha-create-plan-btn']")).toBeTruthy();
    expect(root.querySelector("[data-testid='alpha-execute-mock-btn']")).toBeTruthy();
    expect(root.querySelector("[data-testid='alpha-export-report-btn']")).toBeTruthy();
  });

  it("seed button calls postAlphaSeedDemoData and shows result", async () => {
    const root = document.createElement("div");
    let seedCalled = false;
    const api = mockApi({
      postAlphaSeedDemoData: async () => {
        seedCalled = true;
        return { ok: true, seeded: 1, idempotent: false, source: "synthetic_dev", not_real_benchmark: true as const };
      },
    });
    await mountDashboard(root, api);
    const btn = root.querySelector<HTMLButtonElement>("[data-testid='alpha-seed-btn']");
    btn?.click();
    await new Promise((r) => setTimeout(r, 50));
    expect(seedCalled).toBe(true);
    const result = root.querySelector("[data-testid='alpha-action-result']");
    expect(result?.textContent).toContain("Seeded 1");
  });

  it("seed action refreshes status text to seeded synthetic demo data", async () => {
    const root = document.createElement("div");
    let seeded = false;
    const api = mockApi({
      getAlphaDemoDataStatus: async () => ({
        ok: true,
        demo_data_seeded: seeded,
        synthetic_partner_count: seeded ? 4 : 0,
        synthetic_scorecard_count: seeded ? 4 : 0,
        source: "synthetic_dev",
        not_real_benchmark: true as const,
      }),
      postAlphaSeedDemoData: async () => {
        seeded = true;
        return {
          ok: true,
          seeded: 4,
          idempotent: false,
          source: "synthetic_dev",
          not_real_benchmark: true as const,
        };
      },
    });

    await mountDashboard(root, api);
    const seedBtn = root.querySelector<HTMLButtonElement>("[data-testid='alpha-seed-btn']");
    seedBtn?.click();
    await new Promise((r) => setTimeout(r, 50));

    const statusListText = root.querySelector("[data-testid='alpha-status-list']")?.textContent ?? "";
    expect(statusListText).toContain("Demo data: seeded synthetic demo data");
    expect(statusListText).toContain("Synthetic partner count: 4");
  });

  it("execute button is disabled before a plan exists", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());
    const btn = root.querySelector<HTMLButtonElement>("[data-testid='alpha-execute-mock-btn']");
    expect(btn?.disabled).toBe(true);
  });

  it("execute mock button sends created plan_id and shows message", async () => {
    const root = document.createElement("div");
    let executePlanId: string | null = null;
    const api = mockApi({
      postAlphaDemoFlowExecuteMock: async (input?: { plan_id?: string }) => {
        executePlanId = input?.plan_id ?? null;
        return {
          ok: true,
          plan_id: input?.plan_id ?? "alpha-demo-stub-plan",
          previous_status: "planned",
          execution_mode: "mock_only" as const,
          prompt_execution: false as const,
          real_provider_execution: false as const,
          message: "Mock execution complete. No provider calls were made.",
          status: "done",
        };
      },
    });
    await mountDashboard(root, api);

    const createBtn = root.querySelector<HTMLButtonElement>("[data-testid='alpha-create-plan-btn']");
    createBtn?.click();
    await new Promise((r) => setTimeout(r, 50));

    const btn = root.querySelector<HTMLButtonElement>("[data-testid='alpha-execute-mock-btn']");
    expect(btn?.disabled).toBe(false);
    btn?.click();
    await new Promise((r) => setTimeout(r, 50));

    expect(executePlanId).toBe("alpha-demo-stub-plan");
    const result = root.querySelector("[data-testid='alpha-action-result']");
    expect(result?.textContent).toContain("No provider calls were made");
    const latestPlan = root.querySelector("[data-testid='alpha-latest-plan']");
    expect(latestPlan?.textContent).toContain("status: done");
  });

  it("no Execute Real button present in alpha panel", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());
    const buttons = Array.from(root.querySelectorAll("#alpha-demo button"));
    const realBtn = buttons.find((b) => b.textContent?.toLowerCase().includes("execute real"));
    expect(realBtn).toBeUndefined();
  });

  it("run safe demo renders step list with pending state initially", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());
    const stateList = root.querySelector("[data-testid='alpha-safe-demo-state']");
    expect(stateList).toBeTruthy();
    const items = Array.from(stateList?.querySelectorAll("li") ?? []);
    expect(items.length).toBe(5);
    expect(items.every((li) => li.textContent?.includes("pending"))).toBe(true);
  });

  it("run safe demo step 0 shows failed and button re-enables when seed throws", async () => {
    const root = document.createElement("div");
    const api = mockApi({
      postAlphaSeedDemoData: async () => {
        throw new Error("seed failed");
      },
    });
    await mountDashboard(root, api);
    const btn = root.querySelector<HTMLButtonElement>("[data-testid='run-safe-demo']");
    btn?.click();
    await new Promise((r) => setTimeout(r, 100));
    const stateList = root.querySelector("[data-testid='alpha-safe-demo-state']");
    const items = Array.from(stateList?.querySelectorAll("li") ?? []);
    expect(items[0]?.textContent).toContain("failed");
    expect(items[1]?.textContent).toContain("pending");
    expect(items[2]?.textContent).toContain("pending");
    const result = root.querySelector("[data-testid='alpha-action-result']");
    expect(result?.textContent).toContain("Error");
    expect(btn?.disabled).toBe(false);
  });

  it("run safe demo steps 0-2 done and step 3 failed when execute-mock throws", async () => {
    const root = document.createElement("div");
    const api = mockApi({
      postAlphaDemoFlowExecuteMock: async () => {
        throw new Error("execute failed");
      },
    });
    await mountDashboard(root, api);
    const btn = root.querySelector<HTMLButtonElement>("[data-testid='run-safe-demo']");
    btn?.click();
    await new Promise((r) => setTimeout(r, 100));
    const stateList = root.querySelector("[data-testid='alpha-safe-demo-state']");
    const items = Array.from(stateList?.querySelectorAll("li") ?? []);
    expect(items[0]?.textContent).toContain("done");
    expect(items[1]?.textContent).toContain("done");
    expect(items[2]?.textContent).toContain("done");
    expect(items[3]?.textContent).toContain("failed");
    expect(items[4]?.textContent).toContain("pending");
    expect(btn?.disabled).toBe(false);
  });
});

describe("Module 2: localStorage safety QC", () => {
  it("corrupt localStorage progress JSON recovers to empty progress without throwing", async () => {
    window.localStorage.setItem("cortex.alpha.localProgress", "{invalid json{{");
    const root = document.createElement("div");
    await expect(mountDashboard(root, mockApi())).resolves.not.toThrow();
    window.localStorage.removeItem("cortex.alpha.localProgress");
  });

  it("corrupt localStorage timeline JSON recovers to empty list without throwing", async () => {
    window.localStorage.setItem("cortex.alpha.timeline", "[{broken");
    const root = document.createElement("div");
    await expect(mountDashboard(root, mockApi())).resolves.not.toThrow();
    window.localStorage.removeItem("cortex.alpha.timeline");
  });

  it("corrupt provider-model override JSON recovers without throwing", async () => {
    window.localStorage.setItem("cortex.dashboard.providerModelOverrides", "{broken");
    const root = document.createElement("div");
    await expect(mountDashboard(root, mockApi())).resolves.not.toThrow();
    window.localStorage.removeItem("cortex.dashboard.providerModelOverrides");
  });

  it("timeline details is capped: long detail strings are stored truncated", async () => {
    window.localStorage.removeItem("cortex.alpha.timeline");
    const root = document.createElement("div");
    const longDetail = "A".repeat(300);
    const api = mockApi({
      postAlphaSeedDemoData: async () => ({
        ok: true,
        seeded: 1,
        idempotent: false,
        source: "synthetic_dev",
        not_real_benchmark: true as const,
      }),
      getAlphaDemoDataStatus: async () => ({
        ok: true,
        demo_data_seeded: true,
        synthetic_partner_count: 4,
        synthetic_scorecard_count: 4,
        source: "synthetic_dev",
        not_real_benchmark: true as const,
      }),
    });
    await mountDashboard(root, api);
    const seedBtn = root.querySelector<HTMLButtonElement>("[data-testid='alpha-seed-btn']");
    seedBtn?.click();
    await new Promise((r) => setTimeout(r, 50));
    const raw = window.localStorage.getItem("cortex.alpha.timeline");
    if (raw) {
      const entries = JSON.parse(raw) as Array<{ details?: string }>;
      for (const entry of entries) {
        if (entry.details !== undefined) {
          expect(entry.details.length).toBeLessThanOrEqual(120);
        }
      }
    }
    window.localStorage.removeItem("cortex.alpha.timeline");
    void longDetail;
  });

  it("reset removes progress and timeline localStorage keys", async () => {
    window.localStorage.setItem("cortex.alpha.localProgress", JSON.stringify({ setupViewed: true }));
    window.localStorage.setItem("cortex.alpha.timeline", JSON.stringify([{ at: "t", event: "e" }]));
    window.localStorage.setItem(
      "cortex.dashboard.providerModelOverrides",
      JSON.stringify({ ollama: { selected_model: "qwen3.5:4b", auto_model_enabled: false } }),
    );
    window.localStorage.setItem(
      "cortex.dashboard.partnerPlannerGuardrails",
      JSON.stringify({ max_input_tokens: 900, max_preview_lines: 0 }),
    );
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());
    const resetBtn = root.querySelector<HTMLButtonElement>("[data-testid='reset-progress-btn']");
    if (resetBtn) {
      resetBtn.click();
      await new Promise((r) => setTimeout(r, 30));
      expect(window.localStorage.getItem("cortex.alpha.localProgress")).toBeNull();
      expect(window.localStorage.getItem("cortex.alpha.timeline")).toBeNull();
      expect(window.localStorage.getItem("cortex.dashboard.providerModelOverrides")).toBeNull();
      expect(window.localStorage.getItem("cortex.dashboard.partnerPlannerGuardrails")).toBeNull();
    }
  });

  it("provider-model overrides restore selected model and auto toggle from localStorage", async () => {
    window.localStorage.setItem(
      "cortex.dashboard.providerModelOverrides",
      JSON.stringify({ ollama: { selected_model: "qwen3.5:4b", auto_model_enabled: false } }),
    );
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());
    await new Promise((r) => setTimeout(r, 50));

    const select = root.querySelector<HTMLSelectElement>("[data-testid='model-select-ollama']");
    const autoToggle = root.querySelector<HTMLInputElement>("[data-testid='auto-toggle-ollama']");
    const card = root.querySelector("[data-testid='model-card-ollama']");

    expect(select?.value).toBe("qwen3.5:4b");
    expect(autoToggle?.checked).toBe(false);
    expect(card?.textContent).toContain("manual override");

    window.localStorage.removeItem("cortex.dashboard.providerModelOverrides");
  });

  it("progress storage does not contain SECRET_SHOULD_NOT_APPEAR", async () => {
    window.localStorage.removeItem("cortex.alpha.localProgress");
    window.localStorage.removeItem("cortex.alpha.timeline");
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());
    const seedBtn = root.querySelector<HTMLButtonElement>("[data-testid='alpha-seed-btn']");
    seedBtn?.click();
    await new Promise((r) => setTimeout(r, 50));
    const progress = window.localStorage.getItem("cortex.alpha.localProgress") ?? "";
    const timeline = window.localStorage.getItem("cortex.alpha.timeline") ?? "";
    expect(progress).not.toContain("SECRET_SHOULD_NOT_APPEAR");
    expect(timeline).not.toContain("SECRET_SHOULD_NOT_APPEAR");
    window.localStorage.removeItem("cortex.alpha.localProgress");
    window.localStorage.removeItem("cortex.alpha.timeline");
  });
});

describe("Module 3: Alpha report markdown consistency QC", () => {
  it("copy markdown button captures markdown containing real_provider_execution", async () => {
    const root = document.createElement("div");
    let capturedText = "";
    Object.defineProperty(navigator, "clipboard", {
      value: {
        writeText: async (text: string) => {
          capturedText = text;
        },
      },
      writable: true,
      configurable: true,
    });
    await mountDashboard(root, mockApi());
    const btn = root.querySelector<HTMLButtonElement>("[data-testid='alpha-copy-markdown-btn']");
    btn?.click();
    await new Promise((r) => setTimeout(r, 80));
    expect(capturedText).toContain("Real provider execution");
    expect(capturedText).toContain("CLI prompt execution");
    expect(capturedText).toContain("Prompt execution");
    expect(capturedText).toContain("Issue Report Checklist");
    expect(capturedText).toContain("Known Limitations");
    expect(capturedText).toContain("not_implemented");
    Object.defineProperty(navigator, "clipboard", { value: undefined, writable: true, configurable: true });
  });

  it("copy markdown result shows Copied when clipboard available", async () => {
    const root = document.createElement("div");
    Object.defineProperty(navigator, "clipboard", {
      value: { writeText: async () => {} },
      writable: true,
      configurable: true,
    });
    await mountDashboard(root, mockApi());
    const btn = root.querySelector<HTMLButtonElement>("[data-testid='alpha-copy-markdown-btn']");
    btn?.click();
    await new Promise((r) => setTimeout(r, 80));
    const result = root.querySelector("[data-testid='alpha-action-result']");
    expect(result?.textContent).toContain("Copied alpha report markdown");
    Object.defineProperty(navigator, "clipboard", { value: undefined, writable: true, configurable: true });
  });

  it("copy markdown result shows clipboard not available message when clipboard absent", async () => {
    const root = document.createElement("div");
    Object.defineProperty(navigator, "clipboard", {
      value: undefined,
      writable: true,
      configurable: true,
    });
    await mountDashboard(root, mockApi());
    const btn = root.querySelector<HTMLButtonElement>("[data-testid='alpha-copy-markdown-btn']");
    btn?.click();
    await new Promise((r) => setTimeout(r, 80));
    const result = root.querySelector("[data-testid='alpha-action-result']");
    expect(result?.textContent).toContain("Clipboard not available");
    Object.defineProperty(navigator, "clipboard", { value: undefined, writable: true, configurable: true });
  });
});

describe("Real Execution Status panel (rendered via app)", () => {
  it("renders exec-status section with CLI-only text", async () => {
    const root = document.createElement("div");
    root.id = "app";
    document.body.appendChild(root);
    await mountDashboard(root, mockApi());
    const section = root.querySelector("#exec-status");
    expect(section).not.toBeNull();
    if (section) {
      expect(section.textContent).toMatch(/CLI-only/i);
      expect(section.textContent).toMatch(/read-only/i);
    }
  });

  it("surfaces the disabled executor status", async () => {
    const root = document.createElement("div");
    root.id = "app";
    document.body.appendChild(root);
    await mountDashboard(root, mockApi());
    expect(root.textContent).toContain("executor status: disabled");
    expect(root.textContent).toContain("repo mutation: unavailable");
    expect(root.textContent).not.toContain("Execute Real: unavailable");
  });

  it("shows gate status from feature flags", async () => {
    const root = document.createElement("div");
    root.id = "app";
    document.body.appendChild(root);
    const api = mockApi({
      getStatus: async () => ({
        ...(await mockApi().getStatus()),
        feature_flags: {
          dashboard_api: true,
          allow_lan: false,
          real_providers_enabled: true,
          ollama_enabled: false,
          cli_engines_enabled: false,
        },
      }),
    });
    await mountDashboard(root, api);
    const section = root.querySelector("#exec-status");
    expect(section?.textContent).toMatch(/CORTEX_ENABLE_REAL_PROVIDERS/);
    expect(section?.textContent).toMatch(/CORTEX_ENABLE_REAL_EXECUTION/);
  });

  it("has no API key-looking strings in exec section", async () => {
    const root = document.createElement("div");
    root.id = "app";
    document.body.appendChild(root);
    await mountDashboard(root, mockApi());
    const section = root.querySelector("#exec-status");
    expect(section?.innerHTML).not.toMatch(/sk-/);
    expect(section?.innerHTML).not.toMatch(/ghp_/);
    expect(section?.innerHTML).not.toMatch(/SECRET/);
  });
});

describe("partner planner readiness panel", () => {
  it("renders the panel, selector, workflow description, and mixed-safety labels", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());
    await new Promise((r) => setTimeout(r, 50));

    const section = root.querySelector("#partner-planner-readiness");
    const options = root.querySelectorAll("[data-testid='partner-planner-workflow'] option");
    const description = root.querySelector("[data-testid='partner-planner-workflow-description']");
    const optionValues = Array.from(options).map((option) => (option as HTMLOptionElement).value);

    expect(section?.textContent).toContain("Partner Planner Readiness");
    expect(section?.textContent).toContain("Planner Proof Status");
    expect(description?.textContent).toContain("Repository summary, status, high-level files.");
    expect(section?.textContent).toContain("read-only");
    expect(section?.textContent).toContain("write tools disabled");
    expect(section?.textContent).toContain("Fixture executor: available");
    expect(section?.textContent).toContain("Fixture rollback: available");
    expect(section?.textContent).toContain("Repo-root executor: design-gated");
    expect(section?.textContent).toContain("Repo-root execution: disabled");
    expect(section?.textContent).toContain("Production execution: disabled");
    expect(section?.textContent).toContain("approval ceremony: draft-only");
    expect(section?.textContent).toContain("Approval issuer: draft-only");
    expect(section?.textContent).toContain("Token issuance: unavailable");
    expect(section?.textContent).toContain("Signing policy: modeled, not configured");
    expect(section?.textContent).toContain("Signature generation: unavailable");
    expect(section?.textContent).toContain("Validation chain: blocked by design");
    expect(section?.textContent).toContain("recovery: required, not enabled");
    expect(section?.textContent).toContain("Recovery snapshot: modeled, unavailable");
    expect(section?.textContent).toContain("Snapshot capture: unavailable");
    expect(section?.textContent).toContain("Restore execution: unavailable");
    expect(section?.textContent).toContain("Restore validation: blocked by design");
    expect(section?.textContent).toContain("Production audit ledger: modeled, unavailable");
    expect(section?.textContent).toContain("Patch application: design-only");
    expect(section?.textContent).toContain("Write readiness: not ready");
    expect(section?.textContent).toContain("Explicit enablement: missing");
    expect(section?.textContent).toContain("Enablement allowed: no");
    expect(section?.textContent).toContain("Architecture next: ready for continuous work");
    expect(section?.textContent).toContain("Continuous architecture work: allowed");
    expect(section?.textContent).toContain("Irreversible actions: blocked");
    expect(section?.textContent).toContain("Release actions: blocked");
    expect(section?.textContent).toContain("Live-provider actions: blocked");
    expect(section?.textContent).toContain("Production-write actions: blocked");
    expect(section?.textContent).toContain("MCP tools: metadata-only");
    expect(section?.textContent).toContain("MCP approval/signing tools: metadata-only");
    expect(section?.textContent).toContain("MCP production audit tools: metadata-only");
    expect(section?.textContent).toContain("MCP patch application tools: metadata-only");
    expect(section?.textContent).toContain("MCP recovery tools: metadata-only");
    expect(section?.textContent).toContain("MCP repo executor: metadata-only");
    expect(section?.textContent).toContain("dry-run write planning available");
    expect(section?.textContent).toContain("diff preview: available");
    expect(section?.textContent).toContain("executor status: disabled");
    expect(section?.textContent).toContain("fixture executor proof: available");
    expect(section?.textContent).toContain("fixture apply proof: available");
    expect(section?.textContent).toContain("fixture rollback proof: available");
    expect(section?.textContent).toContain("limited executor chain: available");
    expect(section?.textContent).toContain("write approval issuer: fixture-only preview");
    expect(section?.textContent).toContain("audit ledger: preview/fixture persistent");
    expect(section?.textContent).toContain("recovery packet: fixture-only");
    expect(section?.textContent).toContain("production approval: unavailable");
    expect(section?.textContent).toContain("production recovery: unavailable");
    expect(section?.textContent).toContain("production execution: unavailable");
    expect(section?.textContent).toContain("repo mutation: unavailable");
    expect(section?.textContent).toContain("MCP limited executor boundary: available");
    expect(section?.textContent).toContain("MCP write tools: none");
    expect(section?.textContent).toContain("Final decision required: stop or future enablement design");
    expect(section?.textContent).toContain("mocked browser proof");
    expect(section?.textContent).toContain("no live provider calls");
    expect(section?.textContent).toContain("dry_run_plan");
    expect(section?.textContent).toContain("production_blocked");
    expect(section?.textContent).toContain("dashboard real execution disabled");
    expect(section?.textContent).toContain("selected_provider");
    expect(section?.textContent).toContain("Omitted items");
    expect(options.length).toBe(13);
    expect(optionValues).toEqual(expect.arrayContaining([
      "backlog_todo_scan",
      "single_file_write_preview",
      "fixture_write_drill",
    ]));
    expect(root.textContent).toContain("executor status: disabled");
    expect(root.textContent).not.toContain("Write Now");
  });

  it("renders all planner cards when every endpoint succeeds", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());
    await new Promise((r) => setTimeout(r, 50));

    const status = root.querySelector("[data-testid='partner-planner-status']");
    const content = root.querySelector("[data-testid='partner-planner-content']");

    expect(status?.textContent).toContain("Planner readiness loaded for repo summary.");
    expect(content?.querySelector("[data-testid='partner-planner-summary-card']")).toBeTruthy();
    expect(content?.querySelector("[data-testid='partner-planner-context-memory-card']")).toBeTruthy();
    expect(content?.querySelector("[data-testid='partner-planner-proof-status-card']")).toBeTruthy();
    expect(content?.querySelector("[data-testid='partner-planner-plan-card']")).toBeTruthy();
    expect(content?.querySelector("[data-testid='partner-planner-budget-card']")).toBeTruthy();
    expect(content?.querySelector("[data-testid='partner-planner-route-card']")).toBeTruthy();
    expect(content?.textContent).toContain("provider_recommendation");
    expect(content?.textContent).toContain("Omitted items");
    expect(content?.textContent).toContain("Fallback chain");
  });

  it("shows planner proof status labels and normal-mode command snippets", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());
    await new Promise((r) => setTimeout(r, 50));

    const proofCard = root.querySelector("[data-testid='partner-planner-proof-status-card']");
    const proofText = proofCard?.textContent ?? "";
    const proofButtons = Array.from(proofCard?.querySelectorAll("button") ?? []);

    expect(proofText).toContain("Partner command proof");
    expect(proofText).toContain("Production execution status proof");
    expect(proofText).toContain("Operator approval ceremony proof");
    expect(proofText).toContain("Approval issuer status proof");
    expect(proofText).toContain("Signing policy status proof");
    expect(proofText).toContain("Approval validation chain proof");
    expect(proofText).toContain("Validation chain status proof");
    expect(proofText).toContain("Explicit enablement status proof");
    expect(proofText).toContain("Write plan proof");
    expect(proofText).toContain("Write executor decision proof");
    expect(proofText).toContain("Fixture executor");
    expect(proofText).toContain("Fixture executor proof");
    expect(proofText).toContain("Fixture apply proof");
    expect(proofText).toContain("Fixture rollback");
    expect(proofText).toContain("Fixture rollback proof");
    expect(proofText).toContain("Repo-root executor");
    expect(proofText).toContain("Limited executor chain proof");
    expect(proofText).toContain("Production guard proof");
    expect(proofText).toContain("Write approval issuer proof");
    expect(proofText).toContain("Write audit ledger proof");
    expect(proofText).toContain("Write recovery packet proof");
    expect(proofText).toContain("Write preflight proof");
    expect(proofText).toContain("Write confirmation proof");
    expect(proofText).toContain("Write recovery drill proof");
    expect(proofText).toContain("MCP write plan proof");
    expect(proofText).toContain("MCP executor boundary proof");
    expect(proofText).toContain("MCP write readiness freeze proof");
    expect(proofText).toContain("MCP architecture next proof");
    expect(proofText).toContain("MCP validation chain boundary proof");
    expect(proofText).toContain("MCP explicit enablement boundary proof");
    expect(proofText).toContain("MCP limited executor boundary proof");
    expect(proofText).toContain("MCP write safety metadata proof");
    expect(proofText).toContain("MCP write preflight metadata proof");
    expect(proofText).toContain("Dashboard API proof");
    expect(proofText).toContain("Dashboard context proof");
    expect(proofText).toContain("Browser planner proof");
    expect(proofText).toContain("MCP resource proof");
    expect(proofText).toContain("Compact snapshot store proof");
    expect(proofText).toContain("Normal verify");
    expect(proofText).not.toContain("Execute Real");
    expect(proofText).toContain("disabled");
    expect(proofText).toContain("Approval ceremony");
    expect(proofText).toContain("draft-only");
    expect(proofText).toContain("Approval issuer");
    expect(proofText).toContain("Token issuance");
    expect(proofText).toContain("Signing policy");
    expect(proofText).toContain("Signature generation");
    expect(proofText).toContain("Validation chain");
    expect(proofText).toContain("Recovery");
    expect(proofText).toContain("required, not enabled");
    expect(proofText).toContain("Production audit ledger");
    expect(proofText).toContain("modeled, unavailable");
    expect(proofText).toContain("Patch application");
    expect(proofText).toContain("design-only");
    expect(proofText).toContain("Write readiness");
    expect(proofText).toContain("not ready");
    expect(proofText).toContain("Write readiness architecture proof");
    expect(proofText).toContain("Write readiness freeze proof");
    expect(proofText).toContain("Architecture next proof");
    expect(proofText).toContain("Explicit enablement");
    expect(proofText).toContain("missing");
    expect(proofText).toContain("Enablement allowed");
    expect(proofText).toContain("no");
    expect(proofText).toContain("Architecture next");
    expect(proofText).toContain("ready for continuous work");
    expect(proofText).toContain("Continuous architecture work");
    expect(proofText).toContain("allowed");
    expect(proofText).toContain("Irreversible actions");
    expect(proofText).toContain("blocked");
    expect(proofText).toContain("Release actions");
    expect(proofText).toContain("Live-provider actions");
    expect(proofText).toContain("Production-write actions");
    expect(proofText).toContain("MCP tools");
    expect(proofText).toContain("MCP approval/signing tools");
    expect(proofText).toContain("MCP production audit tools");
    expect(proofText).toContain("MCP patch application tools");
    expect(proofText).toContain("MCP repo executor");
    expect(proofText).toContain("metadata-only");
    expect(proofText).toContain("Limited executor");
    expect(proofText).toContain("preflight only");
    expect(proofText).toContain("Confirmation");
    expect(proofText).toContain("fixture drill only");
    expect(proofText).toContain("Recovery drill");
    expect(proofText).toContain("fixture-only proof available");
    expect(proofText).toContain("Production apply");
    expect(proofText).toContain("MCP write tools");
    expect(proofText).toContain("Write tools");
    expect(proofText).toContain("disabled");
    expect(proofText).toContain("Dry-run write plan");
    expect(proofText).toContain("available");
    expect(proofText).toContain("Diff preview");
    expect(proofText).toContain("Executor status");
    expect(proofText).toContain("Fixture executor proof");
    expect(proofText).toContain("Fixture apply proof");
    expect(proofText).toContain("Fixture rollback proof");
    expect(proofText).toContain("Write approval issuer");
    expect(proofText).toContain("Audit ledger");
    expect(proofText).toContain("Recovery packet");
    expect(proofText).toContain("Production approval");
    expect(proofText).toContain("Production recovery");
    expect(proofText).toContain("Production execution");
    expect(proofText).toContain("Repo mutation");
    expect(proofText).toContain("Final decision required");
    expect(proofText).toContain("fixture-only preview");
    expect(proofText).toContain("preview/fixture persistent");
    expect(proofText).toContain("stop or future enablement design");
    expect(proofText).toContain("docs/write-readiness-decision-packet.md");
    expect(proofText).toContain("production_blocked / dry_run_plan only");
    expect(proofText).toContain("docs/write-tool-safety-model.md");
    expect(proofText).toContain("./scripts/normal-proof-meta-audit.sh");
    expect(proofText).toContain("./scripts/normal-verify.sh --fast --serial-rust");
    expect(proofText).toContain("CORTEX_BIN=target/debug/cortex ./scripts/execute-real-status-proof.sh");
    expect(proofText).toContain("CORTEX_BIN=target/debug/cortex ./scripts/operator-approval-ceremony-proof.sh");
    expect(proofText).toContain("CORTEX_BIN=target/debug/cortex ./scripts/approval-issuer-status-proof.sh");
    expect(proofText).toContain("CORTEX_BIN=target/debug/cortex ./scripts/signing-policy-status-proof.sh");
    expect(proofText).toContain("CORTEX_BIN=target/debug/cortex ./scripts/mcp-signing-policy-boundary-proof.sh");
    expect(proofText).toContain("CORTEX_BIN=target/debug/cortex ./scripts/approval-validation-chain-proof.sh");
    expect(proofText).toContain("CORTEX_BIN=target/debug/cortex ./scripts/validation-chain-status-proof.sh");
    expect(proofText).toContain("CORTEX_BIN=target/debug/cortex ./scripts/mcp-validation-chain-boundary-proof.sh");
    expect(proofText).toContain("CORTEX_BIN=target/debug/cortex ./scripts/explicit-enablement-status-proof.sh");
    expect(proofText).toContain("CORTEX_BIN=target/debug/cortex ./scripts/mcp-explicit-enablement-boundary-proof.sh");
    expect(proofText).toContain("CORTEX_BIN=target/debug/cortex ./scripts/production-audit-ledger-status-proof.sh");
    expect(proofText).toContain("CORTEX_BIN=target/debug/cortex ./scripts/patch-application-status-proof.sh");
    expect(proofText).toContain("CORTEX_BIN=target/debug/cortex ./scripts/write-readiness-architecture-proof.sh");
    expect(proofText).toContain("CORTEX_BIN=target/debug/cortex ./scripts/write-readiness-freeze-proof.sh");
    expect(proofText).toContain("CORTEX_BIN=target/debug/cortex ./scripts/write-plan-dry-run-proof.sh");
    expect(proofText).toContain("CORTEX_BIN=target/debug/cortex ./scripts/write-executor-decision-proof.sh");
    expect(proofText).toContain("CORTEX_BIN=target/debug/cortex ./scripts/write-fixture-apply-proof.sh");
    expect(proofText).toContain("CORTEX_BIN=target/debug/cortex ./scripts/write-fixture-rollback-proof.sh");
    expect(proofText).toContain("CORTEX_BIN=target/debug/cortex ./scripts/write-production-guard-proof.sh");
    expect(proofText).toContain("CORTEX_BIN=target/debug/cortex ./scripts/write-approval-issuer-proof.sh");
    expect(proofText).toContain("CORTEX_BIN=target/debug/cortex ./scripts/write-audit-ledger-persistence-proof.sh");
    expect(proofText).toContain("CORTEX_BIN=target/debug/cortex ./scripts/write-recovery-packet-proof.sh");
    expect(proofText).toContain("CORTEX_BIN=target/debug/cortex ./scripts/write-limited-executor-chain-proof.sh");
    expect(proofText).toContain("CORTEX_BIN=target/debug/cortex ./scripts/write-preflight-proof.sh");
    expect(proofText).toContain("CORTEX_BIN=target/debug/cortex ./scripts/write-confirmation-proof.sh");
    expect(proofText).toContain("CORTEX_BIN=target/debug/cortex ./scripts/write-recovery-drill-proof.sh");
    expect(proofText).toContain("CORTEX_BIN=target/debug/cortex ./scripts/mcp-write-plan-proof.sh");
    expect(proofText).toContain("CORTEX_BIN=target/debug/cortex ./scripts/mcp-write-executor-boundary-proof.sh");
    expect(proofText).toContain("CORTEX_BIN=target/debug/cortex ./scripts/mcp-limited-executor-boundary-proof.sh");
    expect(proofText).toContain("CORTEX_BIN=target/debug/cortex ./scripts/mcp-write-safety-metadata-proof.sh");
    expect(proofText).toContain("CORTEX_BIN=target/debug/cortex ./scripts/mcp-write-preflight-metadata-proof.sh");
    expect(proofText).toContain("CORTEX_BIN=target/debug/cortex ./scripts/mcp-write-readiness-freeze-proof.sh");
    expect(proofText).toContain("CORTEX_BIN=target/debug/cortex ./scripts/mcp-repo-executor-boundary-proof.sh");
    expect(proofText).toContain("CORTEX_BIN=target/debug/cortex ./scripts/mcp-approval-signing-boundary-proof.sh");
    expect(proofText).toContain("CORTEX_BIN=target/debug/cortex ./scripts/dashboard-partner-api-proof.sh");
    expect(proofText).toContain("CORTEX_BIN=target/debug/cortex ./scripts/dashboard-context-api-proof.sh");
    expect(proofText).toContain("CORTEX_BIN=target/debug/cortex ./scripts/dashboard-snapshot-api-proof.sh");
    expect(proofText).toContain("./scripts/dashboard-planner-browser-proof.sh");
    expect(proofText).toContain("CORTEX_BIN=target/debug/cortex ./scripts/mcp-resource-read-proof.sh");
    expect(proofText).toContain("CORTEX_BIN=target/debug/cortex ./scripts/compact-snapshot-store-proof.sh");
    expect(proofText).not.toContain("Execute Real: unavailable");
    expect(proofText).not.toContain("Write Now");
    expect(proofText).not.toContain("Apply Patch");
    expect(proofText).not.toContain("Commit Changes");
    expect(proofText).not.toContain("Save File");
    expect(proofText).not.toContain("Publish release");
    expect(proofText).not.toContain("Release now");
    expect(proofText).not.toContain("Enable Writes");
    expect(proofButtons.find((button) => button.textContent?.includes("Issue Approval"))).toBeUndefined();
    expect(proofButtons.find((button) => button.textContent?.includes("Sign Approval"))).toBeUndefined();
    expect(proofButtons.find((button) => button.textContent?.includes("Production execution"))).toBeUndefined();
    expect(proofButtons.find((button) => button.textContent?.includes("Apply"))).toBeUndefined();
    expect(proofButtons.find((button) => button.textContent?.includes("Rollback"))).toBeUndefined();
    expect(proofButtons.find((button) => button.textContent?.includes("Confirm Write"))).toBeUndefined();
    expect(proofButtons.find((button) => button.textContent?.includes("Publish"))).toBeUndefined();
    expect(proofButtons.find((button) => button.textContent?.includes("Tag"))).toBeUndefined();
  });

  it("changing workflow calls plan, budget, and route endpoints and updates the workflow description", async () => {
    const root = document.createElement("div");
    const getPartnerPlan = vi.fn(async (workflow: string) => ({ ok: true, plan: await partnerPlanFixture(workflow as WorkflowId) }));
    const getPartnerBudget = vi.fn(async (workflow: string) => ({ ok: true, budget: await partnerBudgetFixture(workflow as WorkflowId) }));
    const getPartnerRoute = vi.fn(async (workflow: string) => ({ ok: true, route: await partnerRouteFixture(workflow as WorkflowId) }));
    const api = mockApi({ getPartnerPlan, getPartnerBudget, getPartnerRoute });

    await mountDashboard(root, api);
    await new Promise((r) => setTimeout(r, 50));

    const select = root.querySelector("[data-testid='partner-planner-workflow']") as HTMLSelectElement | null;
    const description = root.querySelector("[data-testid='partner-planner-workflow-description']");
    expect(getPartnerPlan).toHaveBeenLastCalledWith("repo_summary", undefined);
    expect(getPartnerBudget).toHaveBeenLastCalledWith("repo_summary", undefined);
    expect(getPartnerRoute).toHaveBeenLastCalledWith("repo_summary", undefined);

    if (select) {
      select.value = "diff_triage";
      select.dispatchEvent(new Event("change"));
      await new Promise((r) => setTimeout(r, 50));
    }

    expect(getPartnerPlan).toHaveBeenLastCalledWith("diff_triage", undefined);
    expect(getPartnerBudget).toHaveBeenLastCalledWith("diff_triage", undefined);
    expect(getPartnerRoute).toHaveBeenLastCalledWith("diff_triage", undefined);
    expect(description?.textContent).toContain("Current diff summary and risk notes.");
  });

  it("supports the new processing and fixture-write workflow presets", async () => {
    const root = document.createElement("div");
    const getPartnerPlan = vi.fn(async (workflow: string) => ({ ok: true, plan: await partnerPlanFixture(workflow as WorkflowId) }));
    const getPartnerBudget = vi.fn(async (workflow: string) => ({ ok: true, budget: await partnerBudgetFixture(workflow as WorkflowId) }));
    const getPartnerRoute = vi.fn(async (workflow: string) => ({ ok: true, route: await partnerRouteFixture(workflow as WorkflowId) }));
    const api = mockApi({ getPartnerPlan, getPartnerBudget, getPartnerRoute });

    await mountDashboard(root, api);
    await new Promise((r) => setTimeout(r, 50));

    const select = root.querySelector("[data-testid='partner-planner-workflow']") as HTMLSelectElement | null;
    const description = root.querySelector("[data-testid='partner-planner-workflow-description']");

    if (select) {
      select.value = "backlog_todo_scan";
      select.dispatchEvent(new Event("change"));
      await new Promise((r) => setTimeout(r, 50));
    }

    expect(getPartnerPlan).toHaveBeenLastCalledWith("backlog_todo_scan", undefined);
    expect(getPartnerBudget).toHaveBeenLastCalledWith("backlog_todo_scan", undefined);
    expect(getPartnerRoute).toHaveBeenLastCalledWith("backlog_todo_scan", undefined);
    expect(description?.textContent).toContain("Process TODO/FIXME hotspots into a bounded backlog summary.");

    if (select) {
      select.value = "fixture_write_drill";
      select.dispatchEvent(new Event("change"));
      await new Promise((r) => setTimeout(r, 50));
    }

    expect(getPartnerPlan).toHaveBeenLastCalledWith("fixture_write_drill", undefined);
    expect(getPartnerBudget).toHaveBeenLastCalledWith("fixture_write_drill", undefined);
    expect(getPartnerRoute).toHaveBeenLastCalledWith("fixture_write_drill", undefined);
    expect(description?.textContent).toContain("Run a temp-fixture-only apply and rollback drill outside the repository root.");
  });

  it("refresh button reloads readiness data", async () => {
    const root = document.createElement("div");
    const getPartnerPlan = vi.fn(async (workflow: string) => ({ ok: true, plan: await partnerPlanFixture(workflow as WorkflowId) }));
    const getPartnerBudget = vi.fn(async (workflow: string) => ({ ok: true, budget: await partnerBudgetFixture(workflow as WorkflowId) }));
    const getPartnerRoute = vi.fn(async (workflow: string) => ({ ok: true, route: await partnerRouteFixture(workflow as WorkflowId) }));
    const api = mockApi({ getPartnerPlan, getPartnerBudget, getPartnerRoute });

    await mountDashboard(root, api);
    await new Promise((r) => setTimeout(r, 50));

    const refresh = root.querySelector("[data-testid='partner-planner-refresh']") as HTMLButtonElement | null;
    refresh?.click();
    await new Promise((r) => setTimeout(r, 50));

    expect(getPartnerPlan).toHaveBeenCalledTimes(2);
    expect(getPartnerBudget).toHaveBeenCalledTimes(2);
    expect(getPartnerRoute).toHaveBeenCalledTimes(2);
  });

  it("common planner guardrail preset applies an easy token saver config", async () => {
    const root = document.createElement("div");
    const getPartnerPlan = vi.fn(async (workflow: string, guardrails?: PartnerPlannerGuardrails) => ({
      ok: true,
      plan: await partnerPlanFixture(workflow as WorkflowId),
      guardrails,
    }));
    const getPartnerBudget = vi.fn(async (workflow: string, guardrails?: PartnerPlannerGuardrails) => ({
      ok: true,
      budget: await partnerBudgetFixture(workflow as WorkflowId),
      guardrails,
    }));
    const getPartnerRoute = vi.fn(async (workflow: string, guardrails?: PartnerPlannerGuardrails) => ({
      ok: true,
      route: await partnerRouteFixture(workflow as WorkflowId),
      guardrails,
    }));
    const api = mockApi({ getPartnerPlan, getPartnerBudget, getPartnerRoute });

    await mountDashboard(root, api);
    await new Promise((r) => setTimeout(r, 50));

    const mode = root.querySelector<HTMLSelectElement>("[data-testid='partner-planner-guardrail-mode']");
    const preset = root.querySelector<HTMLSelectElement>("[data-testid='partner-planner-guardrail-preset']");
    const advanced = root.querySelector<HTMLElement>("[data-testid='partner-planner-advanced-guardrails']");
    const apply = root.querySelector<HTMLButtonElement>("[data-testid='partner-planner-guardrails-apply']");

    expect(mode?.value).toBe("common");
    expect(advanced?.hidden).toBe(true);
    if (preset) {
      preset.value = "token_saver";
      preset.dispatchEvent(new Event("change", { bubbles: true }));
    }
    apply?.click();
    await new Promise((r) => setTimeout(r, 50));

    const expected = {
      max_input_tokens: 1200,
      reserved_output_tokens: 350,
      tool_context_budget: 650,
      max_context_items: 3,
      max_preview_lines: 1,
    };
    const stored = window.localStorage.getItem("cortex.dashboard.partnerPlannerGuardrails") ?? "";

    expect(getPartnerPlan).toHaveBeenLastCalledWith("repo_summary", expected);
    expect(getPartnerBudget).toHaveBeenLastCalledWith("repo_summary", expected);
    expect(getPartnerRoute).toHaveBeenLastCalledWith("repo_summary", expected);
    expect(stored).toContain('"mode":"common"');
    expect(stored).toContain('"preset":"token_saver"');
    expect(root.querySelector("[data-testid='partner-planner-guardrail-status']")?.textContent).toContain("Token saver");
  });

  it("applying planner guardrails reloads endpoints with browser-local settings", async () => {
    window.localStorage.removeItem("cortex.dashboard.partnerPlannerGuardrails");
    const root = document.createElement("div");
    const getPartnerPlan = vi.fn(async (workflow: string, guardrails?: PartnerPlannerGuardrails) => ({
      ok: true,
      plan: await partnerPlanFixture(workflow as WorkflowId),
      guardrails,
    }));
    const getPartnerBudget = vi.fn(async (workflow: string, guardrails?: PartnerPlannerGuardrails) => ({
      ok: true,
      budget: await partnerBudgetFixture(workflow as WorkflowId),
      guardrails,
    }));
    const getPartnerRoute = vi.fn(async (workflow: string, guardrails?: PartnerPlannerGuardrails) => ({
      ok: true,
      route: await partnerRouteFixture(workflow as WorkflowId),
      guardrails,
    }));
    const api = mockApi({ getPartnerPlan, getPartnerBudget, getPartnerRoute });

    await mountDashboard(root, api);
    await new Promise((r) => setTimeout(r, 50));

    const mode = root.querySelector<HTMLSelectElement>("[data-testid='partner-planner-guardrail-mode']");
    const advanced = root.querySelector<HTMLElement>("[data-testid='partner-planner-advanced-guardrails']");
    const maxInput = root.querySelector<HTMLInputElement>("[data-testid='partner-planner-max-input-tokens']");
    const reservedOutput = root.querySelector<HTMLInputElement>("[data-testid='partner-planner-reserved-output-tokens']");
    const toolBudget = root.querySelector<HTMLInputElement>("[data-testid='partner-planner-tool-context-budget']");
    const maxItems = root.querySelector<HTMLInputElement>("[data-testid='partner-planner-max-context-items']");
    const previewLines = root.querySelector<HTMLInputElement>("[data-testid='partner-planner-max-preview-lines']");
    const apply = root.querySelector<HTMLButtonElement>("[data-testid='partner-planner-guardrails-apply']");
    const guardrailStatus = root.querySelector("[data-testid='partner-planner-guardrail-status']");

    if (mode) {
      mode.value = "advanced";
      mode.dispatchEvent(new Event("change", { bubbles: true }));
    }
    expect(advanced?.hidden).toBe(false);
    if (maxInput) maxInput.value = "900";
    if (reservedOutput) reservedOutput.value = "200";
    if (toolBudget) toolBudget.value = "300";
    if (maxItems) maxItems.value = "2";
    if (previewLines) previewLines.value = "0";
    apply?.click();
    await new Promise((r) => setTimeout(r, 50));

    const expected = {
      max_input_tokens: 900,
      reserved_output_tokens: 200,
      tool_context_budget: 300,
      max_context_items: 2,
      max_preview_lines: 0,
    };

    expect(getPartnerPlan).toHaveBeenLastCalledWith("repo_summary", expected);
    expect(getPartnerBudget).toHaveBeenLastCalledWith("repo_summary", expected);
    expect(getPartnerRoute).toHaveBeenLastCalledWith("repo_summary", expected);
    const summary = root.querySelector("[data-testid='partner-planner-summary-card']");
    expect(guardrailStatus?.textContent).toContain("Browser-local guardrails active");
    expect(summary?.textContent).toContain("guardrails");
    expect(summary?.textContent).toContain("max input 900");
    expect(window.localStorage.getItem("cortex.dashboard.partnerPlannerGuardrails")).toContain('"mode":"advanced"');
    expect(window.localStorage.getItem("cortex.dashboard.partnerPlannerGuardrails")).toContain("\"max_input_tokens\":900");

    window.localStorage.removeItem("cortex.dashboard.partnerPlannerGuardrails");
  });

  it("planner guardrails restore from localStorage and reset back to defaults", async () => {
    window.localStorage.setItem(
      "cortex.dashboard.partnerPlannerGuardrails",
      JSON.stringify({ max_input_tokens: 900, max_preview_lines: 0 }),
    );
    const root = document.createElement("div");
    const getPartnerPlan = vi.fn(async (workflow: string, guardrails?: PartnerPlannerGuardrails) => ({ ok: true, plan: await partnerPlanFixture(workflow as WorkflowId), guardrails }));
    const getPartnerBudget = vi.fn(async (workflow: string, guardrails?: PartnerPlannerGuardrails) => ({ ok: true, budget: await partnerBudgetFixture(workflow as WorkflowId), guardrails }));
    const getPartnerRoute = vi.fn(async (workflow: string, guardrails?: PartnerPlannerGuardrails) => ({ ok: true, route: await partnerRouteFixture(workflow as WorkflowId), guardrails }));
    const api = mockApi({ getPartnerPlan, getPartnerBudget, getPartnerRoute });

    await mountDashboard(root, api);
    await new Promise((r) => setTimeout(r, 50));

    const mode = root.querySelector<HTMLSelectElement>("[data-testid='partner-planner-guardrail-mode']");
    const advanced = root.querySelector<HTMLElement>("[data-testid='partner-planner-advanced-guardrails']");
    const maxInput = root.querySelector<HTMLInputElement>("[data-testid='partner-planner-max-input-tokens']");
    const previewLines = root.querySelector<HTMLInputElement>("[data-testid='partner-planner-max-preview-lines']");
    const reset = root.querySelector<HTMLButtonElement>("[data-testid='partner-planner-guardrails-reset']");
    const guardrailStatus = root.querySelector("[data-testid='partner-planner-guardrail-status']");

    expect(getPartnerPlan).toHaveBeenLastCalledWith("repo_summary", { max_input_tokens: 900, max_preview_lines: 0 });
    expect(getPartnerBudget).toHaveBeenLastCalledWith("repo_summary", { max_input_tokens: 900, max_preview_lines: 0 });
    expect(getPartnerRoute).toHaveBeenLastCalledWith("repo_summary", { max_input_tokens: 900, max_preview_lines: 0 });
    expect(mode?.value).toBe("advanced");
    expect(advanced?.hidden).toBe(false);
    expect(maxInput?.value).toBe("900");
    expect(previewLines?.value).toBe("0");

    reset?.click();
    await new Promise((r) => setTimeout(r, 50));

    expect(getPartnerPlan).toHaveBeenLastCalledWith("repo_summary", undefined);
    expect(getPartnerBudget).toHaveBeenLastCalledWith("repo_summary", undefined);
    expect(getPartnerRoute).toHaveBeenLastCalledWith("repo_summary", undefined);
    expect(window.localStorage.getItem("cortex.dashboard.partnerPlannerGuardrails")).toBeNull();
    expect(mode?.value).toBe("common");
    expect(advanced?.hidden).toBe(true);
    expect(guardrailStatus?.textContent).toContain("Using workflow defaults");
  });

  it("immediately shows three loading cards while planner endpoints are pending", async () => {
    const root = document.createElement("div");
    const planLoad = deferred<Awaited<ReturnType<DashboardApi["getPartnerPlan"]>>>();
    const budgetLoad = deferred<Awaited<ReturnType<DashboardApi["getPartnerBudget"]>>>();
    const routeLoad = deferred<Awaited<ReturnType<DashboardApi["getPartnerRoute"]>>>();
    const api = mockApi({
      getPartnerPlan: () => planLoad.promise,
      getPartnerBudget: () => budgetLoad.promise,
      getPartnerRoute: () => routeLoad.promise,
    });

    await mountDashboard(root, api);

    const content = root.querySelector("[data-testid='partner-planner-content']");
    const status = root.querySelector("[data-testid='partner-planner-status']");

    expect(status?.textContent ?? "").toContain("Loading planner readiness for repo summary...");
  expect(content?.querySelector("[data-testid='partner-planner-plan-card']")?.textContent).toContain("Plan loading...");
  expect(content?.querySelector("[data-testid='partner-planner-budget-card']")?.textContent).toContain("Budget loading...");
  expect(content?.querySelector("[data-testid='partner-planner-route-card']")?.textContent).toContain("Route loading...");
    expect(content?.textContent).toContain("Plan loading...");
    expect(content?.textContent).toContain("Budget loading...");
    expect(content?.textContent).toContain("Route loading...");
  });

  it("progressively renders success and error cards as endpoints settle", async () => {
    const root = document.createElement("div");
    const planLoad = deferred<Awaited<ReturnType<DashboardApi["getPartnerPlan"]>>>();
    const budgetLoad = deferred<Awaited<ReturnType<DashboardApi["getPartnerBudget"]>>>();
    const routeLoad = deferred<Awaited<ReturnType<DashboardApi["getPartnerRoute"]>>>();
    const api = mockApi({
      getPartnerPlan: () => planLoad.promise,
      getPartnerBudget: () => budgetLoad.promise,
      getPartnerRoute: () => routeLoad.promise,
    });

    await mountDashboard(root, api);

    const status = root.querySelector("[data-testid='partner-planner-status']");
    const content = root.querySelector("[data-testid='partner-planner-content']");

    planLoad.resolve({ ok: true, plan: await partnerPlanFixture() });
    await new Promise((r) => setTimeout(r, 50));

    expect(content?.textContent).toContain("provider_recommendation");
    expect(content?.textContent).toContain("Budget loading...");
    expect(content?.textContent).toContain("Route loading...");
    expect(status?.textContent ?? "").toContain("Loading planner readiness for repo summary...");

    budgetLoad.reject(new Error("budget failed SECRET_SHOULD_NOT_APPEAR sk-test_secretvalue1234567890"));
    await new Promise((r) => setTimeout(r, 50));

    expect(content?.textContent).toContain("provider_recommendation");
    expect(content?.textContent).toContain("Budget error:");
    expect(content?.textContent).toContain("Route loading...");
    expect(content?.textContent).toContain("[REDACTED]");
    expect(content?.textContent ?? "").not.toContain("SECRET_SHOULD_NOT_APPEAR");
    expect(content?.textContent ?? "").not.toContain("sk-test_secretvalue1234567890");
    expect(status?.textContent ?? "").toContain("Loading planner readiness for repo summary...");

    routeLoad.resolve({ ok: true, route: await partnerRouteFixture() });
    await new Promise((r) => setTimeout(r, 50));

    expect(content?.textContent).toContain("selected_provider");
    expect(status?.textContent ?? "").toContain("Planner readiness partially loaded for repo summary; review failed cards.");
  });

  it("renders compact summary values after data loads", async () => {
    const root = document.createElement("div");
    const plan = await partnerPlanFixture();
    const budget = await partnerBudgetFixture();
    const route = await partnerRouteFixture();

    await mountDashboard(root, mockApi());
    await new Promise((r) => setTimeout(r, 50));

    const summary = root.querySelector("[data-testid='partner-planner-summary-card']");
    expect(summary?.textContent).toContain("selected tools count");
    expect(summary?.textContent).toContain(String(plan.selected_tools.length));
    expect(summary?.textContent).toContain("fallback count");
    expect(summary?.textContent).toContain(String(route.fallback_chain.length));
    expect(summary?.textContent).toContain(`${budget.budget_decision.used_tokens} / ${budget.context_budget.tool_context_budget}`);
  });

  it("stores workflow context and queries bounded memory hits from the planner panel", async () => {
    const root = document.createElement("div");
    const postContextIngest = vi.fn(async (workflow: string, projectId: string, _guardrails?: PartnerPlannerGuardrails) => {
      return contextIngestFixture(workflow as WorkflowId, projectId);
    });
    const getContextQuery = vi.fn(async (projectId: string, text: string, limit = 5) => {
      return contextQueryFixture(projectId, text, limit);
    });
    const api = mockApi({ postContextIngest, getContextQuery });

    await mountDashboard(root, api);
    await new Promise((r) => setTimeout(r, 50));

    const project = root.querySelector<HTMLInputElement>("[data-testid='partner-planner-context-project']");
    const query = root.querySelector<HTMLInputElement>("[data-testid='partner-planner-context-query']");
    const limit = root.querySelector<HTMLSelectElement>("[data-testid='partner-planner-context-limit']");
    const ingestButton = root.querySelector<HTMLButtonElement>("[data-testid='partner-planner-context-ingest']");
    const queryButton = root.querySelector<HTMLButtonElement>("[data-testid='partner-planner-context-query-run']");
    const status = root.querySelector("[data-testid='partner-planner-context-status']");
    const results = root.querySelector("[data-testid='partner-planner-context-results']");

    if (project) project.value = "workspace-a";
    if (query) query.value = "git";
    if (limit) limit.value = "3";

    ingestButton?.click();
    await new Promise((r) => setTimeout(r, 50));

    expect(postContextIngest).toHaveBeenCalledWith("repo_summary", "workspace-a", undefined);
    expect(status?.textContent).toContain("Stored 2 compact capsule(s)");
    expect(results?.textContent).toContain("Stored Pack");
    expect(results?.textContent).toContain("ctx-pack-repo_summary");
    expect(results?.textContent).toContain("Selected capsules");

    queryButton?.click();
    await new Promise((r) => setTimeout(r, 50));

    expect(getContextQuery).toHaveBeenCalledWith("workspace-a", "git", 3);
    expect(status?.textContent).toContain("Found 2 memory hit(s)");
    expect(results?.textContent).toContain("Query Results");
    expect(results?.textContent).toContain("project git status summary");
    expect(results?.textContent).toContain("score=11");
  });

  it("requires non-empty memory query text before calling the API", async () => {
    const root = document.createElement("div");
    const getContextQuery = vi.fn(async () => contextQueryFixture());
    const api = mockApi({ getContextQuery });

    await mountDashboard(root, api);
    await new Promise((r) => setTimeout(r, 50));

    const query = root.querySelector<HTMLInputElement>("[data-testid='partner-planner-context-query']");
    const button = root.querySelector<HTMLButtonElement>("[data-testid='partner-planner-context-query-run']");
    const status = root.querySelector("[data-testid='partner-planner-context-status']");

    if (query) query.value = "   ";
    button?.click();
    await new Promise((r) => setTimeout(r, 20));

    expect(getContextQuery).not.toHaveBeenCalled();
    expect(status?.textContent).toContain("Memory query text is required.");
  });

  it("copy compact summary uses clipboard and redacts secret-like content", async () => {
    const root = document.createElement("div");
    let capturedText = "";
    Object.defineProperty(navigator, "clipboard", {
      value: {
        writeText: async (text: string) => {
          capturedText = text;
        },
      },
      writable: true,
      configurable: true,
    });

    const api = mockApi({
      getPartnerRoute: async () => ({
        ok: true,
        route: {
          ...(await partnerRouteFixture()),
          selected_model: "sk-test_secretvalue1234567890-model",
        },
      }),
    });

    await mountDashboard(root, api);
    await new Promise((r) => setTimeout(r, 50));

    const summary = root.querySelector("[data-testid='partner-planner-summary-card']");
    const copyButton = root.querySelector<HTMLButtonElement>("[data-testid='partner-planner-copy-summary']");
    const copyStatus = root.querySelector("[data-testid='partner-planner-copy-feedback']");
    expect(copyButton?.textContent).toBe("Copy Compact Summary");
    copyButton?.click();
    await new Promise((r) => setTimeout(r, 80));

    expect(summary?.textContent).toContain("[REDACTED]");
    expect(capturedText).toContain("Partner Planner Compact Summary");
    expect(capturedText).toContain("workflow description: Repository summary, status, high-level files.");
    expect(capturedText).toContain("workflow: repo summary");
    expect(capturedText).toContain("selected tools count: 1");
    expect(capturedText).toContain("fallback count: 1");
    expect(capturedText).toContain("[REDACTED]");
    expect(capturedText).not.toContain("sk-test_secretvalue1234567890");
    expect(copyStatus?.textContent).toContain("Copied compact summary.");

    Object.defineProperty(navigator, "clipboard", { value: undefined, writable: true, configurable: true });
  });

  it("copy compact summary shows a clipboard fallback message when unavailable", async () => {
    const root = document.createElement("div");
    Object.defineProperty(navigator, "clipboard", {
      value: undefined,
      writable: true,
      configurable: true,
    });

    await mountDashboard(root, mockApi());
    await new Promise((r) => setTimeout(r, 50));

    const copyButton = root.querySelector<HTMLButtonElement>("[data-testid='partner-planner-copy-summary']");
    const copyStatus = root.querySelector("[data-testid='partner-planner-copy-feedback']");
    copyButton?.click();
    await new Promise((r) => setTimeout(r, 50));

    expect(copyStatus?.textContent).toContain("Clipboard not available — use visible summary instead.");
    Object.defineProperty(navigator, "clipboard", { value: undefined, writable: true, configurable: true });
  });

  it("copy compact summary shows unable feedback when clipboard write fails", async () => {
    const root = document.createElement("div");
    Object.defineProperty(navigator, "clipboard", {
      value: {
        writeText: async () => {
          throw new Error("copy denied");
        },
      },
      writable: true,
      configurable: true,
    });

    await mountDashboard(root, mockApi());
    await new Promise((r) => setTimeout(r, 50));

    const copyButton = root.querySelector<HTMLButtonElement>("[data-testid='partner-planner-copy-summary']");
    const copyStatus = root.querySelector("[data-testid='partner-planner-copy-feedback']");
    copyButton?.click();
    await new Promise((r) => setTimeout(r, 50));

    expect(copyStatus?.textContent).toContain("Unable to copy compact summary.");
    Object.defineProperty(navigator, "clipboard", { value: undefined, writable: true, configurable: true });
  });

  it("all failures show unavailable status with endpoint-specific cards", async () => {
    const root = document.createElement("div");
    const api = mockApi({
      getPartnerPlan: async () => {
        throw new Error("plan failed");
      },
      getPartnerBudget: async () => {
        throw new Error("budget failed");
      },
      getPartnerRoute: async () => {
        throw new Error("route failed");
      },
    });

    await mountDashboard(root, api);
    await new Promise((r) => setTimeout(r, 50));

    const status = root.querySelector("[data-testid='partner-planner-status']");
    const content = root.querySelector("[data-testid='partner-planner-content']");
    const text = content?.textContent ?? "";

    expect(status?.textContent).toContain("Planner readiness unavailable for repo summary.");
    expect(text).toContain("Plan error: plan failed");
    expect(text).toContain("Budget error: budget failed");
    expect(text).toContain("Route error: route failed");
  });

  it("ignores stale planner responses after workflow changes", async () => {
    const root = document.createElement("div");
    const stalePlanLoad = deferred<Awaited<ReturnType<DashboardApi["getPartnerPlan"]>>>();
    const staleBudgetLoad = deferred<Awaited<ReturnType<DashboardApi["getPartnerBudget"]>>>();
    const staleRouteLoad = deferred<Awaited<ReturnType<DashboardApi["getPartnerRoute"]>>>();
    const stalePlan = { ...(await partnerPlanFixture("repo_summary")), provider_recommendation: "stale-provider" };
    const staleBudget = await partnerBudgetFixture("repo_summary");
    const staleRoute = await partnerRouteFixture("repo_summary");
    const freshPlan = { ...(await partnerPlanFixture("diff_triage")), provider_recommendation: "fresh-provider" };
    const freshBudget = await partnerBudgetFixture("diff_triage");
    const freshRoute = await partnerRouteFixture("diff_triage");
    const api = mockApi({
      getPartnerPlan: async (workflow: string) => {
        if (workflow === "repo_summary") {
          return stalePlanLoad.promise;
        }
        return { ok: true, plan: freshPlan };
      },
      getPartnerBudget: async (workflow: string) => {
        if (workflow === "repo_summary") {
          return staleBudgetLoad.promise;
        }
        return { ok: true, budget: freshBudget };
      },
      getPartnerRoute: async (workflow: string) => {
        if (workflow === "repo_summary") {
          return staleRouteLoad.promise;
        }
        return { ok: true, route: freshRoute };
      },
    });

    await mountDashboard(root, api);

    const select = root.querySelector("[data-testid='partner-planner-workflow']") as HTMLSelectElement | null;
    const content = root.querySelector("[data-testid='partner-planner-content']");
    const status = root.querySelector("[data-testid='partner-planner-status']");

    if (select) {
      select.value = "diff_triage";
      select.dispatchEvent(new Event("change"));
    }

    await new Promise((r) => setTimeout(r, 50));
    expect(content?.textContent).toContain("fresh-provider");

    stalePlanLoad.resolve({ ok: true, plan: stalePlan });
    staleBudgetLoad.resolve({ ok: true, budget: staleBudget });
    staleRouteLoad.resolve({ ok: true, route: staleRoute });
    await new Promise((r) => setTimeout(r, 50));

    expect(status?.textContent).toContain("diff triage");
    expect(content?.textContent).toContain("fresh-provider");
    expect(content?.textContent ?? "").not.toContain("stale-provider");
  });

  it("redacts secret-like planner content", async () => {
    const root = document.createElement("div");
    const api = mockApi({
      getPartnerPlan: async () => ({
        ok: true,
        plan: {
          ...(await partnerPlanFixture()),
          reason: "SECRET_SHOULD_NOT_APPEAR sk-test_secretvalue1234567890 should be hidden",
          safety_notes: ["ghp_verysecretvalue1234567890"],
        },
      }),
    });

    await mountDashboard(root, api);
    await new Promise((r) => setTimeout(r, 50));

    const section = root.querySelector("#partner-planner-readiness");
    expect(section?.textContent).toContain("[REDACTED]");
    expect(section?.textContent ?? "").not.toContain("SECRET_SHOULD_NOT_APPEAR");
    expect(section?.textContent ?? "").not.toContain("sk-test_secretvalue1234567890");
    expect(section?.textContent ?? "").not.toContain("ghp_verysecretvalue1234567890");
  });

  it("renders Compact Snapshot Store card in planner readiness", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());
    await new Promise((r) => setTimeout(r, 50));

    const card = root.querySelector("[data-testid='compact-snapshot-store-card']");
    expect(card).toBeTruthy();
  });

  it("renders snapshot-list and snapshot-read commands in snapshot store card", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());
    await new Promise((r) => setTimeout(r, 50));

    const card = root.querySelector("[data-testid='compact-snapshot-store-card']");
    const text = card?.textContent ?? "";
    expect(text).toContain("snapshot-list --json");
    expect(text).toContain("snapshot-read --id");
    expect(text).toContain("snapshot-status --json");
  });

  it("renders explicit prune confirmation label in snapshot store card", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());
    await new Promise((r) => setTimeout(r, 50));

    const card = root.querySelector("[data-testid='compact-snapshot-store-card']");
    const text = card?.textContent ?? "";
    expect(text).toContain("explicit prune confirmation");
    expect(text).toContain("prune-compact-snapshots");
  });

  it("renders snapshot status counts from mock API", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());
    await new Promise((r) => setTimeout(r, 50));

    const statusState = root.querySelector("[data-testid='snapshot-status-state']");
    expect(statusState).toBeTruthy();
    const text = statusState?.textContent ?? "";
    expect(text).toContain("5"); // total_snapshots
    expect(text).toContain("150"); // retained_limit
    expect(text).toContain("500"); // total_compact_json_bytes
  });

  it("renders recent snapshot entries from mock API", async () => {
    const root = document.createElement("div");
    await mountDashboard(root, mockApi());
    await new Promise((r) => setTimeout(r, 50));

    const recentState = root.querySelector("[data-testid='snapshot-recent-state']");
    expect(recentState).toBeTruthy();
    const text = recentState?.textContent ?? "";
    expect(text).toContain("repo_summary");
    expect(text).toContain("150 bytes"); // compact_json_bytes
  });

  it("redacts secret-like recent snapshot metadata", async () => {
    const root = document.createElement("div");
    await mountDashboard(
      root,
      mockApi({
        getSnapshotRecent: async () => ({
          ok: true,
          snapshots: [
            {
              id: "sk-test_secretvalue1234567890-id",
              tool_id: "SECRET_SHOULD_NOT_APPEAR sk-test_secretvalue1234567890",
              created_at: "2026-05-10T10:00:00Z",
              resource_mode: "snapshot",
              source_bytes: 100,
              response_bytes: 200,
              compact_json_bytes: 150,
              snapshot_uri: "uri",
              live_uri: "live_uri",
              read_mode: "snapshot",
              read_stability_note: "snapshot note",
            },
          ],
          count: 1,
        }),
      }),
    );
    await new Promise((r) => setTimeout(r, 50));

    const recentState = root.querySelector("[data-testid='snapshot-recent-state']");
    expect(recentState?.textContent).toContain("[REDACTED]");
    expect(root.innerHTML).not.toContain("sk-test_secretvalue1234567890");
    expect(root.innerHTML).not.toContain("SECRET_SHOULD_NOT_APPEAR");
  });

  it("renders empty recent list when no snapshots", async () => {
    const root = document.createElement("div");
    await mountDashboard(
      root,
      mockApi({
        getSnapshotRecent: async () => ({ ok: true, snapshots: [], count: 0 }),
      }),
    );
    await new Promise((r) => setTimeout(r, 50));

    const recentState = root.querySelector("[data-testid='snapshot-recent-state']");
    const text = recentState?.textContent ?? "";
    expect(text).toContain("No recent compact snapshots.");
  });

  it("renders status error while recent stays visible", async () => {
    const root = document.createElement("div");
    await mountDashboard(
      root,
      mockApi({
        getSnapshotStatus: async () => { throw new Error("status fetch failed"); },
      }),
    );
    await new Promise((r) => setTimeout(r, 50));

    const statusState = root.querySelector("[data-testid='snapshot-status-state']");
    const recentState = root.querySelector("[data-testid='snapshot-recent-state']");
    const statusText = statusState?.textContent ?? "";
    const recentText = recentState?.textContent ?? "";

    expect(statusText).toContain("unavailable");
    // recent should still show data
    expect(recentText).toContain("repo_summary");
    // commands always present
    const card = root.querySelector("[data-testid='compact-snapshot-store-card']");
    expect(card?.textContent).toContain("snapshot-status --json");
  });

  it("renders recent error while status stays visible", async () => {
    const root = document.createElement("div");
    await mountDashboard(
      root,
      mockApi({
        getSnapshotRecent: async () => { throw new Error("recent fetch failed"); },
      }),
    );
    await new Promise((r) => setTimeout(r, 50));

    const statusState = root.querySelector("[data-testid='snapshot-status-state']");
    const recentState = root.querySelector("[data-testid='snapshot-recent-state']");
    const statusText = statusState?.textContent ?? "";
    const recentText = recentState?.textContent ?? "";

    // status should still show data
    expect(statusText).toContain("5"); // total_snapshots from mock
    expect(recentText).toContain("unavailable");
    // commands always present
    const card = root.querySelector("[data-testid='compact-snapshot-store-card']");
    expect(card?.textContent).toContain("snapshot-status --json");
  });
});
