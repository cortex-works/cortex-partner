export type StepStatus = "pending" | "ok" | "warning" | "error";

export type WizardStep = {
  id: string;
  title: string;
  status: StepStatus;
  short_summary: string;
  actionable_next_step: string;
};

type AnyObject = Record<string, unknown>;

export type ProgressInput = {
  systemStatus: AnyObject | null;
  configStatus: AnyObject | null;
  providers: AnyObject[];
  cliEngines: AnyObject[];
  validations: AnyObject[];
  mcpResources: string[];
  mcpSnippet: AnyObject | null;
};

export function computeWizardProgress(input: ProgressInput): WizardStep[] {
  const {
    systemStatus,
    configStatus,
    providers,
    cliEngines,
    validations,
    mcpResources,
    mcpSnippet,
  } = input;

  let systemStep: StepStatus = "pending";
  let systemSummary = "Not yet checked.";
  let systemNext = "Open System Check to validate your environment.";
  if (systemStatus !== null) {
    const hasBinary = Boolean(systemStatus["cortex_binary_path"]);
    const hasMcp = Boolean(systemStatus["cortex_mcp_binary_path"]);
    if (hasBinary && hasMcp) {
      systemStep = "ok";
      systemSummary = "Cortex binary and MCP binary found.";
      systemNext = "Proceed to Config Check.";
    } else if (hasBinary) {
      systemStep = "warning";
      systemSummary = "Cortex binary found; MCP binary not detected.";
      systemNext = "Run: cargo build --release to build cortex-mcp.";
    } else {
      systemStep = "warning";
      systemSummary = "Cortex binary not found in expected path.";
      systemNext = "Run: cargo build --release in cortex-partner root.";
    }
  }

  let configStep: StepStatus = "pending";
  let configSummary = "Config not yet validated.";
  let configNext = "Click Validate Config on the System Check page.";
  if (configStatus !== null) {
    const providerValid = Boolean(configStatus["provider_config_valid"]);
    const cliValid = configStatus["cli_engine_config_valid"] !== false;
    if (providerValid && cliValid) {
      const count = Number(configStatus["provider_count"] ?? 0);
      configStep = "ok";
      configSummary = `Config valid. ${count} provider(s) configured.`;
      configNext = "Proceed to Providers.";
    } else {
      configStep = "error";
      configSummary = "Config has validation errors.";
      configNext = "Run: cargo run --bin cortex -- config validate";
    }
  }

  let providersStep: StepStatus = "pending";
  let providersSummary = "No providers loaded.";
  let providersNext = "Open Providers page.";
  if (providers.length > 0) {
    const withKey = providers.filter((p) => Boolean(p["api_key_present"]));
    const enabled = providers.filter((p) => Boolean(p["enabled"]));
    if (withKey.length > 0 && enabled.length > 0) {
      providersStep = "ok";
      providersSummary = `${withKey.length}/${providers.length} provider(s) have API keys present.`;
      providersNext = "Providers ready. Proceed to CLI Engines.";
    } else if (withKey.length === 0) {
      providersStep = "warning";
      providersSummary = `${providers.length} provider(s) configured, no API keys detected.`;
      providersNext = "Add API key env vars to enable cloud providers.";
    } else {
      providersStep = "warning";
      providersSummary = `${providers.length} provider(s) configured but none enabled.`;
      providersNext = "Enable providers in default-providers.json.";
    }
  }

  let cliStep: StepStatus = "pending";
  let cliSummary = "No CLI engines configured.";
  let cliNext = "Open CLI Engines page.";
  if (cliEngines.length > 0) {
    const validatedOk = validations.filter(
      (v) => v["probe_status"] === "ok" || Boolean(v["executable_available"]),
    );
    if (validations.length === 0) {
      cliStep = "warning";
      cliSummary = `${cliEngines.length} CLI engine(s) configured, not yet validated.`;
      cliNext = "Run: cargo run --bin cortex -- cli-engine validation-report";
    } else if (validatedOk.length > 0) {
      cliStep = "ok";
      cliSummary = `${validatedOk.length}/${cliEngines.length} CLI engine(s) validated available.`;
      cliNext = "CLI engines ready.";
    } else {
      cliStep = "warning";
      cliSummary = "CLI engines configured but none validated as available.";
      cliNext = "Run: cargo run --bin cortex -- cli-engine probe <engine_id>";
    }
  }

  const hasCapabilities = mcpResources.includes("cortex://capabilities/local-readonly-tools");
  const snippetRaw = mcpSnippet ? JSON.stringify(mcpSnippet) : "";
  const hasPlaceholderPath =
    snippetRaw.includes("/path/to/") || snippetRaw.includes("CORTEX_MCP_PATH");
  let mcpStep: StepStatus = "pending";
  let mcpSummary = "MCP resources not yet loaded.";
  let mcpNext = "Open MCP Setup page.";
  if (mcpResources.length > 0 && mcpSnippet !== null) {
    if (hasPlaceholderPath) {
      mcpStep = "warning";
      mcpSummary = `${mcpResources.length} MCP resource(s). Snippet path still placeholder.`;
      mcpNext = "Replace placeholder path with your local cortex-mcp binary path.";
    } else {
      mcpStep = hasCapabilities ? "ok" : "warning";
      mcpSummary = `${mcpResources.length} MCP resource(s). Snippet ready to copy.`;
      mcpNext = "Copy snippet and paste into your MCP client config.";
    }
  } else if (mcpResources.length > 0) {
    mcpStep = "warning";
    mcpSummary = `${mcpResources.length} MCP resource(s). Generate snippet.`;
    mcpNext = "Click Generate Snippet on the MCP Setup page.";
  }

  const allCoreStatuses: StepStatus[] = [systemStep, configStep, providersStep, cliStep, mcpStep];
  const finishStatus: StepStatus = allCoreStatuses.every(
    (s) => s !== "pending" && s !== "error",
  )
    ? "ok"
    : "pending";
  const finishSummary =
    finishStatus === "ok"
      ? "Setup flow complete. Run suggested commands."
      : "Complete earlier steps to finish setup.";

  return [
    {
      id: "system_check",
      title: "System Check",
      status: systemStep,
      short_summary: systemSummary,
      actionable_next_step: systemNext,
    },
    {
      id: "config_check",
      title: "Config Check",
      status: configStep,
      short_summary: configSummary,
      actionable_next_step: configNext,
    },
    {
      id: "providers",
      title: "Providers",
      status: providersStep,
      short_summary: providersSummary,
      actionable_next_step: providersNext,
    },
    {
      id: "cli_engines",
      title: "CLI Engines",
      status: cliStep,
      short_summary: cliSummary,
      actionable_next_step: cliNext,
    },
    {
      id: "mcp_setup",
      title: "MCP Setup",
      status: mcpStep,
      short_summary: mcpSummary,
      actionable_next_step: mcpNext,
    },
    {
      id: "safety",
      title: "Safety",
      status: "ok",
      short_summary: "Wizard is read-only. No secrets exposed.",
      actionable_next_step: "Review Safety page for policy details.",
    },
    {
      id: "finish",
      title: "Finish",
      status: finishStatus,
      short_summary: finishSummary,
      actionable_next_step: "Run: ./scripts/desktop-smoke.sh",
    },
  ];
}
