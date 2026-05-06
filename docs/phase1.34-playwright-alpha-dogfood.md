# Phase 1.34 — Playwright MCP Automated Alpha Dogfood

## Date
2026-05-06

## Status
Complete. All browser scenarios run and verified via Playwright MCP.

## What Playwright MCP Tested

| Scenario | Result | Notes |
|---|---|---|
| Dashboard page load | PASS | No console errors, title visible |
| All sections visible | PASS | Getting Started, Prototype Status, Alpha Demo, Safety, etc. |
| No "Execute Real" text | PASS | All execution labels say mock_only |
| Run Safe Demo full flow | PASS | All 5 steps marked done, timeline updated |
| Manual step-by-step flow | PASS | Backend APIs all work, localStorage progress saved |
| Alpha Report export | PASS | JSON/Markdown contain required fields |
| localStorage security | PASS | Namespaced keys, no secrets, no raw prompts |
| Server-down error recovery | PASS | Failed step labeled, later steps not done, button re-enabled |
| Server restart recovery | PASS | Reopens and works after restart |
| Copy feedback | PASS | Clipboard feedback shows |

## Browser Scenarios Covered

1. **Dashboard smoke** — page load, all sections, no console errors
2. **Run Safe Demo** — one-click auto flow with progress tracking
3. **Manual step flow** — individual button clicks through all steps
4. **Report export** — JSON API, markdown copy, downloads available
5. **Error recovery** — server-down shows failed step, can retry
6. **localStorage safety** — no secrets, no raw prompts, namespaced keys
7. **Security markers** — no "Execute Real", no production claims, no API key exposure

## Bugs Found

None. All automated assertions pass.

The Phase 1.33 fixes (failed step labels, localStorage field selection, capped details, report completeness, clipboard feedback) remain effective and were verified end-to-end through Playwright browser automation.

## Fixes Applied

- Added 7 frontend tests (copyText failure path + formatStatus edge cases) to fill coverage gaps identified during exploration: `apps/web/src/safety.test.ts`
- No UI/API code changes were needed
- Created reusable dogfood script: `scripts/playwright-alpha-dogfood.sh`
- Created dogfood checklist: `docs/playwright-alpha-dogfood-checklist.md`

## Remaining Limitations (By Design)

- Real provider execution: not implemented
- CLI prompt execution: not implemented
- LanceDB semantic memory: future optional
- CI/CD / GitHub Actions: not used
- Desktop/Tauri: frozen experimental
- LLM-as-judge: not implemented
- Write tools: not implemented
- Retry logic: not implemented
- Playwright npm dependency: not added (MCP-based testing)

## How to Rerun Dogfood

```bash
# Shell smoke (API-level)
CORTEX_ENABLE_ALPHA_DOGFOOD_SMOKE=true ./scripts/alpha-dogfood-smoke.sh

# Full browser dogfood (requires Playwright MCP in coding assistant)
CORTEX_ENABLE_PLAYWRIGHT_ALPHA_DOGFOOD=true ./scripts/playwright-alpha-dogfood.sh
```

Then follow the printed checklist using Playwright MCP in this coding assistant.

## Manual Fallback Checklist

If Playwright MCP is unavailable:
1. `cargo run --bin cortex -- dashboard serve --host 127.0.0.1 --port 8787`
2. Open `http://127.0.0.1:8787` in a browser
3. Walk through the checklist in `scripts/playwright-alpha-dogfood.sh`
4. Run `./scripts/alpha-dogfood-smoke.sh` for API-level verification

## Next Recommendation

Prototype is stable for manual dogfood. Continue collecting friction from real use. No new features needed until user feedback identifies specific gaps.
