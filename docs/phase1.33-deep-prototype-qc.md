# Phase 1.33 — Deep Prototype QC

## Summary

Phase 1.33 is a deep QC sprint following Phase 1.32 Prototype Completion. No new major features were added. The sprint found and fixed concrete bugs introduced during prototype completion, verified all smoke scripts with enabled mode, and updated docs.

Mock-only execution remains true. No real provider execution. No CLI prompt execution.

## QC Findings and Fixes

### Module 1 — Run Safe Demo failure states

**Bug found:** When any step in the Run Safe Demo flow threw an error, the step label remained stuck at "running" instead of updating to "failed". Later steps correctly stayed at "pending", and the button re-enabled correctly, but the failing step was not visually marked.

**Fix applied:** The `runSafeDemoBtn` callback now tracks a `currentStep` counter. A `try/catch` wraps the entire multi-step sequence; on error, `setSafeDemoStep(currentStep, "failed")` is called before re-throwing. `makeButton`'s outer catch then shows the error message and re-enables the button.

**Tests added:**
- Step 0 fails → shows "failed", other steps stay "pending", button re-enables
- Step 3 fails → steps 0-2 show "done", step 3 shows "failed", button re-enables
- Step list renders with 5 "pending" items initially (regression)

### Module 2 — localStorage safety

**Bugs found:**
- `saveLocalProgress` used `...progress` spread, which at runtime copies all enumerable own properties including any extra fields that may have been spread from parsed JSON in `loadLocalProgress`.
- `appendTimelineEvent` stored the `details` string without length cap, allowing arbitrarily large strings to be written to localStorage.

**Fixes applied:**
- `saveLocalProgress` now explicitly picks each known field by name, ensuring only `setupViewed`, `demoDataSeeded`, `benchmarkViewed`, `previewGenerated`, `planCreated`, `mockExecuted`, `reportExported`, `latestPlanId`, and `updatedAt` are ever written.
- `appendTimelineEvent` now caps `details` to 120 characters via `String(details).slice(0, 120)`.

**Tests added:**
- Corrupt JSON in progress key recovers cleanly (empty progress)
- Corrupt JSON in timeline key recovers cleanly (empty list)
- Timeline details are stored truncated to ≤120 chars
- Reset removes both `cortex.alpha.localProgress` and `cortex.alpha.timeline` keys
- Storage does not contain `SECRET_SHOULD_NOT_APPEAR`

### Module 3 — Alpha report markdown consistency

**Bug found:** The frontend `buildAlphaReportMarkdown` function was missing three fields that the CLI's `render_alpha_report_markdown` includes:
- `real_provider_execution: not_implemented`
- `cli_prompt_execution: not_implemented`
- `prompt_execution: false`

It was also missing an "Issue Report Checklist" section present in the CLI markdown.

**Fix applied:** Added all three fields to the header section of `buildAlphaReportMarkdown` and added an "## Issue Report Checklist" section with four checklist items matching the CLI output.

**Tests added:**
- Copy markdown button captures markdown containing `Real provider execution`, `CLI prompt execution`, `Prompt execution`, `Issue Report Checklist`, `Known Limitations`, and `not_implemented`
- Copy markdown result shows "Copied alpha report markdown" when clipboard is available
- Copy markdown result shows "Clipboard not available — use Download instead" when clipboard is absent

### Module 4 — API and cache consistency

**Finding:** No bugs found. Cache invalidation is correct for all alpha endpoints:
- `seed` clears `benchmark`, `matchmaker`, and `mixed_plans` namespaces
- `clear` clears `benchmark`, `matchmaker`, and `mixed_plans` namespaces
- `create-plan` clears `mixed_plans` namespace
- `execute-mock` clears `mixed_plans` namespace
- `get_alpha_report`, `get_alpha_status`, and `get_alpha_demo_data_status` are uncached and always query the database fresh
- Unknown `/api/alpha/*` routes return consistent JSON 404 via the `not_found` fallback

### Module 5 — UI navigation and action-state

**Bugs found:**
- `copyTextSafe` returned `void`, so callers could not know whether the clipboard write succeeded. The copy markdown button always showed "Copied alpha report markdown" even when the clipboard API was unavailable.
- The Quick Actions "Run Safe Demo" button clicked the alpha panel button but did not scroll the page to the alpha panel, leaving the user with no visible progress feedback.

**Fixes applied:**
- `copyTextSafe` now returns `boolean` — `true` if the clipboard API is present, `false` otherwise.
- The copy markdown button shows `"Copied alpha report markdown"` when `copyTextSafe` returns `true`, or `"Clipboard not available — use Download instead"` when it returns `false`.
- `tryRunSafeDemo` now calls `elements.alphaDemoPanel.scrollIntoView({ behavior: "smooth", block: "start" })` before clicking the alpha panel button, so users see the step-by-step progress.

### Module 6 — Enabled smoke deep run

All three enabled smokes passed without requiring script changes:

| Smoke | Result |
|-------|--------|
| `CORTEX_ENABLE_ALPHA_DOGFOOD_SMOKE=true ./scripts/alpha-dogfood-smoke.sh` | PASS |
| `CORTEX_ENABLE_ALPHA_DOGFOOD_SMOKE=true CORTEX_ALPHA_SMOKE_START_SERVER=true ./scripts/alpha-demo-flow-smoke.sh` | PASS |
| `CORTEX_ENABLE_WEB_DASHBOARD_SMOKE=true ./scripts/web-dashboard-smoke.sh` | PASS |

## Verification Totals

| Check | Result |
|-------|--------|
| `cargo fmt --all -- --check` | clean |
| `cargo clippy --all-targets --all-features -- -D warnings` | clean |
| `cargo test --all` | 534 passed |
| Frontend tests (vitest) | 89 passed |
| Frontend typecheck + build | pass |
| `cli-smoke.sh` | PASS |
| `mcp-smoke.sh` | PASS |
| `dashboard-smoke.sh` | SKIP (requires CORTEX_ENABLE_DASHBOARD_SMOKE) |
| `web-dashboard-smoke.sh` (default) | SKIP (requires CORTEX_ENABLE_WEB_DASHBOARD_SMOKE) |
| `alpha-dogfood-smoke.sh` (default) | SKIP (requires CORTEX_ENABLE_ALPHA_DOGFOOD_SMOKE) |
| `alpha-demo-flow-smoke.sh` (default) | SKIP (requires CORTEX_ENABLE_ALPHA_DOGFOOD_SMOKE) |
| `alpha-dogfood-smoke.sh` (enabled) | PASS |
| `alpha-demo-flow-smoke.sh` (enabled) | PASS |
| `web-dashboard-smoke.sh` (enabled) | PASS |
| Truth audit | no false claims found |

## Remaining Stubs

- Real provider execution: not implemented (by design)
- CLI prompt execution: not implemented (by design)
- LanceDB semantic memory: optional future post-alpha work
- CI/CD and GitHub Actions: not in scope
- Desktop/Tauri: frozen experimental reference

## Recommended Next Step

Manual dogfood by the user: open the dashboard, click Run Safe Demo, and verify the step-by-step flow end to end. If the prototype feels solid, decide whether to spike real execution or semantic memory first for post-alpha work.
