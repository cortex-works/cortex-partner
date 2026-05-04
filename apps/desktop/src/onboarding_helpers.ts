export const PROVIDER_HELP: Record<string, { helpText: string; docsHint: string }> = {
  openrouter: {
    helpText: "Cloud routing hub. Free tier available. Set OPENROUTER_API_KEY.",
    docsHint: "Get key at: openrouter.ai/keys",
  },
  openrouter_free: {
    helpText: "Cloud routing hub. Free tier available. Set OPENROUTER_API_KEY.",
    docsHint: "Get key at: openrouter.ai/keys",
  },
  groq: {
    helpText: "Fast inference. Generous free tier. Set GROQ_API_KEY.",
    docsHint: "Get key at: console.groq.com",
  },
  groq_free: {
    helpText: "Fast inference. Generous free tier. Set GROQ_API_KEY.",
    docsHint: "Get key at: console.groq.com",
  },
  cerebras: {
    helpText: "High-throughput inference. Set CEREBRAS_API_KEY.",
    docsHint: "Get key at: cloud.cerebras.ai",
  },
  cerebras_free: {
    helpText: "High-throughput inference. Set CEREBRAS_API_KEY.",
    docsHint: "Get key at: cloud.cerebras.ai",
  },
  ollama_local: {
    helpText: "Local model server. No API key required.",
    docsHint: "Install at: ollama.com",
  },
};

export function providerHelp(id: string): { helpText: string; docsHint: string } | null {
  if (id in PROVIDER_HELP) return PROVIDER_HELP[id] ?? null;
  const base = id.replace(/_free$/, "").replace(/_cloud$/, "").replace(/_pro$/, "");
  return PROVIDER_HELP[base] ?? null;
}

export function hasPlaceholderMcpPath(snippet: unknown): boolean {
  if (snippet === null || snippet === undefined) return false;
  const raw = JSON.stringify(snippet);
  return raw.includes("/path/to/") || raw.includes("CORTEX_MCP_PATH");
}

export function buildCliProbeCommand(engineId: string): string {
  return "cargo run --bin cortex -- cli-engine probe " + engineId;
}

export function buildCliPromptValidationCommand(engineId: string): string {
  return "cargo run --bin cortex -- cli-engine run --engine-id " + engineId + " --text \"test\"";
}
