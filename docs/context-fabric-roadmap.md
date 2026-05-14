# Cortex Context Fabric Roadmap

This roadmap turns cortex-partner from a routing sidecar into a context-expansion coworker for frontier coding agents. The goal is not to send larger raw prompts. The goal is to let cortex-partner hold, rank, page, and prove large project context while the frontier agent receives only the clean working set it needs.

## Current Foundation

cortex-partner already has the right base layers:

- Compact dynamic tool envelopes with summaries, capped previews, token estimates, resource refs, and safety flags.
- Partner planner, budget, route, and workflow surfaces for deterministic read-only task planning.
- MCP compact result and bounded resource readback, so agents can hold handles instead of raw file/log/search bodies.
- Local SQLite persistence for jobs, snapshots, cache, scorecards, audit-style rows, and dashboard settings.
- Dashboard token-reduction and Partner Planner Readiness panels with browser-local budget guardrails plus local memory-context store/query controls.
- Safe defaults: no write-capable dynamic tools, no raw secrets, no raw full outputs by default, and no live provider calls from dashboard planner inspection.

## Target Architecture

The proposed layer is `Cortex Context Fabric`:

```text
frontier agent
  -> tiny request: goal, constraints, max tokens
  -> cortex context planner
  -> hybrid retriever: relational + FTS/BM25 + graph + optional vector
  -> noise filter and evidence ranker
  -> context budgeter and pager
  -> evidence ledger and trace
  -> compact context pack with expandable handles
```

The frontier agent should carry context handles, not full context. A context pack should include a short brief, selected capsules, omitted references, confidence/noise metadata, and expand handles for deeper evidence.

## Must-Have Modules

1. Context Capsule Protocol

   A shared contract for every context unit sent to an agent: id, kind, level, summary, preview, source URI, content hash, freshness, confidence, token estimate, safety flags, and expandability. Existing compact envelopes should map into this protocol instead of remaining tool-specific shapes.

2. SQLite Context Store and FTS MVP

   Store context items, edges, packs, pins, and usage events in SQLite first. Use FTS5/BM25 and content-hash invalidation before adding a vector dependency. This keeps the local-first path useful without LanceDB.

3. Hybrid Context Indexer

   Use relational filters for project/path/kind/freshness, FTS/BM25 for exact code/docs terms, graph edges for authority and impact, and optional vector retrieval for semantic recall. Vector hits must pass provenance, safety, and rerank gates.

4. Context Paging Protocol

   Provide L0/L1/L2/L3 tiers: tiny brief, working summary, evidence excerpt, and raw artifact handle. The agent starts with L0/L1 and expands only selected capsules on demand.

5. Evidence Ledger and Trace

   Every context pack should explain why each item was selected or omitted, what lane found it, which budget rule applied, source hashes, freshness, confidence, and raw tokens avoided.

6. Noise Filter and Ranker

   Deduplicate, drop stale or low-authority context, detect source conflicts, suppress generic semantic hits, cap log spam, and block secret-like content before packing.

7. Routine Worker Packs

   Turn existing workflows into read-only coworker jobs that produce compact reports: diff triage, failing-test triage, docs drift, release readiness, MCP audit, dependency surface review, and provider health.

8. Token Telemetry Ledger

   Track estimated versus provider-reported tokens when available, compact tokens sent, raw tokens avoided, cache read/write tokens, model/provider, workflow, and quality outcome.

9. Context Quality Evaluator

   Add deterministic regression suites for relevant-capsule precision, omitted-critical-context rate, duplicate/noise rate, evidence coverage, token avoided, and safety leaks.

## Proposed Interfaces

CLI surfaces:

```bash
cortex context ingest --project-root . --json
cortex context query --text "why is dashboard real execution disabled?" --json
cortex context pack --workflow diff_triage --max-tokens 2500 --json
cortex context expand <pack-id> --capsule <capsule-id> --level L2 --json
cortex context pin <capsule-id> --reason "release invariant" --json
cortex context prune --policy stale_tool_results --json
cortex context trace <pack-id> --json
```

Implemented foundation:

```bash
cortex context pack --workflow diff_triage --max-tokens 2500 --project-id default --json
cortex context ingest --workflow diff_triage --max-tokens 2500 --project-id default --json
cortex context query --text "context capsule" --project-id default --limit 5 --json
CORTEX_BIN=target/debug/cortex ./scripts/dashboard-context-api-proof.sh
./scripts/dashboard-planner-browser-proof.sh
./scripts/context-capsule-proof.sh
./scripts/context-store-proof.sh
```

The first implementation maps the existing compact workflow `ContextPack` into a Context Fabric pack with selected capsules, omitted capsule refs, budget decision, trace, source URIs, hashes, token estimates, and safety flags.

MCP surfaces should stay minimal and handle-based:

- `cortex.context.query`
- `cortex.context.pack`
- `cortex.context.expand`
- `cortex.context.trace`
- `cortex://context/pack/<pack_id>`
- `cortex://context/capsule/<capsule_id>`
- `cortex://context/trace/<trace_id>`

Avoid exposing every internal routine as a separate MCP tool. Use tool search or compact discovery if the surface grows.

## Roadmap

### Batch V: Capsule Contract

Deliver `cortex-core/src/context_capsule.rs` with `ContextCapsule`, `ContextPack`, `ContextTrace`, and conversion helpers from compact dynamic tool envelopes.

Status: initial implementation landed with `ContextCapsule`, `ContextFabricPack`, `ContextTrace`, conversion from compact workflow packs, `cortex context pack`, and `context-capsule-proof.sh`.

Acceptance:

- Every capsule has source URI, hash, token estimate, safety state, and level.
- Every pack has selected and omitted capsules with reasons.
- No raw secret or raw full output enters a pack.

### Batch W: SQLite Context Store and FTS

Add `context_items`, `context_edges`, `context_packs`, `context_pins`, and `context_usage_events`, plus `cortex context ingest/query`.

Status: base SQLite tables and migration coverage landed first; initial `cortex context ingest/query` now persists selected capsules into the local context store and returns bounded query hits. The dashboard now exercises the same local store through `/api/context/ingest` and `/api/context/query`, with browser-proof coverage for a real local store/query flow. FTS ranking and more explicit per-hit lane/score trace remain the next slice.

Acceptance:

- Re-ingest updates only changed hashes.
- Query returns bounded capsules with lane/score trace.
- Local-first works without LanceDB or live providers.

### Batch X: Graph and Impact Layer

Build edges for file imports, test-to-source relationships, docs-to-command mentions, proof-to-module validation, workflow-to-tool usage, and superseded decisions.

Acceptance:

- Diff triage can list likely affected tests/docs.
- Docs consistency checks can trace from docs to code/proofs.
- Retrieval ranking is not vector-only.

### Batch Y: Pack/Expand MCP Paging

Expose pack, expand, trace, and bounded context resources. Keep initial packs small and expand excerpts only when requested.

Acceptance:

- Initial context pack stays under the requested budget.
- L2 expansion is bounded and source-backed.
- `.env`, traversal, outside-project, and raw-secret reads stay denied.

### Batch Z: Routine Worker Packs v1

Ship read-only worker packs for `diff_triage`, `failing_test_triage`, `docs_consistency_check`, `release_readiness_check`, and `mcp_tool_audit`.

Acceptance:

- A frontier agent can delegate a short task and receive a compact report.
- Each routine reports raw tokens avoided and evidence handles.
- No raw logs/files are pushed into model context.

### Batch AA: Token Telemetry Truth

Persist estimate-versus-reported usage where providers expose it, and keep estimates honest where they do not.

Acceptance:

- Reports separate estimated and provider-reported token fields.
- Routing can use historical cost/reliability without claiming fake measured usage.
- Dashboard token panels show telemetry freshness and source.

### Batch AB: Optional Semantic Memory

Add LanceDB or another vector backend only after capsule/provenance contracts are stable. Embed summaries/capsules, not raw secret-bearing artifacts.

Acceptance:

- Vector retrieval is optional and feature-gated.
- Vector hits are reranked with graph/FTS/provenance signals.
- SQLite FTS/graph remains the default authority path.

### Batch AC: Context Quality Evaluator

Create deterministic context retrieval and packing benchmarks before optional LLM-as-judge scoring.

Acceptance:

- Regression fails on critical omitted context.
- Regression fails on duplicate/noise growth.
- Regression fails on budget overflow or safety leaks.

## UI Direction

The dashboard should keep two tiers of controls:

- Common presets for routine users: workflow defaults, token saver, balanced, and deep context.
- Advanced tuning for operators: max input tokens, reserved output tokens, tool context budget, context item cap, and preview line cap.

Future Context Fabric UI panels should follow the same split: simple workflow packs first, advanced trace/ranker/budget controls behind explicit operator mode.

The current dashboard already uses that first layer through the `Partner Planner Readiness` panel: operators can store the compact workflow pack into the local memory layer, query bounded hits by project/query text, and review the resulting stored pack plus retrieval hits without enabling live providers or raw-output replay.

## Priority

Do not start with vector memory. Start with capsule contracts, SQLite storage, FTS, provenance, and pack/expand paging. Semantic memory is valuable only after context identity, freshness, safety, and traceability are reliable.