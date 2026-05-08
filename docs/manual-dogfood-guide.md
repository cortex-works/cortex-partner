# Manual Dogfood Guide

## Goal

Use this checklist before sharing a Local Alpha build or release artifact.

## Checklist

- [ ] Run `cargo check --workspace`
- [ ] Run `cargo clippy --all-targets --all-features -- -D warnings`
- [ ] Run `cd apps/web && npm run check`
- [ ] Run `cd apps/web && npm run e2e:v01`
- [ ] Run `CORTEX_ENABLE_V01_BROWSER_ACCEPTANCE=true ./scripts/v0.1-browser-acceptance.sh`
- [ ] Run `CORTEX_ENABLE_UI_SCREENSHOT_OVERVIEW=true ./scripts/ui-screenshot-overview.sh`
- [ ] Open the dashboard and confirm the hero still says `Local Alpha`.
- [ ] Confirm the screenshot-facing panels look reviewable rather than raw prototype rows.
- [ ] Confirm no Execute Real control appears anywhere in the browser UI.
- [ ] Confirm Provider Models shows env var names only, never key values.
- [ ] Confirm Dynamic Tools remain read-only and browser toggles never expose shell access.
- [ ] Confirm Partner Routing, Token Reduction, Provider Tool Parity, and Local Data all render.
- [ ] Run `./scripts/token-optimization-proof.sh` and confirm it reports `partner_workflow_proof` plus `tool_backed_large_proof`.
- [ ] Run `CORTEX_FINAL_RELEASE_STRICT=true ./scripts/final-release-proof.sh`.
- [ ] Create the clean source archive from `HEAD`.
- [ ] Create the fresh phase1.65 review artifact from the manifest-backed screenshots.
- [ ] Verify both archives are free of `.env`, keys, `target/`, `node_modules/`, and `dist/`.

## Expected Safety State

- API keys stay in env vars only.
- No raw prompt or full output dumps in release artifacts.
- Dashboard Execute Real remains unavailable.
- Write tools remain disabled.
- Real provider runs stay env-gated.