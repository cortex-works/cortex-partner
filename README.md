cortex-partner

cortex-partner is a Rust-first MCP sidecar for coding assistants. It sits between a frontier coding agent (e.g. Claude Code, Cline, Roo Code) and a pool of cheaper or local LLM workers. The system owns routing, quota policy, durable SQLite memory, compact result handling, and minimal MCP tools while keeping models replaceable behind adapters.

Status: Phase 1.33 Deep Prototype QC is complete. The project is a local prototype — dashboard execution is mock-only. No real provider calls occur from the UI. CLI prompt execution is not implemented. LanceDB semantic memory is optional future post-alpha work. Phase 1.33 hardened the safe demo failure states (step labels now show "failed" on error), localStorage safety (explicit field selection, details capped at 120 chars), alpha report markdown (adds real_provider_execution, cli_prompt_execution, prompt_execution, and Issue Checklist), copy feedback (shows "Clipboard not available" when clipboard absent), and Quick Actions scroll to alpha panel. All enabled smokes pass. See `docs/phase1.33-deep-prototype-qc.md` for the QC sprint summary. The project is browser-first, with a local Rust backend serving both the dashboard UI at `/` and API endpoints at `/api/*` over localhost by default.

Core ideas

1. Hybrid routing - Off-load routine or context-heavy tasks (log summarisation, file ranking, diff review) to free or local models, reserving frontier models for complex reasoning.
2. Provider-aware - Understand each provider's rate limits and quotas. Switch providers or delay jobs automatically when limits are reached.
3. Asynchronous jobs - Long-running tasks return a job ID and progress. Agents poll for results; no tokens are wasted waiting.
4. Token optimisation - Compress inputs and outputs, and return structured packets instead of verbose prose.
5. Local-model integration - Use local engines such as Ollama via a unified adapter interface first, with other local engines added later.
6. Safe boundaries - API keys stay in env vars, MCP tools stay minimal, and free/local worker models do not execute shell commands.
7. Single source of truth - Tool definitions live in one schema and are transpiled to MCP, OpenAI functions, and human docs via a SchemaForge module.

Near-term roadmap (active)

- Phase 1.8-QC - Matchmaker partner ranking + Council dry-run planning groundwork complete
- Phase 1.9-QC - Council Execution Correctness complete: idempotent collect, corrected lifecycle statuses, no-output synthesis persistence, run wait mode, canonical assignment tool id, full-path smoke coverage, command-path regression tests
- Phase 1.10-QC - Secure Local Tool Broker + Module Boundary Hardening complete
- Phase 1.11-QC - Controlled Tool Invocation Safety complete
- Phase 1.12A-QC - Safe CLI engine runtime complete
- Phase 1.14-QC - Live CLI engine validation QC complete
- Phase 1.15-QC - Setup wizard safety + build hardening complete
- Phase 1.16 - Desktop packaging + setup wizard QC complete
- Phase 1.17B-QC - Setup Wizard UI Robustness + Static Safety Tests complete
- Phase 1.19 - Web Dashboard Pivot
- Phase 1.20-QC - Dashboard API Cleanup + Performance Guardrails complete
- Phase 1.21 - Browser Dashboard MVP complete
- Phase 1.21-QC - Browser Dashboard Frontend Safety complete
- Phase 1.22 - Cache Layer MVP complete
- Phase 1.23 - Provider/CLI Setup Flow complete
- Phase 1.24 - Partner Benchmark UX complete
- Phase 1.25 - Mixed Mode / Matchmaker UX complete
- Phase 1.25-QC - Matchmaker Strategy + Privacy Guardrails complete
- Phase 1.26 - Mixed Mode Plan Persistence + Mock Execution MVP complete
- Phase 1.26-QC - Mixed Mode Execution Safety QC complete
- Phase 1.27 - Prototype UX Polish + Guided Demo Flow complete
- Phase 1.28 - Final Prototype QC / Alpha Prep complete

Deprecated or frozen direction (do not expand in prototype phase)

- Local Tool Broker
- HeatMap/MAB routing
- Tauri desktop packaging and installer workflows
- Desktop release matrix and heavy release automation
- GitHub Actions workflow for desktop release smoke
- Installer signing/notarization work
- Playwright / tauri-mcp tests
- Existing desktop code is retained as experimental/frozen reference only

Remaining planned stubs

- Local Tool Broker
- HeatMap/MAB routing
- Cortex Arena Council mode

Phase 1.6-QC is complete. Phase 1.7-QC now delivers deterministic, seeded Arena MVP execution with built-in suites, persisted run reports, and benchmark scorecards using `source=arena_deterministic`. Arena MVP executes partner calls through `AdapterRegistry` directly for deterministic benchmark control, while scheduler-backed Arena execution is future work. Phase 1.8 now includes deterministic Matchmaker ranking, deterministic task-role classification, and council dry-run planning with deterministic synthesis preview only; council dry-run executes no partner jobs and persists no council plans. Real Council execution is Phase 1.9+. LLM-as-judge is out of scope for this phase and Tauri UI remains optional future post-alpha work.
Partner profiles are now model-level: `partner_id = provider_id:model_id_sanitized`.
Scorecards now use standardized Arena dimensions: `task_success`, `tool_use`, `schema_compliance`, `compactness`, `safety`, `latency`, and `cost_efficiency`.
Arena cases store safer payload policy fields: `input_hash`, `input_preview`, `expected_output_hash`, `expected_output_preview`, and `redaction_status`.
Arena tool events store queryable metrics: `tool_name`, `args_hash`, `result_hash`, `allowed`, and `latency_ms`.
Synthetic_dev scorecards are explicitly development-only rather than benchmark evidence: `source=synthetic_dev`, `metadata.synthetic=true`, `metadata.not_real_benchmark=true`, and recommendation output warns that the scorecard is not a real benchmark.
Arena-deterministic scorecards are persisted benchmark evidence for this phase: `source=arena_deterministic`, deterministic suite metadata, deterministic judge output, compact persisted run reports, and no LLM judge.
`partner_scorecards` stores latest score rollups per partner/suite, while `arena_runs` keeps full historical execution records for report replay.
Arena MVP is deterministic and seeded. There is still no LLM judge, Council/Mixed mode, or Tauri UI in this phase.

Repository structure

├── Cargo.toml              - Rust workspace root
├── config/
│   └── default-providers.json - Provider config (OpenRouter, Groq, Cerebras, Ollama)
├── docs/
│   ├── phase1-roadmap.md   - Phase 1 scope and acceptance criteria
│   └── agent-kickoff.md    - Instructions for future agents
│   └── phase1.5-scheduler-plan.md - Design plan for the bounded scheduler
├── apps/desktop/           - Tauri setup wizard MVP (read-only status/config workflow)
├── cortex-core/            - Domain types, registry, limits, routing, contracts, valve
├── cortex-storage/         - SQLite persistence (WAL), job/results stores, durable mock WorkerRuntime
├── cortex-adapters/        - ModelAdapter trait + Mock, OpenAI-compatible, Ollama adapters
├── cortex-cli/             - Developer CLI (provider/job/worker/config commands)
├── cortex-mcp/             - MCP JSON-RPC stdio server (6 default tools)
└── README.md               - This file

Quickstart

**This is a local prototype. Dashboard execution is mock-only. No real provider calls occur from the UI.**

Prerequisites:
- Rust stable toolchain (edition 2024, see `rust-toolchain.toml`)
- Node.js ≥ 18 (for dashboard frontend build and tests)
- cargo

```bash
git clone <repo-url>
cd cortex-partner

# Build
cargo build --release

# Run tests
cargo test --all
cd apps/web && npm install && npm run check && cd ../..

# Start the dashboard (recommended entry point)
cargo run --bin cortex -- dashboard serve --host 127.0.0.1 --port 8787
# Open: http://127.0.0.1:8787

# Follow the Getting Started guide in the dashboard:
#   1. Check Setup   — review provider/CLI engine status
#   2. Benchmark     — view partner scoreboard
#   3. Preview Plan  — enter a task and click Preview Plan (dry-run, no execution)
#   4. Create Plan   — tick Confirm create, click Create Plan (saved to SQLite)
#   5. Execute Mock  — tick Confirm execute, click Execute Mock (mock only, no real calls)
#   6. Status        — read Prototype Status for what is and is not implemented

# CLI tools (optional)
cargo run --bin cortex -- config validate
cargo run --bin cortex -- provider list
cargo run --bin cortex -- dashboard routes
cargo run --bin cortex -- alpha guide
cargo run --bin cortex -- alpha report --markdown
```

# Optional dashboard API smoke (skip-by-default unless explicitly enabled):
export CORTEX_ENABLE_DASHBOARD_SMOKE=true
./scripts/dashboard-smoke.sh

# Optional browser dashboard smoke (skip-by-default unless explicitly enabled):
export CORTEX_ENABLE_WEB_DASHBOARD_SMOKE=true
./scripts/web-dashboard-smoke.sh

# Dashboard API QC behavior:
# - DB migration runs once at dashboard startup
# - GET /api/cli-engines is summary-only (no auto-probe subprocesses)
# - POST /api/cli-engines/probe is the manual probe path
# - warning/error text is redacted and capped

cargo run --bin cortex -- job submit --tool worker.answer_simple --text "What is Rust?"
# Returns job_id and status

cargo run --bin cortex -- worker drain
cargo run --bin cortex -- job status --job-id <job_id>
cargo run --bin cortex -- job result --job-id <job_id>

# Council Execution MVP (Phase 1.9)
cargo run --bin cortex -- council dry-run --task "review this PR diff for regressions" --max-partners 2
cargo run --bin cortex -- council list
cargo run --bin cortex -- council status <plan_id>
cargo run --bin cortex -- council assignments <plan_id>
cargo run --bin cortex -- council report <plan_id>
# Execute requires --execute flag:
cargo run --bin cortex -- council execute <plan_id> --execute
# Optional read-only local tool broker declarations in council packets (declaration-first):
cargo run --bin cortex -- council execute <plan_id> --execute --allow-read-tools --max-tool-calls 1 --allowed-tool project.read_file_excerpt
cargo run --bin cortex -- worker drain --provider-mode mock
cargo run --bin cortex -- council collect <plan_id>
cargo run --bin cortex -- council synthesize <plan_id>
# End-to-end shortcuts:
cargo run --bin cortex -- council run --task "summarize build logs" --max-partners 2
cargo run --bin cortex -- council run --task "summarize build logs" --max-partners 2 --execute
cargo run --bin cortex -- council run --task "summarize build logs" --max-partners 2 --execute --wait --provider-mode mock
cargo run --bin cortex -- council run --task "summarize build logs" --max-partners 2 --execute --allow-read-tools --max-tool-calls 1 --allowed-tool project.read_file_excerpt
cargo run --bin cortex -- council run --task "summarize build logs" --max-partners 2 --execute --wait --provider-mode mock --allow-read-tools --simulate-tools --project-root . --allowed-tool project.list_files --max-tool-calls 1

# Local tool broker inspection and execution (Phase 1.10-QC)
cargo run --bin cortex -- tools list
cargo run --bin cortex -- tools inspect project.read_file_excerpt
cargo run --bin cortex -- tools run project.read_file_excerpt --project-root . --args-json '{"path":"README.md"}'
cargo run --bin cortex -- tools audit --limit 20
cargo run --bin cortex -- tools audit --project-id cli-local --limit 20

# Arena tool-use suite with controlled simulation
cargo run --bin cortex -- arena run --suite tool_use_readonly_v1 --partner <partner_id> --seed 42 --provider-mode mock --allow-read-tools --simulate-tools --project-root . --allowed-tool project.list_files --allowed-tool project.read_file_excerpt --allowed-tool project.search_text --allowed-tool log.extract_errors --max-tool-calls 1
# Safety convention: max_tool_calls=0 means no active simulated calls

# CLI engine groundwork (Phase 1.12A)
# Defaults are disabled/safe; real CLI adapters require explicit opt-in.
# Optional adapter registration gate:
export CORTEX_ENABLE_CLI_ENGINES=true
# Optional unsafe-args override (not recommended; warning-only path):
export CORTEX_ALLOW_UNSAFE_CLI_ENGINE_ARGS=false
# Optional smoke gate:
export CORTEX_ENABLE_CLI_ENGINE_SMOKE=true
./scripts/cli-engine-smoke.sh

# Optional selected real-engine prompt smoke (explicitly one engine only):
export CORTEX_RUN_CLI_ENGINE_PROMPT=true
export CORTEX_CLI_ENGINE_ID=gemini_cli
export CORTEX_CLI_ENGINE_PROJECT_ROOT=/tmp/cortex-cli-smoke
./scripts/cli-engine-smoke.sh

# Optional desktop smoke (env-gated, skip-by-default)
export CORTEX_ENABLE_DESKTOP_SMOKE=true
# Optional dependency install during smoke when node_modules is missing:
export CORTEX_DESKTOP_SMOKE_INSTALL=true
./scripts/desktop-smoke.sh

# Optional desktop package smoke (env-gated, skip-by-default)
export CORTEX_ENABLE_DESKTOP_PACKAGE_SMOKE=true
# Optional dependency install when node_modules is missing:
export CORTEX_DESKTOP_SMOKE_INSTALL=true
# Optional package build execution (disabled by default):
export CORTEX_DESKTOP_PACKAGE_BUILD=true
./scripts/desktop-package-smoke.sh
```

MCP Server:
```bash
echo '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}' | cargo run --bin cortex-mcp 2>/dev/null
echo '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}' | cargo run --bin cortex-mcp 2>/dev/null
echo '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"cortex.submit","arguments":{"tool":"worker.answer_simple","text":"Hi"}}}' | cargo run --bin cortex-mcp 2>/dev/null
```

Additional MCP resources (read-only):
- `cortex://capabilities/local-readonly-tools`
- `cortex://tools/capabilities`
- `cortex://tools/audit/recent`
- `cortex://tools/audit/<project_id>`
- `cortex://arena/<run_id>/tool-events`
- `cortex://council/<plan_id>/summary`
- `cortex://council/<plan_id>/tool-audit`
- `cortex://cli-engines/configured`
- `cortex://cli-engines/audit/recent`
- `cortex://cli-engines/audit/<engine_id>`
- `cortex://cli-engines/validation/recent`
- `cortex://cli-engines/validation/<engine_id>`

Desktop setup wizard guarantees (Phase 1.15):
- Read-only setup flow only
- No API key values displayed (present/missing status only)
- No real provider completion execution by default
- No CLI engine prompt execution by default
- MCP config snippet generation for Claude Desktop style JSON and generic stdio JSON
- CLI probe warning/reason fields are capped and redacted
- Secret-safe setup diagnostics export command is available
- Pattern-based secret redaction includes common token/key formats
- Frontend test harness covers progress model, redaction/escaping helpers, and snippet/copy command helpers
- Desktop static safety check scans source/dist for forbidden sample tokens and unsafe patterns
- Release packaging matrix config is available at `apps/desktop/release-matrix.json`
- Optional release manifest helper: `./scripts/desktop-release-manifest.sh`
- Optional checksum helper: `./scripts/checksum-artifacts.sh`
- Manual-only CI skeleton exists but is frozen/deprecated for now: `.github/workflows/desktop-release-smoke.yml`
- No CI/CD automation is in active prototype scope
- No desktop packaging/signing/notarization is in active prototype scope

Prototype guardrails (browser-first)
- No real provider completion execution by default
- No real CLI prompt execution by default
- No secrets in UI
- No GitHub Actions in active prototype scope
- No paid CI/CD in active prototype scope
- Local verification only during prototype phases
- Minimal QA during prototype phases
- Final QC is deferred to Phase 1.27 before production

Real-provider smoke:
- Optional and env-gated; it skips by default.
- Cloud smoke: set `CORTEX_ENABLE_REAL_PROVIDERS=true` and export one or more of `OPENROUTER_API_KEY`, `GROQ_API_KEY`, or `CEREBRAS_API_KEY`.
- Local smoke: set `CORTEX_ENABLE_OLLAMA=true` with a reachable Ollama endpoint.
- The smoke run uses `--provider-mode real`, forces `CORTEX_ALLOW_MOCK_FALLBACK=false`, fails if the selected provider is `mock`, and prints only `provider`, `model`, `latency_ms`, and `output_len`.
- OpenRouter free smoke can legitimately hit low daily caps. Current defaults assume the unfunded free tier note in `config/default-providers.json`: 50 requests/day and 20 requests/minute.
- Run `./scripts/real-provider-smoke.sh` only when the matching env vars and provider credentials/endpoints are configured.

Key dependencies (actual resolved versions):
- Rust stable (edition 2024)
- tokio 1.52.1
- reqwest 0.12.28
- rusqlite 0.32.1 (bundled)
- schemars 0.8.22
- serde 1.0.228, serde_json 1.0.149
- thiserror 2.0.18, anyhow 1.0
- clap 4.6.1, chrono 0.4.44, uuid 1.23.1
- sha2 0.10.9
- tracing 0.1.44, tracing-subscriber 0.3.23

API keys (env vars):
- OPENROUTER_API_KEY
- GROQ_API_KEY
- CEREBRAS_API_KEY

API keys are NOT stored in SQLite. The mock adapter works without any keys.

No-bloat rules (enforced)
- No full workflow/autonomous Tauri UI yet (optional future post-alpha work)
- No visual workflow builder
- No full autonomous editing
- No API keys in SQLite
- No shell commands from free/local models
- No write-capable dynamic tools in Phase 1
- Minimal MCP tools (6 tools)
- Free/local provider priority

License

cortex-partner is expected to be released under an open-source license once it reaches maturity. For now the repository serves as a research artefact. See LICENSE (to be added).
