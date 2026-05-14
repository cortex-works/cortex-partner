# Alpha User Guide

## What Alpha Mode Covers

The `cortex alpha ...` commands are the mock-safe demo surface for Cortex Partner. They are meant for local dogfooding, smoke checks, and dashboard demos without making real provider calls.

Use alpha mode when you want to:

- validate config, database wiring, and dashboard routes
- seed deterministic demo data
- preview the alpha flow in the dashboard
- export a safe local alpha report

Do not use alpha mode as proof that real-provider execution is enabled. Real provider probes and `cortex exec real` are separate, env-gated surfaces outside the alpha commands.

## Safety Boundaries

- Alpha commands are mock-safe. They do not perform real provider execution.
- API keys are read from environment variables only when non-alpha commands need them.
- Demo data is local-only and tagged as synthetic.
- All state stays in the local SQLite database under `~/.cortex` unless `CORTEX_DATA_DIR` overrides it.
- Dashboard planner memory context stays local-only as well: compact context packs can be stored and queried through the dashboard without enabling live providers or write tools.
- Repo-root write tooling is still disabled; alpha mode does not change that boundary.

## Quick Start

```bash
cargo build
target/debug/cortex alpha status
target/debug/cortex alpha doctor
target/debug/cortex dashboard serve --host 127.0.0.1 --port 8787
target/debug/cortex alpha open-dashboard --open
```

If you only want the command map first:

```bash
target/debug/cortex alpha guide
```

## Alpha Commands

| Command | What it does |
|---|---|
| `target/debug/cortex alpha status` | Print alpha readiness summary for DB, config, and routes |
| `target/debug/cortex alpha doctor` | Validate config, DB, and routes without provider calls |
| `target/debug/cortex alpha demo-plan` | Print the deterministic demo flow |
| `target/debug/cortex alpha demo-plan --mock-execute` | Include the mock execution step in the demo flow |
| `target/debug/cortex alpha open-dashboard` | Print the dashboard URL |
| `target/debug/cortex alpha open-dashboard --open` | Open the dashboard in the default browser |
| `target/debug/cortex alpha seed-demo-data` | Seed deterministic synthetic demo data |
| `target/debug/cortex alpha clear-demo-data` | Remove `synthetic_dev` demo data |
| `target/debug/cortex alpha report --json` | Export the alpha report as JSON |
| `target/debug/cortex alpha report --markdown` | Export the alpha report as Markdown |
| `target/debug/cortex alpha guide` | Print the built-in alpha command and route guide |

## Recommended Demo Flow

1. Start the API: `target/debug/cortex dashboard serve --host 127.0.0.1 --port 8787`
2. Seed demo data: `target/debug/cortex alpha seed-demo-data`
3. Review the flow: `target/debug/cortex alpha demo-plan`
4. Preview the mock execution path: `target/debug/cortex alpha demo-plan --mock-execute`
5. Open the dashboard and exercise the alpha panel
6. Export a report: `target/debug/cortex alpha report --markdown`
7. Clear demo data when finished: `target/debug/cortex alpha clear-demo-data`

The same dashboard session can also be used to inspect the `Partner Planner Readiness` panel and exercise the local memory-context store/query flow. This stays read-only, writes only compact context metadata into local SQLite, and does not require live providers.

## Dashboard Alpha Endpoints

The alpha demo panel is backed by local-only routes under `/api/alpha/`, including:

- `GET /api/alpha/status`
- `GET /api/alpha/report`
- `GET /api/alpha/demo-data/status`
- `POST /api/alpha/demo-data/seed`
- `POST /api/alpha/demo-data/clear`
- `POST /api/alpha/demo-flow/preview`
- `POST /api/alpha/demo-flow/create-plan`
- `POST /api/alpha/demo-flow/execute-mock`

List the full dashboard API surface at any time with:

```bash
target/debug/cortex dashboard routes
```

The non-alpha read-only planner surfaces also include local context memory endpoints:

- `POST /api/context/ingest`
- `GET /api/context/query`

## Demo Data Shape

- Demo partners are stored as synthetic local records.
- Demo rows use `source=synthetic_dev`.
- Synthetic metadata marks the records as non-benchmark demo data.

## When to Leave Alpha Mode

Use non-alpha commands when you need one of these:

- `target/debug/cortex provider ...` for provider setup, probes, and health
- `target/debug/cortex partner ...` or `target/debug/cortex matchmaker ...` for partner routing workflows
- `target/debug/cortex exec real ...` for env-gated real provider execution
- `target/debug/cortex tools write-plan ...` or `target/debug/cortex tools architecture-next ...` for write-safety and architecture-only previews

## Reporting Issues Safely

- Do not paste API keys, tokens, or private prompts into bug reports.
- Prefer command output that contains hashes, summaries, and capped previews over raw task text.
- If you share dashboard responses, confirm they do not include local secrets first.
