# Thai Election Live Assessment

## Scope

This report complements the deterministic benchmark paper in docs/thai-election-cortex-partner-paper.md with real local execution evidence from the current machine on 2026-05-26.

The workload is the same synthetic Thai election reporting task in benchmarks/thai-election-2026, but this report focuses on live behavior, operational readiness, and improvement targets.

## Environment Snapshot

- HEAD: 4d7b11e6454629b760140d6d8dee59ec21eeb39c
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
| Tool calls | 3 | 0 |
| Native loop turns | 4 | 1 provider completion |
| Tool result tokens | 1,452 | 0 |
| Provider prompt tokens | n/a | 308 |
| Provider completion tokens | n/a | 3,013 |
| Provider total tokens | n/a | 3,321 |
| In-loop duration | 28,549 ms | n/a |
| Wall clock | 29 s | 91 s |

Partner tool sequence:

- project.files.list
- project.files.read
- project.files.read

Partner final answer preview:

> The data in the Thai election benchmark is entirely synthetic, as explicitly stated in the README. The majority threshold is 251 seats out of 500 total. The leading party is the Renewal Movement with 219 seats. The cleanest majority coalition is the Renewal Movement + Thai Civic Alliance alliance to...

Baseline output preview:

> The data is confirmed to be synthetic, and the majority threshold is 251 out of 500 seats. The leading party is the Renewal Movement with 219 seats, while the cleanest majority coalition is the Renewa...

## What The Real Evidence Says

- cortex-partner is useful on a real local coding-style workload because it completed the fact-finding task safely through read-only tools and returned the right election facts from bounded project context.
- The local direct baseline also succeeded, but it depended on a manually packed prompt that already contained the answer-bearing report details. That does not scale as cleanly when the workspace or evidence surface grows.
- The partner path is now operational on this workload after raising the native loop turn budget and improving the prompt heuristics. Before that fix, the same live trace failed by exhausting the tool-loop turn cap.

## Current Weaknesses

- Native tool loops still do not expose provider-measured token usage, so the live comparison cannot yet produce a fair apples-to-apples token table against exec real.
- Live evaluation is effectively local-only on this machine right now because all cloud providers are missing API keys.
- Even after the prompt and error-path fixes, the native loop still spends multiple turns on path discovery before answering. That is acceptable for this benchmark, but it is not yet optimal.
- Tool-loop traces are log-shaped rather than returned as a structured JSON report, which makes benchmarking and regression tracking harder than it should be.

## Recommended Improvements

1. Add structured JSON output for partner run --native-tools with turns, tool calls, tool token estimates, final answer, and provider usage when available.
2. Seed benchmark-aware path hints or workflow-specific retrieval plans so the native loop reaches README, generated reports, and requirements files faster on bounded project tasks.
3. Persist native-loop usage and latency telemetry in the same way exec real --json exposes usage, so live partner and baseline runs can be compared directly.
4. Expand configured live providers beyond local Ollama. The parity matrix already shows multiple tool-capable cloud models, but this environment cannot validate them yet because the keys are absent.

## Artifacts

- Environment snapshot: proof-matrix-results/thai-election-live-assessment/env-status.json
- Provider parity log: proof-matrix-results/thai-election-live-assessment/provider-parity.log
- Native capability log: proof-matrix-results/thai-election-live-assessment/native-capabilities.log
- Live partner trace: proof-matrix-results/thai-election-live-assessment/live-partner.log
- Live baseline trace: proof-matrix-results/thai-election-live-assessment/live-baseline.log
