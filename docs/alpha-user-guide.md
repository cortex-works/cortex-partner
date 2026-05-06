# Alpha User Guide

Cortex Partner — Phase 1.34 Playwright MCP Automated Alpha Dogfood

## What This Is

Cortex Partner is a **local prototype** for experimenting with multi-model routing and partner scorecard evaluation.
This alpha is a dogfood release — safe for internal use by the development team.

## Safety Guarantees

- **Mock execution only** — no real LLM provider calls are ever made in this alpha
- **No secrets stored** — API keys are read from environment variables at runtime only
- **Local only** — all data stays on your machine (SQLite in `~/.local/share/cortex/`)
- **No CLI prompt execution** — the alpha does not run LLM prompts from the CLI
- **No LanceDB** — semantic memory is optional future post-alpha work
- **No desktop/Tauri expansion** — desktop track remains frozen
- **No CI/CD rollout** — local verification only in this phase

## Quick Start

```bash
# Build
cargo build --release

# Check alpha readiness
./target/release/cortex alpha status

# Run doctor check
./target/release/cortex alpha doctor

# Start the dashboard
./target/release/cortex dashboard serve

# Open in browser
open http://127.0.0.1:8787
```

## Alpha CLI Commands

| Command | Description |
|---------|-------------|
| `cortex alpha status` | Print alpha readiness summary |
| `cortex alpha doctor` | Validate config and DB |
| `cortex alpha demo-plan` | Print demo flow steps |
| `cortex alpha demo-plan --mock-execute` | Preview matchmaker plan (mock) |
| `cortex alpha open-dashboard` | Print dashboard URL |
| `cortex alpha open-dashboard --open` | Open dashboard in browser |
| `cortex alpha seed-demo-data` | Seed synthetic demo data |
| `cortex alpha clear-demo-data` | Remove synthetic demo data |
| `cortex alpha report` | Print JSON alpha report |
| `cortex alpha report --markdown` | Print markdown alpha report |

## Dashboard Alpha Demo Panel

1. Start the dashboard: `cortex dashboard serve`
2. Open `http://127.0.0.1:8787`
3. Scroll to **Alpha Demo Panel**
4. Click **Seed Demo Data** → seeds multiple synthetic alpha demo partner personas
5. Click **Preview Demo Flow** → shows available partners
6. Click **Create Mock Plan** → creates a plan (mock, no provider calls)
7. Click **Execute Mock Plan** → simulates execution (no real provider or CLI calls)
8. Click **Export Alpha Report** → downloads a safe local report JSON
9. Click **Clear Demo Data** → removes synthetic data

## Data Model

- Demo partners:
	- `alpha_demo:cheap-routine`
	- `alpha_demo:tool-specialist`
	- `alpha_demo:safety-reviewer`
	- `alpha_demo:balanced-generalist`
- Source field: `synthetic_dev`
- Metadata includes `"not_real_benchmark": true, "synthetic": true`

## Reporting Issues Safely

- Do not paste API keys, tokens, or private prompts into bug reports.
- Include command outputs and endpoint responses only after confirming they contain no secrets.
- Prefer sharing `task_summary_hash` / safe preview fields instead of raw task text.
