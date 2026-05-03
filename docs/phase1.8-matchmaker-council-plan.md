# Phase 1.8-QC Plan: Matchmaker + Council Groundwork

## Goal
Implement deterministic partner selection and council planning groundwork on top of Phase 1.7 deterministic Arena evidence without enabling real multi-partner council execution.

## Implemented Scope

1. Deterministic task-role classification
- Keyword-based role detection
- Hint override support
- High-risk signal handling
- Safe fallback to `answer_simple`

2. Deterministic matchmaker scoring
- Role-aware weighted scoring
- Budget/privacy filtering
- Scorecard confidence and warning policy
- Stable ranking output

3. CLI command surface
- `cortex matchmaker rank --role <role>`
- `cortex matchmaker suggest --task|--task-file`
- `cortex matchmaker explain <partner_id> --role <role>`
- `cortex council dry-run --task|--task-file`
- `cortex council plan --task|--task-file` (non-executing alias)

4. Council dry-run planner
- Builds deterministic assignment plans from matchmaker rankings
- Produces `CouncilPlan` with assignment rationale and score basis
- Selects synthesis strategy by complexity/risk
- Executes no partner jobs in this phase
- Emits explicit guardrail fields in output (`dry_run: true`, `partner_jobs_executed: 0`, `no_partner_jobs_executed: true`)

5. Deterministic synthesis MVP
- Deterministic merge for aligned outputs
- Conflict handling for verifier and frontier-escalation strategies
- Dry-run synthesis preview in CLI

## Guardrails (Still Enforced)
- No real multi-partner execution yet
- No LLM-as-judge yet
- No Tauri UI
- No Playwright requirement
- No new write-capable MCP tool expansion

## Storage Decision
Phase 1.8 uses existing partner profile/scorecard storage only.
No `matchmaker_runs` or `council_runs` table was added in this groundwork phase.
Council plans are computed in-memory for dry-run UX and are not persisted in Phase 1.8.

## Validation
- Focused module tests for classifier, council planner, and synthesis
- Full workspace gates:
  - `cargo fmt --all -- --check`
  - `cargo clippy --all-targets --all-features -- -D warnings`
  - `cargo test --all`
- CLI smoke includes matchmaker and council dry-run commands

## Next Boundary
Future phases may add real council execution and persisted council run records only after scope approval.
Recommended next phase: Phase 1.9 — Council Execution MVP.
