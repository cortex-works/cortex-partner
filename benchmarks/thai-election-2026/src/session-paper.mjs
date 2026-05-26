#!/usr/bin/env node

import fs from "node:fs";
import path from "node:path";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";

import {
  BASELINE_FILE_ORDER,
  PARTNER_TOOL_PLAN,
  REPORT_OUTPUT_PATH,
  analyzeElection,
  buildEvidenceChecklist,
  compactToolText,
  formatNumber,
  formatPercent,
} from "./election-analysis.mjs";

const BENCHMARK_SCENARIO = "thai_election_reporting_2026_large";
const args = new Set(process.argv.slice(2));
const here = path.dirname(fileURLToPath(import.meta.url));
const benchmarkRoot = path.resolve(here, "..");
const repoRoot = path.resolve(here, "..", "..", "..");
const docsOutputPath = path.join(repoRoot, "docs", "thai-election-cortex-partner-paper.md");
const dataPath = path.join(benchmarkRoot, "data", "feb-2026-simulated-results.json");
const data = JSON.parse(fs.readFileSync(dataPath, "utf8"));
const freshnessInputs = [
  path.join(repoRoot, "Cargo.toml"),
  path.join(repoRoot, "Cargo.lock"),
  path.join(repoRoot, "cortex-cli", "src", "main.rs"),
  path.join(repoRoot, "cortex-cli", "src", "partner_cli.rs"),
  path.join(repoRoot, "cortex-cli", "src", "token_bench.rs"),
];

function estimateTokens(text) {
  return Math.max(1, Math.ceil(text.length / 4));
}

function binaryIsFresh(candidate) {
  if (!fs.existsSync(candidate)) {
    return false;
  }
  const binaryMtime = fs.statSync(candidate).mtimeMs;
  return freshnessInputs.every(
    (inputPath) => !fs.existsSync(inputPath) || binaryMtime >= fs.statSync(inputPath).mtimeMs,
  );
}

function resolveCortexCommand() {
  const configured = process.env.CORTEX_BIN;
  if (configured) {
    const absolute = path.isAbsolute(configured)
      ? configured
      : path.join(repoRoot, configured);
    if (binaryIsFresh(absolute)) {
      return { command: absolute, prefix: [] };
    }
  }

  const built = path.join(repoRoot, "target", "debug", "cortex");
  if (binaryIsFresh(built)) {
    return { command: built, prefix: [] };
  }

  return {
    command: "cargo",
    prefix: [
      "run",
      "--quiet",
      "--manifest-path",
      path.join(repoRoot, "Cargo.toml"),
      "--bin",
      "cortex",
      "--",
    ],
  };
}

function runCortexJson(argsList) {
  const { command, prefix } = resolveCortexCommand();
  const output = execFileSync(command, [...prefix, ...argsList], {
    cwd: repoRoot,
    encoding: "utf8",
  });
  return JSON.parse(output);
}

function loadBaselineContext() {
  return BASELINE_FILE_ORDER.map((relativePath) => {
    const text = fs.readFileSync(path.join(repoRoot, relativePath), "utf8");
    return `## ${relativePath}\n${text}`;
  }).join("\n\n");
}

function truncateToTokenBudget(text, tokenBudget) {
  const charBudget = Math.max(tokenBudget * 4, 1);
  return text.slice(0, charBudget);
}

function evaluateCoverage(contextText, checklist) {
  return checklist.map((item) => ({
    ...item,
    matched: item.patterns.every((pattern) => pattern.test(contextText)),
  }));
}

function coverageSummary(results) {
  const matched = results.filter((result) => result.matched).length;
  return {
    matched,
    total: results.length,
    percent: results.length === 0 ? 0 : (matched / results.length) * 100,
  };
}

function yesNo(value) {
  return value ? "yes" : "no";
}

function buildPaper() {
  const analysis = analyzeElection(data);
  const checklist = buildEvidenceChecklist(data);
  const benchmark = runCortexJson([
    "partner",
    "benchmark-tokens",
    "--scenario",
    BENCHMARK_SCENARIO,
    "--partner-workflow",
    "--json",
  ]);
  const compactTools = PARTNER_TOOL_PLAN.map(([toolId, toolArgs]) =>
    runCortexJson([
      "tools",
      "dynamic-run",
      toolId,
      "--json-args",
      JSON.stringify(toolArgs),
      "--compact",
    ]),
  );

  const partnerContext = compactTools.map((tool) => compactToolText(tool)).join("\n\n");
  const rawBaseline = loadBaselineContext();
  const equalBudgetBaseline = truncateToTokenBudget(
    rawBaseline,
    benchmark.compact_workflow_input_tokens,
  );

  const partnerEvidence = evaluateCoverage(partnerContext, checklist);
  const baselineEvidence = evaluateCoverage(equalBudgetBaseline, checklist);
  const partnerCoverage = coverageSummary(partnerEvidence);
  const baselineCoverage = coverageSummary(baselineEvidence);
  const reportLink = `${path.dirname(REPORT_OUTPUT_PATH)}/${path.basename(REPORT_OUTPUT_PATH)}`;

  return `# Thai Election Cortex Partner Benchmark Paper

## Objective

Compare one session that uses cortex-partner compact context against one raw-context baseline on the same synthetic Thai election reporting workload.

The workload is implemented in benchmarks/thai-election-2026 and exports a markdown briefing to ${reportLink}. All data is simulated.

## Workload

- Benchmark scenario id: ${BENCHMARK_SCENARIO}
- Task: review the simulated February 2026 election reporting system, validate the main reporting claims, and prepare a concise briefing.
- Synthetic guardrail: the fixture explicitly labels the dataset as synthetic benchmark data only.
- Reporting system outcome: ${analysis.leadingParty.name} leads with ${formatNumber(analysis.leadingParty.total_seats)} seats, while ${analysis.cleanestMajority.party_names.join(" + ")} forms the cleanest majority at ${formatNumber(analysis.cleanestMajority.seat_total)} seats.

## Session Design

| Session | Context strategy | Context sources |
| --- | --- | --- |
| With cortex-partner | Read-only compact tool results with summaries, previews, and resource refs | directory list, README preview, requirements preview, generated report preview, targeted repo search |
| Without cortex-partner | Raw file concatenation without tool compaction | README, requirements, app source, analysis module, raw JSON dataset, generated report |

## Results

| Metric | With cortex-partner | Without cortex-partner |
| --- | --- | --- |
| Estimated input tokens | ${formatNumber(benchmark.compact_workflow_input_tokens)} | ${formatNumber(benchmark.baseline_input_tokens)} |
| Estimated total tokens | ${formatNumber(benchmark.total_tokens_estimate)} | ${formatNumber(benchmark.baseline_total_tokens)} |
| Compact tool context tokens | ${formatNumber(benchmark.compact_tool_context_tokens)} | 0 |
| Avoided raw tool context tokens | ${formatNumber(benchmark.avoided_tool_context_tokens)} | 0 |
| Input reduction | ${formatPercent(benchmark.input_reduction_percent)} | baseline |
| Total reduction | ${formatPercent(benchmark.total_reduction_percent)} | baseline |
| Evidence coverage at the partner budget | ${partnerCoverage.matched}/${partnerCoverage.total} | ${baselineCoverage.matched}/${baselineCoverage.total} |
| Accuracy proxy at the partner budget | ${formatPercent(partnerCoverage.percent)} | ${formatPercent(baselineCoverage.percent)} |
| Safety surface | read-only, capped, secret-scanned tool outputs | raw file paste, no compact guardrail |

## Evidence Checklist

| Fact | With cortex-partner | Without cortex-partner at the partner budget |
| --- | --- | --- |
${checklist
  .map((item, index) => {
    const partnerMatch = yesNo(partnerEvidence[index].matched);
    const baselineMatch = yesNo(baselineEvidence[index].matched);
    return `| ${item.label} | ${partnerMatch} | ${baselineMatch} |`;
  })
  .join("\n")}

## Interpretation

- The compact session keeps the full synthetic briefing evidence inside a smaller prompt budget by reading the generated report instead of shipping the raw JSON dataset.
- The raw baseline spends most of its budget on source and dataset bytes before it reaches the generated briefing, so it loses several benchmark answers when forced into the same budget envelope.
- The partner session stays inside the read-only tool boundary. That keeps the comparison aligned with cortex-partner's current safety model.

## Limits

- Session two is a deterministic raw-context baseline, not a second live model trace.
- Token values come from the repository's existing local character-count estimate path, not provider billing telemetry.
- Accuracy is measured as evidence coverage for benchmark questions, which is a bounded proxy for answer quality rather than a live model-graded score.

## Outputs

- Fixture workspace: benchmarks/thai-election-2026
- Dashboard entry: benchmarks/thai-election-2026/app/index.html
- Generated election report: benchmarks/thai-election-2026/${REPORT_OUTPUT_PATH}
- Generated paper: docs/thai-election-cortex-partner-paper.md
`;
}

const paper = `${buildPaper().trimEnd()}\n`;

if (args.has("--check")) {
  if (!paper.includes("With cortex-partner")) {
    throw new Error("expected the session comparison section");
  }
  if (!paper.includes(BENCHMARK_SCENARIO)) {
    throw new Error("expected the benchmark scenario identifier");
  }
}

if (args.has("--stdout") || args.has("--check")) {
  process.stdout.write(paper);
}

if (args.has("--write") || (!args.has("--stdout") && !args.has("--check"))) {
  fs.mkdirSync(path.dirname(docsOutputPath), { recursive: true });
  fs.writeFileSync(docsOutputPath, paper);
  process.stdout.write(`${docsOutputPath}\n`);
}