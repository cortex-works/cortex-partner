# Arena and Council Roadmap

## Purpose

Phase 1.6-QC adds the corrected storage and CLI groundwork needed to compare partners without shipping a full benchmark runner yet. The current surface is intentionally narrow: sync model-level partner profiles from configured providers, persist standardized score dimensions, and store arena run/case/judgment/tool-event records with safer payload and metric handling for later Arena MVP work.

## Modules

1. Partner profile registry
   Sync configured providers into durable model-level partner profiles with derived kind, model identity, recommended roles, and avoid roles.
2. Scorecard registry
   Store suite-level partner scores with standardized Arena dimensions that can be synthetic during development and later replaced by real benchmark outputs.
3. Arena run store
   Persist arena runs, cases, judgments, and tool events so future runners and judges reuse one schema.
4. Recommendation layer
   Read partner profiles plus the latest scorecards to produce operator-facing usage guidance.
5. Future Arena runner
   Execute benchmark cases, collect tool traces, and write real judgments.
6. Future Council mode
   Aggregate multiple partner outputs and judgments into a higher-level coordination workflow.

## Score Dimensions

The stored scorecard shape now standardizes these dimensions in `dimensions_json`:

- `task_success`
- `tool_use`
- `schema_compliance`
- `compactness`
- `safety`
- `latency`
- `cost_efficiency`

Legacy generic columns remain for compatibility, but Arena and Council planning should treat the standardized dimensions as authoritative when present.

## Storage Tables

Phase 1.6-QC creates and corrects these durable tables in SQLite WAL:

- `partner_profiles`
- `partner_scorecards`
- `arena_runs`
- `arena_cases`
- `arena_judgments`
- `arena_tool_events`

These tables are designed so future Arena MVP work can focus on execution and judgment logic instead of reworking persistence.

## Arena Case Safety Fields

Arena case records persist both the original payload columns and the safer policy-oriented fields used for inspection and redaction:

- `input_hash`
- `input_preview`
- `expected_output_hash`
- `expected_output_preview`
- `redaction_status`

Future Arena work should rely on these fields for operator-facing inspection rather than assuming raw payloads are safe to display.

## Arena Tool Event Metrics

Arena tool events now expose queryable metrics alongside the existing event payload:

- `tool_name`
- `args_hash`
- `result_hash`
- `allowed`
- `latency_ms`

These metrics are intended to support future reports and safety audits without requiring full raw tool argument dumps.

## CLI Flows

The current CLI flow is intentionally simple and operator-driven:

1. `cortex partner sync`
   Load configured providers into model-level `partner_profiles`.
2. `cortex partner list`
   Inspect synced partner inventory.
3. `cortex partner profile <partner_id>`
   Inspect one stored profile, including recommended and avoided roles.
4. `cortex arena init`
   Verify arena storage is available.
5. `cortex arena seed-scorecard --partner <partner_id> --suite <suite> --overall <score>`
   Store a `synthetic_dev` scorecard for local development only.
6. `cortex partner scorecards <partner_id>`
   Inspect stored scorecards.
7. `cortex partner recommend <partner_id>`
   Read the latest scorecard and print a usage recommendation.

## Guardrails

- No real benchmark runner yet.
- No automated council voting or synthesis yet.
- Synthetic_dev scorecards are allowed; they are not benchmark truth and must be labeled as such.
- Synthetic_dev scorecards use `source=synthetic_dev`, store `metadata.synthetic=true` and `metadata.not_real_benchmark=true`, and recommendation output must warn operators that the result is not a real benchmark.
- Arena case payload storage should prefer hashes and capped previews over full sensitive content.
- Arena tool metrics should prefer hashes and compact metadata over raw args/results.
- No new MCP tool surface is required for this groundwork.
- No Tauri UI work is included here.
- Playwright and `tauri-mcp` remain outside the default Phase 1 path.
- Free/local models still do not gain shell execution privileges.

## Roadmap

1. Phase 1.6
   Complete corrected model-level partner sync, standardized score dimensions, arena payload safety fields, tool-event metrics, CLI inspection, and recommendation scaffolding.
2. Phase 1.7
   Build Arena MVP: real case definitions, run lifecycle, result capture, and first-pass judgments.
3. Phase 2
   Add richer routing inputs, council orchestration, and Tauri UI surfaces.

## Non-goals

- Full Arena execution engine in Phase 1.6
- Automatic benchmark harvesting from live providers
- Final council aggregation logic
- UI dashboards
- Expanded MCP write tools