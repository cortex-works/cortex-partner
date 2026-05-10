# Manual Dogfood Guide

## Goal

Use this checklist before sharing a Local Alpha build or release artifact.

Normal development should not use this guide by default. For normal work, run a light baseline and produce `*-code-review.zip` with `./scripts/package-code-review-bundle.sh` instead of a full source or review archive.

## Normal Development Default

- Run `./scripts/normal-verify.sh`
- Run `./scripts/normal-verify.sh --fast --serial-rust` when you want the preferred lighter targeted pass
- Run `./scripts/normal-verify.sh --clippy --full-rust --serial-rust` when you intentionally want the heavier non-release path with flaky Rust tests guarded
- Run `./scripts/normal-verify.sh --full-rust --serial-rust` when only the Rust flake guard is needed
- Run `./scripts/package-code-review-bundle.sh --self-test` when review-bundle completeness changes
- Run `cargo build --bin cortex && CORTEX_BIN=target/debug/cortex ./scripts/partner-command-surface-proof.sh` when partner CLI command wiring or JSON output changes
- Run `cargo build --bin cortex && CORTEX_BIN=target/debug/cortex ./scripts/partner-context-budget-proof.sh` when planner, budget, route, or MCP compact/resource-link behavior changes
- Run `cargo build --bin cortex && CORTEX_BIN=target/debug/cortex ./scripts/token-optimization-proof.sh` when token/context compaction behavior changes
- Run `cargo build --bin cortex && CORTEX_BIN=target/debug/cortex ./scripts/dashboard-partner-api-proof.sh` when dashboard planner, budget, route, or frontend client wiring changes
- Run `cargo build --bin cortex && CORTEX_BIN=target/debug/cortex ./scripts/mcp-resource-read-proof.sh` when compact MCP resource refs or `resources/read` behavior changes
- Run `./scripts/dashboard-planner-browser-proof.sh` when planner panel browser interactions change; it runs only the mocked planner Playwright spec, validates `Copy Compact Summary`, uses a cross-platform artifact guard, and creates no screenshots/videos/traces/release artifacts on pass
- Run `./scripts/dashboard-planner-browser-proof.sh --self-test` when the browser-proof guard helpers change and you want to run the cheap non-Playwright self-test
- Run `./scripts/normal-verify-self-test.sh` when the timeout runner or normal verification harness changes
- Create a changed-files review zip with `./scripts/package-code-review-bundle.sh`
- Do not use one giant redirected `&&` chain for normal verification; `./scripts/normal-verify.sh` already provides per-step progress, timeouts, and log files.
- Changed text files above `120000` bytes should be patch-only by default in `git_truth/large_file_patches/`; they should not disappear from review coverage.
- Allowlisted changed text files may still be copied in full only when they stay at or below the `250KB` hard cap.
- The bundle command should print summary stats including head/base refs, changed-path counts, largest copied file, and largest patch-only file.
- Use compact dynamic tool results for partner workflow checks; do not paste raw full file/search output into review context
- Treat full review artifacts, source archives, screenshots, and phase logs as release-mode only unless explicitly requested

## Checklist

Release mode only:

- [ ] Run `cargo check --workspace`
- [ ] Run `cargo clippy --all-targets --all-features -- -D warnings`
- [ ] Run `RUST_TEST_THREADS=1 cargo test --all`
- [ ] Run `cd apps/web && npm run check`
- [ ] Run `cd apps/web && npm run e2e:v01`
- [ ] Run `CORTEX_ENABLE_V01_BROWSER_ACCEPTANCE=true ./scripts/v0.1-browser-acceptance.sh`
- [ ] Run `CORTEX_ENABLE_UI_SCREENSHOT_OVERVIEW=true ./scripts/ui-screenshot-overview.sh`
- [ ] Open the dashboard and confirm the hero still says `Local Alpha`.
- [ ] Confirm the screenshot-facing panels look reviewable rather than raw prototype rows.
- [ ] Confirm no Execute Real control appears anywhere in the browser UI.
- [ ] Confirm Provider Models shows env var names only, never key values.
- [ ] Confirm Dynamic Tools remain read-only and browser toggles never expose shell access.
- [ ] Confirm Partner Planner Readiness renders plan, budget, and route data for the workflow selector, still shows `read-only`, `no live provider calls`, and `dashboard real execution disabled`, progressively updates cards as each endpoint settles, shows workflow preset help text, exposes the `Planner Proof Status` card with normal-mode proof commands plus `mocked browser proof` and `no release artifacts` labels, and keeps successful cards visible with endpoint-specific errors when one of plan/budget/route fails.
- [ ] Confirm `Copy Compact Summary` stays local/read-only and shows a clipboard fallback message instead of attempting execution when clipboard access is unavailable.
- [ ] Confirm Partner Routing, Token Reduction, Provider Tool Parity, and Local Data all render.
- [ ] Run `./scripts/normal-verify.sh --fast --serial-rust`.
- [ ] Run `./scripts/partner-command-surface-proof.sh` and confirm `partner plan`, `partner budget`, `partner route`, and `partner workflow` all report PASS without live providers.
- [ ] Run `./scripts/partner-context-budget-proof.sh` and confirm all 10 planner workflows, budget packs, routes, and the MCP compact call pass.
- [ ] Run `cargo build --bin cortex && CORTEX_BIN=target/debug/cortex ./scripts/dashboard-partner-api-proof.sh` and confirm all 10 workflows pass with no real execution.
- [ ] Run `cargo build --bin cortex && CORTEX_BIN=target/debug/cortex ./scripts/mcp-resource-read-proof.sh` and confirm safe compact MCP resource refs read back through `resources/read` while `.env` and traversal stay denied.
- [ ] Run `./scripts/token-optimization-proof.sh` and confirm it reports `compact_workflow_proof`, `context_budget_proof`, `mcp_compact_result_proof`, `repo_summary_large_proof`, and `diff_triage_large_proof`.
- [ ] Run `./scripts/live-provider-dogfood.sh` and confirm it exits safe-by-default without cloud calls.
- [ ] Run `./scripts/live-partner-workflow-dogfood.sh` and confirm current workflow aliases plus AUTO/HYBRID/provider recommendation checks pass.
- [ ] Run `./scripts/native-loop-live-proof.sh` and confirm it records `not_run` in safe mode when live gates are absent.
- [ ] Run `./scripts/provider-loop-matrix-proof.sh` and confirm Gemini 2.0 is unsupported and `openrouter/free` is not recommended.
- [ ] Run `PHASE_NAME=phase1.70 ./scripts/generate-phase-dogfood-logs.sh`.
- [ ] Run `PHASE_NAME=phase1.70 CORTEX_FINAL_RELEASE_STRICT=true RUST_TEST_THREADS=1 ./scripts/final-release-proof.sh`.
- [ ] Create `cortex-partner-v0.1.0-alpha.2-source.zip` from `HEAD`.
- [ ] Create `cortex-partner-v0.1.0-alpha.2-review-artifacts.zip` from the manifest-backed screenshots and Phase 1.70 dogfood logs.
- [ ] Verify both archives are free of `.env`, keys, `target/`, `node_modules/`, and `dist/`.

## Optional Live Checklist

- [ ] Export `CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD=true`
- [ ] Export `CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD=true`
- [ ] Export `CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF=true`
- [ ] Export `CORTEX_ENABLE_REAL_PROVIDERS=true`
- [ ] Export `CORTEX_ENABLE_REAL_EXECUTION=true`
- [ ] Export only the needed provider API keys and verify no values appear in logs
- [ ] Run `./scripts/live-provider-dogfood.sh --json` when live provider evidence is required
- [ ] Run `./scripts/live-partner-workflow-dogfood.sh --json` when live workflow evidence is required
- [ ] Run `./scripts/native-loop-live-proof.sh --json` when native-loop live evidence is required

## Expected Safety State

- API keys stay in env vars only.
- No raw prompt or full output dumps in release artifacts.
- Dynamic and MCP tool results stay summary-first, capped, secret-scanned, and read-only.
- MCP compact `tools/call` responses should keep summary text first, add `resource_link` content only when a source URI has safe `resources/read` backing, and keep `structuredContent == compact_result`.
- `./scripts/normal-verify.sh` should be the default normal-mode verification entrypoint; per-step logs live under `logs/normal-verify/` unless a custom log dir is supplied.
- Standalone proof scripts should normally reuse `CORTEX_BIN=target/debug/cortex` after `cargo build --bin cortex` so normal mode does not pay repeated `cargo run` startup costs.
- `./scripts/mcp-resource-read-proof.sh` should pass without live providers and confirm bounded readback plus `.env` and traversal denial for safe compact MCP refs.
- Token reduction proof values are local estimates unless provider-reported usage exists.
- Dashboard Execute Real remains unavailable.
- Dashboard Partner Planner Readiness remains read-only, never triggers live providers, progressively updates planner cards, and can partially render successful planner cards when one endpoint fails.
- `Copy Compact Summary` remains a local clipboard convenience only; it does not invoke providers or execution flows.
- `./scripts/dashboard-planner-browser-proof.sh` remains optional targeted normal-mode coverage, stays headless by default, uses a cross-platform guard against screenshot/video/trace/report artifacts on pass, and does not replace `./scripts/normal-verify.sh --fast --serial-rust`.
- `--headed` and `--debug` are local debugging options only; if artifacts are intentionally desired, use release mode or a manual debug run instead of the normal browser proof.
- Write tools remain disabled.
- Real provider runs stay env-gated.
- Dashboard dogfood log visibility remains a future UI enhancement rather than an active release blocker.