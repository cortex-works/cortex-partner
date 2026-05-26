# Thai Election Live Assessment

## Scope

This report complements the deterministic benchmark paper in docs/thai-election-cortex-partner-paper.md with real local execution evidence from the current machine on 2026-05-26.

The workload is the same synthetic Thai election reporting task in benchmarks/thai-election-2026, but this report focuses on live behavior, operational readiness, and improvement targets.

## Environment Snapshot

- HEAD: b6a9bb5d6c8b229b7e00a7c909fd3b609d64860c
- Real provider gate enabled by default: no
- Real execution gate enabled by default: no
- Live provider dogfood gate enabled by default: no
- Native loop live proof gate enabled by default: no
- Ollama binary present: yes
- Cloud provider keys present: no

## Provider Readiness

- Native-tool capable model rows discovered: 14
- Locally ready models for live tool use: 4
- Providers blocked by missing API keys in this environment: groq, cerebras, gemini, openrouter
- Live-tool unsupported models: gemini/gemini-2.0-flash-lite

Notable current caveats:
- cerebras/llama3.1-8b: deprecated (avoid deprecated model for tool workflows)
- gemini/gemini-2.0-flash-lite: unsupported_tools (Gemini 2.0 Flash Lite does not support function calling. Use 2.5 models.)
- openrouter/openrouter/free: empty_output (use a named model instead)

## Live Local Comparison

Both live runs used ollama/qwen3.5:4b because it is the only provider that is currently configured and ready on this machine.

| Metric | With cortex-partner native tools | Without partner tools |
| --- | --- | --- |
| Status | success | success |
| Provider / model | ollama / qwen3.5:4b | ollama_local / qwen3.5:4b |
| Tool calls | 2 | 0 |
| Native loop turns | 3 | 1 provider completion |
| Tool result tokens | 1,370 | 0 |
| Provider prompt tokens | 5,773 | 308 |
| Provider completion tokens | 501 | 954 |
| Provider total tokens | 6,274 | 1,262 |
| In-loop duration | 23,896 ms | n/a |
| Wall clock | 25 s | 31 s |

Partner tool sequence:

- project.files.read
- project.files.read

Partner final answer preview:

> The synthetic data confirms the benchmark is not a real election, with a majority threshold of 251 of 500 seats, leading party Renewal Movement holding 219 seats, the cleanest majority coalition being Renewal Movement plus Thai Civic Alliance at 307 combined seats, and Chiang Mai as the top-turnout ...

Baseline output preview:

> The data is synthetic, set against a majority threshold of 251 out of 500 seats. The Renewal Movement is the leading party with 219 seats, but the cleanest majority coalition comprises the Renewal Mov...

## What The Real Evidence Says

- cortex-partner is useful on a real local coding-style workload because it completed the fact-finding task safely through read-only tools and returned the right election facts from bounded project context.
- On this run, cortex-partner was faster in wall-clock time (25 s vs 31 s), but it used more provider tokens (6,274 vs 1,262) because the tool loop required multiple model turns to gather evidence.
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
