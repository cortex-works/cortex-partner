# Phase 1.13 - Real CLI Engine Validation Plan

## Goals

- Keep real CLI engine execution opt-in and environment gated.
- Preserve default local/CI behavior with no real engines required.
- Add safer per-engine command profiles and richer probe diagnostics.
- Prevent accidental repository mutation during CLI validation runs.
- Preserve strict privacy guarantees (hashes/previews only, no raw prompt persistence).

## Scope

### Module 1: Command Profiles

- Introduce structured command profiles per engine mode (`version`, `probe`, `complete`, `doctor`).
- Require safe-mode compatible `complete` profile for enabled execution paths.
- Validate profile shape, executable, timeout bounds, and denied write flags.

### Module 2: Probes

- Resolve executable path and run a bounded `version` profile command.
- Emit structured probe output with:
	- `available`
	- `version`
	- `path`
	- `safety_status`
	- `warnings`
	- `latency_ms`

### Module 3: Prompt Packets

- Build engine-specific prompt packets with consistent no-write/no-shell constraints.
- Force compact structured response shape (`root`, `evidence`, `next`, `confidence`).
- Apply strict input packet size caps before subprocess invocation.

### Module 4: Smoke Matrix

- Harden `scripts/cli-engine-smoke.sh` with a probe matrix (`CORTEX_CLI_ENGINE_MATRIX`).
- Assert probe output shape fields for every matrix entry.
- Add pre/post repository status checks when prompt run root is a git working tree.

### Module 5: Mutation Guard

- Enable mutation guard by default for CLI engine runs.
- Add opt-in override: `CORTEX_ALLOW_CLI_ENGINE_MUTATION=true`.
- Record mutation verdicts in audit metadata.

### Module 6: Scheduler Audit Coverage

- Insert CLI audit rows for scheduler/worker path CLI providers.
- Record statuses for unavailable, timeout, error, and success outcomes.
- Store hashes/previews only (never raw prompt text).

### Module 7: Arena Validation

- Add optional built-in suite `cli_engine_basic_v1` for deterministic CLI safety checks.
- Keep suite lightweight and fake-engine friendly for default test runs.

### Module 8: MCP Validation Resources

- Expose:
	- `cortex://cli-engines/validation/recent`
	- `cortex://arena/cli-engine/<run_id>`
- Keep existing `cortex://cli-engines/audit/<engine_id>` safe and capped.

## Guardrails

- Default path remains safe in CI/dev when real engines are absent.
- Real provider and CLI-engine smoke suites remain env-gated and skip by default.
- No write-capable MCP tool surface is introduced in this phase.
- No secrets or full prompts are persisted to storage.

## Verification Checklist

Run before each phase commit:

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all
./scripts/cli-smoke.sh
./scripts/mcp-smoke.sh
./scripts/real-provider-smoke.sh
./scripts/cli-engine-smoke.sh
```

Expected default smoke behavior:

- `real-provider-smoke.sh` prints skip unless explicitly enabled.
- `cli-engine-smoke.sh` prints skip unless explicitly enabled.

## Environment Flags

- `CORTEX_ENABLE_CLI_ENGINES=true` enables CLI engine partner registration.
- `CORTEX_CLI_ENGINE_CONFIG_PATH=<path>` selects engine config JSON.
- `CORTEX_ENABLE_CLI_ENGINE_SMOKE=true` enables CLI engine smoke script.
- `CORTEX_RUN_CLI_ENGINE_PROMPT=true` enables prompt execution in smoke script.
- `CORTEX_ALLOW_CLI_ENGINE_MUTATION=true` allows mutation when guard detects changes.

## Phase 1.14 QC Addendum

- Live validation claims must be evidence-backed.
- Do not claim Gemini CLI or Aider CLI prompt validation unless:
	- the executable is present on that machine, and
	- prompt smoke was actually executed for that exact engine.
- Keep default local/CI behavior skip-by-default and opt-in for prompt/live validation.
