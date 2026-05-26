# Synthetic Thai Election Reporting Benchmark

Scenario id: synthetic_thai_election_2026

This fixture is a bounded real-use benchmark for comparing a cortex-partner assisted coding session with a raw-context baseline on the same workload.

Important: every party name, vote total, turnout figure, seat count, and coalition note in this folder is synthetic. This is not a record of a real Thai election.

## Workload

The benchmark asks an agent to review and extend a small election reporting system that can:

- load the simulated February 2026 parliamentary result dataset
- present national summary cards for turnout, seat leader, and coalition readiness
- show party vote and seat standings
- highlight turnout leaders from sampled provinces
- surface coalition watch notes for likely government formations
- export a markdown briefing to reports/feb-2026-election-report.md

## Key Facts

- House seats: 500
- Constituency seats: 400
- Party-list seats: 100
- Majority threshold: 251
- Output report path: reports/feb-2026-election-report.md
- Unique search tag: synthetic_thai_election_2026

## Folder Map

- data/feb-2026-simulated-results.json: synthetic election dataset
- research/requirements.md: reporting and evaluation requirements
- src/election-analysis.mjs: shared analysis and markdown rendering logic
- src/report-markdown.mjs: markdown report generator
- app/index.html: static reporting dashboard
- app/app.js: browser-side rendering and markdown download flow
- app/styles.css: standalone dashboard styling

## Rebuild

From the repository root:

```bash
node benchmarks/thai-election-2026/src/report-markdown.mjs --write
scripts/thai-election-live-assessment.sh
```

To preview the browser dashboard, serve the folder with a local static file server and open app/index.html through http.

`scripts/thai-election-live-assessment.sh` generates a live local assessment in `docs/thai-election-cortex-partner-live-assessment.md` using the current Ollama-ready environment plus safe-run logs under `proof-matrix-results/thai-election-live-assessment/`.