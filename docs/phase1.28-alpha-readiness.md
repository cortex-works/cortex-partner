# Phase 1.28 — Alpha Readiness Notes

> Superseded by Phase 1.31 dogfood bugfix updates in `docs/phase1.31-alpha-dogfood-bugfix-batch.md`.

## Status: Alpha Prototype Ready (mock-only)

This document summarises what works in the current prototype, what is intentionally
absent, how to run it locally, and what the safe demo flow looks like.

---

## 1. What works today

| Feature | Status |
|---------|--------|
| `cortex dashboard serve` | ready |
| Provider/CLI setup guidance | ready |
| Cache metrics (memory + SQLite KV) | ready |
| Partner benchmark UX (scoreboard, compare, recommend) | ready |
| Matchmaker preview (dry-run plan, no execution) | ready |
| Create execution plan (persisted to SQLite) | ready |
| Cancel execution plan | ready |
| Mock execution (plan → running → done, no real calls) | ready |
| Guided Getting Started flow (6-step cards) | ready |
| Prototype Status summary (10-item feature list) | ready |
| Sample task templates in matchmaker | ready |
| Flow completion indicators (in-memory FlowState) | ready |
| MCP tools (6 tools) | ready |
| CLI commands (config, provider, job, council, benchmark) | ready |

---

## 2. What is intentionally not implemented

| Feature | Status |
|---------|--------|
| Real provider execution | not implemented — `execution_mode="configured"` always returns `not_enabled` |
| CLI prompt execution from UI | not implemented — no shell execution from any dashboard surface |
| LLM-as-judge scorecards | not implemented — benchmark uses synthetic/dev data |
| LanceDB semantic memory | not implemented — deferred to optional future post-alpha work |
| Desktop/Tauri packaging | frozen — experimental branch only |
| CI/CD / GitHub Actions | not added — local verification only during prototype phases |
| Persistent FlowState | not implemented — Getting Started steps reset on page reload |
| User authentication | not implemented — localhost-only, no auth layer |

---

## 3. How to run locally

### Prerequisites

- Rust stable (see `rust-toolchain.toml`)
- Node.js ≥ 18 (for dashboard build/tests)

### Build and serve

```bash
# Build the CLI binary
cargo build --release --bin cortex

# Start the dashboard server (localhost only by default)
cargo run --bin cortex -- dashboard serve --host 127.0.0.1 --port 8787
```

Then open: **http://127.0.0.1:8787**

### Frontend development (optional)

```bash
cd apps/web
npm install
npm run dev        # Vite dev server with hot reload
npm run check      # typecheck + tests + build
```

---

## 4. Safe demo flow

This flow works entirely in mock mode. No real providers are called.

1. **Check Setup** — Open the dashboard. The Setup section shows provider and CLI
   engine status. Errors here are safe to ignore in demo mode.

2. **View Benchmark** — The Benchmark / Partners section shows registered partner
   profiles and their synthetic scorecard data. The Getting Started guide marks
   step 2 ready when at least one partner is present.

3. **Matchmaker Preview** — Enter a task description (or click a sample task
   button) and click **Preview Plan**. The matchmaker performs a dry-run and
   returns a routing plan. No partner jobs are submitted. Step 3 in the Getting
   Started guide marks ready.

4. **Create Plan** — In the Execution Plans section, enter a task summary, tick
   the **Confirm create** checkbox, and click **Create Plan**. The plan is saved
   to SQLite. Step 4 marks ready.

5. **Execute Mock** — On a saved plan in `planned` state, tick **Confirm execute**
   and click **Execute Mock**. The plan transitions `planned → running → done`
   locally. No provider adapters or CLI engines are called. Step 5 marks ready.

6. **Read Prototype Status** — The Prototype Status section at the top of the
   dashboard lists all feature statuses. Real Provider Execution and CLI Prompt
   Execution are both marked **not implemented**.

---

## 5. Security guardrails

- Dashboard binds to `127.0.0.1` by default (localhost only).
- No API keys are stored in SQLite or returned by any API endpoint.
- Secret-like strings are redacted before display.
- No write-capable dynamic tools in MCP Phase 1.
- No real execution occurs by default from the dashboard.
- All plan execution from the UI uses `execution_mode: "mock"` hardcoded.
- `execution_mode: "configured"` always returns `not_enabled`.

---

## 6. Known limitations

- **Mock execution only** — The dashboard flow does not call any real provider
  adapter or LLM. Mock execution transitions plan status locally.
- **Synthetic benchmark data** — Partner scorecards use dev/synthetic data unless
  real benchmark jobs are run via the CLI.
- **FlowState not persisted** — Getting Started completion state resets on page
  reload. This is intentional for the prototype.
- **LanceDB not integrated** — Semantic memory is absent. The SQLite KV cache
  is the only durable cache layer.
- **No real partner execution yet** — The matchmaker plan describes routing but
  does not dispatch jobs to partner models.
- **Single-user localhost** — No auth, no multi-user support, no TLS.

---

## 7. Recommended next steps after alpha

These are optional directions — not committed scope:

1. **Optional real execution spike** — Add an env-gated `execution_mode: "real"`
   path that dispatches to provider adapters. Gate behind
   `CORTEX_ENABLE_REAL_EXECUTION=true`.

2. **Optional LanceDB semantic memory** — Add a feature-flagged LanceDB backend
   for semantic job deduplication and context retrieval.

3. **Optional onboarding polish** — Improve first-run experience with a wizard
   that guides provider key setup before the dashboard loads.

4. **Optional benchmark real data** — Wire the CLI `cortex benchmark run` path
   to populate real scorecard data from actual LLM calls.
