# Alpha User Guide

Alpha mode is the safe local walkthrough surface for Cortex Partner. It lets you inspect readiness, seed demo data, open the dashboard, and export a local report without making real provider calls.

## Use Alpha Mode When You Want To

- validate config, database wiring, and dashboard routes
- load deterministic demo data into the local database
- walk through the dashboard safely before enabling real providers
- export a local alpha report for your own review

Real provider probes and `target/debug/cortex exec real ...` stay outside alpha mode and remain explicitly gated.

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
| `target/debug/cortex alpha status` | Show alpha readiness for config, DB, and routes |
| `target/debug/cortex alpha doctor` | Check local readiness without provider calls |
| `target/debug/cortex alpha demo-plan` | Show the deterministic demo flow |
| `target/debug/cortex alpha demo-plan --mock-execute` | Include the mock execution step |
| `target/debug/cortex alpha open-dashboard` | Print the dashboard URL |
| `target/debug/cortex alpha open-dashboard --open` | Open the dashboard in the default browser |
| `target/debug/cortex alpha seed-demo-data` | Seed deterministic synthetic demo data |
| `target/debug/cortex alpha clear-demo-data` | Remove the seeded demo data |
| `target/debug/cortex alpha report --json` | Export the alpha report as JSON |
| `target/debug/cortex alpha report --markdown` | Export the alpha report as Markdown |
| `target/debug/cortex alpha guide` | Print the built-in alpha command guide |

## Recommended Flow

1. Start the API with `target/debug/cortex dashboard serve --host 127.0.0.1 --port 8787`
2. Seed demo data with `target/debug/cortex alpha seed-demo-data`
3. Review the flow with `target/debug/cortex alpha demo-plan`
4. Open the dashboard and inspect the alpha panel
5. Export a report with `target/debug/cortex alpha report --markdown`
6. Clear demo data with `target/debug/cortex alpha clear-demo-data` when finished

## What Alpha Mode Does Not Do

- no real provider execution
- no repository writes
- no API key storage in the database
- no change to the write-disabled boundary

## When To Leave Alpha Mode

Use the non-alpha commands when you need:

- `target/debug/cortex provider ...` for provider setup and probes
- `target/debug/cortex partner ...` or `target/debug/cortex matchmaker ...` for workflow routing
- `target/debug/cortex exec real ...` for live provider execution

## Safe Sharing

- Do not paste API keys, tokens, or private prompts into bug reports.
- Prefer JSON or Markdown report output over raw terminal history.
- Check dashboard screenshots or copied responses before sharing them.
