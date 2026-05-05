# Alpha User Guide

Cortex Partner — Phase 1.29 Alpha Dogfood Pack

## What This Is

Cortex Partner is a **local prototype** for experimenting with multi-model routing and partner scorecard evaluation.
This alpha is a dogfood release — safe for internal use by the development team.

## Safety Guarantees

- **Mock execution only** — no real LLM provider calls are ever made in this alpha
- **No secrets stored** — API keys are read from environment variables at runtime only
- **Local only** — all data stays on your machine (SQLite in `~/.local/share/cortex/`)
- **No CLI prompt execution** — the alpha does not run LLM prompts from the CLI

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
4. Click **Seed Demo Data** → seeds 1 synthetic scorecard
5. Click **Preview Demo Flow** → shows available partners
6. Click **Create Mock Plan** → creates a plan (mock, no provider calls)
7. Click **Execute Mock** → simulates execution (no real calls)
8. Click **Clear Demo Data** → removes synthetic data

## Data Model

- Demo partner: `alpha_demo:synthetic-partner`
- Source field: `synthetic_dev`
- Metadata always includes `"not_real_benchmark": true, "synthetic": true`
