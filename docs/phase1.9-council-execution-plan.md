# Phase 1.9 Council Execution Plan

Status: IN PROGRESS

## Why Phase 1.8 Does Not Persist Council Plans

Phase 1.8 intentionally shipped council planning as a dry-run-only UX surface.
The goal was to validate deterministic role detection, partner ranking, assignment shaping, and synthesis preview without introducing execution-side risk.
To keep the blast radius small, council plans are computed in-memory and discarded after CLI output.

## Proposed Phase 1.9 Storage Tables

1. `council_plans`
- `plan_id` (text/uuid, primary key)
- `task_id` (text)
- `project_id` (text)
- `mode` (text)
- `execution_mode` (text, dry_run or execute)
- `status` (text)
- `budget_json` (text)
- `warnings_json` (text)
- `created_at`, `updated_at`

2. `council_assignments`
- `assignment_id` (text/uuid, primary key)
- `plan_id` (foreign key -> council_plans.plan_id)
- `partner_id` (text)
- `role` (text)
- `prompt_packet_json` (text)
- `expected_output_schema_json` (nullable text)
- `max_output_chars` (integer)
- `reason` (text)
- `score_basis` (text)
- `child_job_id` (nullable text)
- `created_at`, `updated_at`

3. `council_outputs`
- `output_id` (text/uuid, primary key)
- `plan_id` (foreign key)
- `assignment_id` (foreign key)
- `partner_id` (text)
- `result_job_id` (nullable text)
- `output_mode` (text)
- `compact_output` (text)
- `full_output` (nullable text)
- `token_estimate` (nullable integer)
- `created_at`

4. `council_syntheses`
- `synthesis_id` (text/uuid, primary key)
- `plan_id` (foreign key)
- `strategy` (text)
- `merged_text` (text)
- `confidence` (real)
- `conflicts_json` (text)
- `needs_frontier_judge` (integer/boolean)
- `metadata_json` (text)
- `created_at`, `updated_at`

## Execution Lifecycle

1. `plan`
- Build deterministic plan from classification + matchmaker scores.
- Persist plan and assignments with `status=planned`.

2. `review`
- User/agent reviews plan output and budget guardrails.
- Execution is blocked unless explicit execute flag is provided.

3. `execute`
- Transition plan to `running` and create child jobs from assignments.

4. `collect outputs`
- Persist each assignment result in `council_outputs`.

5. `synthesize`
- Produce synthesis result and persist in `council_syntheses`.

6. `report`
- Mark plan terminal status (`done`, `failed`, or `needs_frontier`).

## Safety Gates

- Dry-run is default.
- No write-capable worker tools.
- No shell execution from free/local worker models.
- Enforced budget caps (tokens, output chars, max partners).
- Enforced `max_partners` and bounded parallelism.
- Explicit user/agent execution flag required to run child jobs.

## Scheduler Integration

- Canonical council assignment tool id: `worker.council_assignment`.
- Each council assignment maps to one scheduler child job.
- Parent plan ID is propagated for traceability.
- Existing fairness controls remain in effect:
  - project fairness
  - provider reservations
  - rate-limit deferral

## Synthesis Strategy

- Deterministic synthesis remains first-line default.
- Frontier escalation remains explicit when conflicts/no-output conditions occur.
- LLM synthesizer/judge remains future scope and should not block deterministic path.

## Phase 1.9 Acceptance Criteria

- Council plans and assignments persist durably.
- Execution mode remains explicit (`dry_run` vs `execute`).
- Child jobs are scheduler-backed and recoverable after restart.
- Output collection and synthesis persistence are queryable by `plan_id`.
- Guardrails remain enforced (no write tools, no free/local shell execution, budget caps).
- CLI exposes plan/create/review/execute/report flows without requiring real API keys by default.
- Existing Phase 1.8 dry-run path remains backwards compatible.
