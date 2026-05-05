# Phase 1.23: Provider/CLI Setup Flow

## Summary

Phase 1.23 adds setup guidance endpoints to the dashboard API and a corresponding setup section in the browser dashboard. Users can see at a glance which providers are ready, which are missing API keys, and which CLI engines need to be probed — without any secrets being stored, displayed, or leaked.

## Security Constraints

- API keys are **never stored in SQLite**.
- API key **values are never returned** from any endpoint.
- Setup endpoints only report: env var name, boolean present/absent.
- CLI engines: `prompt_execution` is always `false` for setup endpoints. Prompt validation is strictly opt-in and must be triggered manually.

## New Endpoints

| Method | Path | Description |
|--------|------|-------------|
| GET | `/api/setup/providers` | Provider setup status, hints, env var names (no values) |
| GET | `/api/setup/cli-engines` | CLI engine setup status, probe/validation command templates |
| POST | `/api/setup/config/validate` | Re-validate config, clear setup cache |
| POST | `/api/setup/cli-engines/probe` | Probe one engine executable (no prompt execution) |
| POST | `/api/setup/cache/refresh` | Clear both `dashboard` and `setup` cache namespaces |

Total registered routes: 18 (up from 13 in Phase 1.22).

## Provider Status Values

| Status | Meaning |
|--------|---------|
| `ready` | Enabled and API key present (or no key required) |
| `missing_api_key` | Enabled but env var not set |
| `local_only` | Local provider (Ollama, LM Studio, etc.) — no key needed, must be running |
| `disabled` | Not enabled in config |
| `unknown` | No api_key_env defined |

## CLI Engine Status Values

| Status | Meaning |
|--------|---------|
| `ready` | Executable found, validation_level = mutation_guard |
| `probe_required` | No validation row — needs a probe first |
| `missing_executable` | Probe ran but executable not found |
| `prompt_validation_optional` | Probe passed, prompt validation is optional |
| `disabled` | Not enabled in config |

## Cache Namespaces

- `dashboard` namespace: existing read endpoints (TTL 1–60s)
- `setup` namespace: setup endpoints (providers 10s, cli-engines 15s)
- `POST /api/setup/cache/refresh` clears both namespaces

## Browser Dashboard

- Subtitle updated to "Phase 1.23 Provider/CLI Setup Flow"
- New `#setup` section with:
  - Setup: Providers — status badge, env var name, present/absent, hint, export template
  - Setup: CLI Engines — status badge, executable available, probe/validation command templates, prompt validation marked as opt-in
- "Refresh Setup Cache" button clears both namespaces
- 28 frontend tests (up from 22)

## Test Coverage

- 111 Rust tests in cortex-cli (up from 101)
- 28 frontend tests (up from 22)
- Smoke: `CORTEX_ENABLE_DASHBOARD_SMOKE=true ./scripts/dashboard-smoke.sh`

## Next Phase

Phase 1.24: Partner Benchmark UX (completed)

- Added benchmark summary/compare/recommend endpoints under `/api/benchmarks/*`.
- Added browser Benchmark / Partners UI section.
- Benchmark UX remains read-only summary/recommendation: no benchmark runner execution by default.
