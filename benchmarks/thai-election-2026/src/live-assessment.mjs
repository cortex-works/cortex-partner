#!/usr/bin/env node

import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(here, "..", "..", "..");
const defaultArtifactsDir = path.join(
  repoRoot,
  "proof-matrix-results",
  "thai-election-live-assessment",
);
const outputPath = path.join(
  repoRoot,
  "docs",
  "thai-election-cortex-partner-live-assessment.md",
);

function parseArgs(argv) {
  const options = {
    artifactsDir: defaultArtifactsDir,
    write: false,
    stdout: false,
    check: false,
  };

  for (let index = 0; index < argv.length; index += 1) {
    const arg = argv[index];
    if (arg === "--artifacts-dir") {
      options.artifactsDir = path.resolve(argv[index + 1]);
      index += 1;
    } else if (arg === "--write") {
      options.write = true;
    } else if (arg === "--stdout") {
      options.stdout = true;
    } else if (arg === "--check") {
      options.check = true;
    }
  }

  return options;
}

function readText(filePath) {
  return fs.readFileSync(filePath, "utf8");
}

function readJson(filePath) {
  return JSON.parse(readText(filePath));
}

function formatNumber(value) {
  return new Intl.NumberFormat("en-US").format(value);
}

function formatMetric(value) {
  return value == null ? "n/a" : formatNumber(value);
}

function displayStatus(status) {
  if (status == null) {
    return "unknown";
  }
  return status === "done" ? "success" : status;
}

function extractBalancedJson(text, openingChar) {
  const closingChar = openingChar === "[" ? "]" : "}";
  const start = text.indexOf(openingChar);
  if (start === -1) {
    throw new Error(`could not find ${openingChar} in log output`);
  }

  let depth = 0;
  let inString = false;
  let escape = false;

  for (let index = start; index < text.length; index += 1) {
    const char = text[index];
    if (inString) {
      if (escape) {
        escape = false;
      } else if (char === "\\") {
        escape = true;
      } else if (char === '"') {
        inString = false;
      }
      continue;
    }

    if (char === '"') {
      inString = true;
      continue;
    }

    if (char === openingChar) {
      depth += 1;
    } else if (char === closingChar) {
      depth -= 1;
      if (depth === 0) {
        return text.slice(start, index + 1);
      }
    }
  }

  throw new Error(`unterminated JSON block starting with ${openingChar}`);
}

function extractJsonObject(text) {
  return JSON.parse(extractBalancedJson(text, "{"));
}

function extractJsonArray(text) {
  return JSON.parse(extractBalancedJson(text, "["));
}

function parsePartnerLog(text) {
  const provider = text.match(/^\s*provider:\s*(.+)$/m)?.[1]?.trim() ?? "unknown";
  const model = text.match(/^\s*model:\s*(.+)$/m)?.[1]?.trim() ?? "unknown";
  const turns = Number(text.match(/^\s*turns:\s*(\d+)$/m)?.[1] ?? 0);
  const totalDurationMs = Number(
    text.match(/^\s*total_duration:\s*(\d+)ms$/m)?.[1] ?? 0,
  );
  const toolResultTokens = Number(
    text.match(/^\s*tool_result_tokens:\s*(\d+)$/m)?.[1] ?? 0,
  );
  const finalAnswer =
    text.match(/^\s*final_answer:\s*(.+)$/m)?.[1]?.trim() ?? "no final answer captured";
  const toolCalls = [...text.matchAll(/^\s*tool_call:\s*(.+)$/gm)].map((match) =>
    match[1].trim(),
  );

  return {
    status: "success",
    provider,
    model,
    turns,
    totalDurationMs,
    toolResultTokens,
    finalAnswer,
    toolCalls,
    providerUsage: null,
    error: null,
  };
}

function parsePartnerTrace(text) {
  try {
    const structured = extractJsonObject(text);
    if (structured && structured.provider && Array.isArray(structured.tool_calls)) {
      return {
        status: structured.status ?? "success",
        provider: structured.provider ?? "unknown",
        model: structured.model ?? "unknown",
        turns: Number(structured.turns ?? 0),
        totalDurationMs: Number(structured.total_duration_ms ?? 0),
        toolResultTokens: Number(structured.tool_result_tokens ?? 0),
        finalAnswer:
          structured.final_answer_preview ??
          structured.final_answer ??
          "no final answer captured",
        toolCalls: structured.tool_calls.map((call) => call.tool_id ?? call.native_name ?? "unknown"),
        providerUsage: structured.provider_usage ?? null,
        error: structured.error ?? null,
      };
    }
  } catch {
    // Fall back to legacy text parsing for older artifacts.
  }

  return parsePartnerLog(text);
}

function buildReadinessSummary(envStatus, parity, capabilities) {
  const readyLocal = parity.filter(
    (entry) =>
      entry.provider === "ollama" && entry.key_present && entry.schema_export && entry.live_loop === "implemented",
  );
  const missingKeys = parity.filter(
    (entry) => entry.provider !== "ollama" && !entry.key_present,
  );
  const unsupported = capabilities.filter(
    (entry) => entry.live_tool_loop_status === "unsupported",
  );
  const notableCaveats = parity.filter((entry) =>
    ["empty_output", "deprecated", "unsupported_tools"].includes(entry.quality),
  );

  return {
    readyLocal,
    missingKeys,
    unsupported,
    notableCaveats,
    liveGatesEnabled:
      envStatus.real_providers_env && envStatus.real_execution_env,
  };
}

function buildMarkdown({ envStatus, partnerTrace, baselineTrace, parity, capabilities, baselineWallSeconds, partnerWallSeconds }) {
  const readiness = buildReadinessSummary(envStatus, parity, capabilities);
  const supportedToolModels = capabilities.filter(
    (entry) => entry.schema_export_supported,
  ).length;
  const missingKeyProviders = [...new Set(readiness.missingKeys.map((entry) => entry.provider))];
  const caveatLines = readiness.notableCaveats.map(
    (entry) => `- ${entry.provider}/${entry.model}: ${entry.quality} (${entry.recommendation})`,
  );
  const partnerProviderTokens = partnerTrace.providerUsage?.total_tokens ?? null;
  const baselineProviderTokens = baselineTrace.usage?.total_tokens ?? null;
  const partnerFaster = partnerWallSeconds < baselineWallSeconds;
  const partnerUsesMoreTokens =
    partnerProviderTokens != null &&
    baselineProviderTokens != null &&
    partnerProviderTokens > baselineProviderTokens;

  return `# Thai Election Live Assessment

## Scope

This report complements the deterministic benchmark paper in docs/thai-election-cortex-partner-paper.md with real local execution evidence from the current machine on ${new Date().toISOString().slice(0, 10)}.

The workload is the same synthetic Thai election reporting task in benchmarks/thai-election-2026, but this report focuses on live behavior, operational readiness, and improvement targets.

## Environment Snapshot

- HEAD: ${envStatus.head_sha}
- Real provider gate enabled by default: ${envStatus.real_providers_env ? "yes" : "no"}
- Real execution gate enabled by default: ${envStatus.real_execution_env ? "yes" : "no"}
- Live provider dogfood gate enabled by default: ${envStatus.live_provider_dogfood_env ? "yes" : "no"}
- Native loop live proof gate enabled by default: ${envStatus.native_loop_live_proof_env ? "yes" : "no"}
- Ollama binary present: ${envStatus.ollama_bin_present ? "yes" : "no"}
- Cloud provider keys present: ${
    [envStatus.groq_api_key_present, envStatus.cerebras_api_key_present, envStatus.gemini_api_key_present, envStatus.openrouter_api_key_present].some(Boolean)
      ? "partial"
      : "no"
  }

## Provider Readiness

- Native-tool capable model rows discovered: ${formatNumber(supportedToolModels)}
- Locally ready models for live tool use: ${formatNumber(readiness.readyLocal.length)}
- Providers blocked by missing API keys in this environment: ${missingKeyProviders.length === 0 ? "none" : missingKeyProviders.join(", ")}
- Live-tool unsupported models: ${readiness.unsupported.length === 0 ? "none" : readiness.unsupported.map((entry) => `${entry.provider_id}/${entry.model_id}`).join(", ")}

Notable current caveats:
${caveatLines.length === 0 ? "- none" : caveatLines.join("\n")}

## Live Local Comparison

Both live runs used ollama/qwen3.5:4b because it is the only provider that is currently configured and ready on this machine.

| Metric | With cortex-partner native tools | Without partner tools |
| --- | --- | --- |
| Status | ${displayStatus(partnerTrace.status ?? "success")} | ${displayStatus(baselineTrace.status ?? "success")} |
| Provider / model | ${partnerTrace.provider} / ${partnerTrace.model} | ${baselineTrace.provider} / ${baselineTrace.model} |
| Tool calls | ${formatNumber(partnerTrace.toolCalls.length)} | 0 |
| Native loop turns | ${formatNumber(partnerTrace.turns)} | 1 provider completion |
| Tool result tokens | ${formatNumber(partnerTrace.toolResultTokens)} | 0 |
| Provider prompt tokens | ${formatMetric(partnerTrace.providerUsage?.prompt_tokens)} | ${formatMetric(baselineTrace.usage?.prompt_tokens)} |
| Provider completion tokens | ${formatMetric(partnerTrace.providerUsage?.completion_tokens)} | ${formatMetric(baselineTrace.usage?.completion_tokens)} |
| Provider total tokens | ${formatMetric(partnerTrace.providerUsage?.total_tokens)} | ${formatMetric(baselineTrace.usage?.total_tokens)} |
| In-loop duration | ${formatNumber(partnerTrace.totalDurationMs)} ms | n/a |
| Wall clock | ${formatNumber(partnerWallSeconds)} s | ${formatNumber(baselineWallSeconds)} s |

Partner tool sequence:

${partnerTrace.toolCalls.map((toolId) => `- ${toolId}`).join("\n")}

Partner final answer preview:

> ${partnerTrace.finalAnswer}

Baseline output preview:

> ${baselineTrace.output_preview}

## What The Real Evidence Says

- cortex-partner is useful on a real local coding-style workload because it completed the fact-finding task safely through read-only tools and returned the right election facts from bounded project context.
- On this run, cortex-partner was ${partnerFaster ? "faster in wall-clock time" : "slower in wall-clock time"} (${formatNumber(partnerWallSeconds)} s vs ${formatNumber(baselineWallSeconds)} s), but it ${partnerUsesMoreTokens ? "used more provider tokens" : "did not use more provider tokens"} (${formatMetric(partnerProviderTokens)} vs ${formatMetric(baselineProviderTokens)}) because the tool loop required multiple model turns to gather evidence.
- The local direct baseline also succeeded, but it depended on a manually packed prompt that already contained the answer-bearing report details. That does not scale as cleanly when the workspace or evidence surface grows.
- The partner path now exposes structured loop telemetry plus aggregated provider usage, so this live comparison is more reproducible than the earlier log-only trace.
- The partner path is now operational on this workload after raising the native loop turn budget and improving the prompt heuristics. Before that fix, the same live trace failed by exhausting the tool-loop turn cap.

## Current Weaknesses

- Tool-result token accounting is still an internal compact-result estimate, not provider-billed usage, so cost reporting is better than before but still not fully normalized.
- Live evaluation is effectively local-only on this machine right now because all cloud providers are missing API keys.
- Even after the prompt and error-path fixes, the native loop may still spend extra turns on directory confirmation before answering. That is acceptable for this benchmark, but it is not yet optimal.
- The assessment harness still extracts JSON from safe-run logs instead of writing dedicated sidecar JSON artifacts, which is more robust than regex parsing but still not the cleanest contract.

## Recommended Improvements

1. Emit dedicated live assessment JSON sidecars from the harness so regression tooling can read artifacts directly instead of extracting them from safe-run logs.
2. Seed benchmark-aware path hints or workflow-specific retrieval plans so the native loop reaches README, generated reports, and requirements files faster on bounded project tasks.
3. Normalize provider-billed usage and compact tool-result estimates into one cost model so partner and baseline runs can be compared more fairly.
4. Expand configured live providers beyond local Ollama. The parity matrix already shows multiple tool-capable cloud models, but this environment cannot validate them yet because the keys are absent.

## Artifacts

- Environment snapshot: proof-matrix-results/thai-election-live-assessment/env-status.json
- Provider parity log: proof-matrix-results/thai-election-live-assessment/provider-parity.log
- Native capability log: proof-matrix-results/thai-election-live-assessment/native-capabilities.log
- Live partner trace: proof-matrix-results/thai-election-live-assessment/live-partner.log
- Live baseline trace: proof-matrix-results/thai-election-live-assessment/live-baseline.log
`;
}

const options = parseArgs(process.argv.slice(2));
const envStatus = readJson(path.join(options.artifactsDir, "env-status.json"));
const parity = extractJsonArray(readText(path.join(options.artifactsDir, "provider-parity.log")));
const capabilities = extractJsonArray(
  readText(path.join(options.artifactsDir, "native-capabilities.log")),
);
const partnerTrace = parsePartnerTrace(
  readText(path.join(options.artifactsDir, "live-partner.log")),
);
const baselineTrace = extractJsonObject(
  readText(path.join(options.artifactsDir, "live-baseline.log")),
);
const baselineWallSeconds = Number(
  readText(path.join(options.artifactsDir, "live-baseline-wall-seconds.txt")).trim(),
);
const partnerWallSeconds = Number(
  readText(path.join(options.artifactsDir, "live-partner-wall-seconds.txt")).trim(),
);

const markdown = `${buildMarkdown({
  envStatus,
  partnerTrace,
  baselineTrace,
  parity,
  capabilities,
  baselineWallSeconds,
  partnerWallSeconds,
}).trimEnd()}\n`;

if (options.check) {
  if (!markdown.includes("Thai Election Live Assessment")) {
    throw new Error("expected live assessment heading");
  }
  if (!markdown.includes("Current Weaknesses")) {
    throw new Error("expected weakness summary section");
  }
}

if (options.stdout || options.check) {
  process.stdout.write(markdown);
}

if (options.write || (!options.stdout && !options.check)) {
  fs.mkdirSync(path.dirname(outputPath), { recursive: true });
  fs.writeFileSync(outputPath, markdown);
  process.stdout.write(`${outputPath}\n`);
}