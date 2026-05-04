import { describe, expect, it } from "vitest";
import { computeWizardProgress } from "./progress";

function byId<T extends { id: string }>(rows: T[], id: string): T {
  const row = rows.find((item) => item.id === id);
  if (!row) throw new Error("missing step: " + id);
  return row;
}

describe("computeWizardProgress", () => {
  it("keeps stable step ids and reports warnings on missing setup", () => {
    const steps = computeWizardProgress({
      systemStatus: null,
      configStatus: null,
      providers: [],
      cliEngines: [],
      validations: [],
      mcpResources: [],
      mcpSnippet: null,
    });

    expect(steps.map((s) => s.id)).toEqual([
      "system_check",
      "config_check",
      "providers",
      "cli_engines",
      "mcp_setup",
      "safety",
      "finish",
    ]);
    for (const step of steps.filter((s) => s.status === "warning" || s.status === "error")) {
      expect(step.actionable_next_step.length).toBeGreaterThan(0);
    }
  });

  it("marks providers as warning when API keys are missing", () => {
    const steps = computeWizardProgress({
      systemStatus: { cortex_binary_path: "./target/release/cortex", cortex_mcp_binary_path: "./target/release/cortex-mcp" },
      configStatus: { provider_config_valid: true, cli_engine_config_valid: true, provider_count: 1 },
      providers: [{ provider_id: "openrouter", enabled: true, api_key_env: "OPENROUTER_API_KEY", api_key_present: false }],
      cliEngines: [],
      validations: [],
      mcpResources: [],
      mcpSnippet: null,
    });

    expect(byId(steps, "providers").status).toBe("warning");
    expect(byId(steps, "providers").actionable_next_step.length).toBeGreaterThan(0);
  });

  it("marks cli engines warning when configured but unavailable", () => {
    const steps = computeWizardProgress({
      systemStatus: { cortex_binary_path: "./target/release/cortex", cortex_mcp_binary_path: "./target/release/cortex-mcp" },
      configStatus: { provider_config_valid: true, cli_engine_config_valid: true, provider_count: 1 },
      providers: [{ provider_id: "openrouter", enabled: true, api_key_env: "OPENROUTER_API_KEY", api_key_present: true }],
      cliEngines: [{ engine_id: "opencode_cli", enabled: true }],
      validations: [{ engine_id: "opencode_cli", executable_available: false, probe_status: "unavailable" }],
      mcpResources: [],
      mcpSnippet: null,
    });

    expect(byId(steps, "cli_engines").status).toBe("warning");
    expect(byId(steps, "cli_engines").actionable_next_step.length).toBeGreaterThan(0);
  });

  it("marks mcp warning when snippet still has placeholder path", () => {
    const steps = computeWizardProgress({
      systemStatus: { cortex_binary_path: "./target/release/cortex", cortex_mcp_binary_path: "./target/release/cortex-mcp" },
      configStatus: { provider_config_valid: true, cli_engine_config_valid: true, provider_count: 1 },
      providers: [{ provider_id: "openrouter", enabled: true, api_key_env: "OPENROUTER_API_KEY", api_key_present: true }],
      cliEngines: [{ engine_id: "opencode_cli", enabled: true }],
      validations: [{ engine_id: "opencode_cli", executable_available: true, probe_status: "ok" }],
      mcpResources: ["cortex://capabilities/local-readonly-tools"],
      mcpSnippet: { command: "/path/to/cortex-mcp" },
    });

    expect(byId(steps, "mcp_setup").status).toBe("warning");
  });

  it("marks finish ok when all core setup states are healthy", () => {
    const steps = computeWizardProgress({
      systemStatus: { cortex_binary_path: "./target/release/cortex", cortex_mcp_binary_path: "./target/release/cortex-mcp" },
      configStatus: { provider_config_valid: true, cli_engine_config_valid: true, provider_count: 2 },
      providers: [
        { provider_id: "openrouter", enabled: true, api_key_env: "OPENROUTER_API_KEY", api_key_present: true },
        { provider_id: "ollama_local", enabled: true, api_key_env: null, api_key_present: false },
      ],
      cliEngines: [{ engine_id: "opencode_cli", enabled: true }],
      validations: [{ engine_id: "opencode_cli", executable_available: true, probe_status: "ok" }],
      mcpResources: ["cortex://capabilities/local-readonly-tools"],
      mcpSnippet: { command: "./target/release/cortex-mcp" },
    });

    expect(byId(steps, "finish").status).toBe("ok");
    for (const step of steps.filter((s) => s.status === "warning" || s.status === "error")) {
      expect(step.actionable_next_step.length).toBeGreaterThan(0);
    }
  });
});
