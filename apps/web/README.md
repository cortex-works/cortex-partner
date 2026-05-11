# Browser Dashboard (v0.1.0-alpha.3)

Lightweight browser dashboard for the local Cortex server. Part of the Cortex Partner v0.1 Local Alpha hobby OSS release.

## Quick Start

```bash
npm install
npm run dev       # development server
npm run build     # production build to dist/
npm run test      # run tests
npm run check     # typecheck + test + build
npm run e2e:v01   # Playwright browser suite (auto-starts local dashboard)
npm run e2e:screenshots  # Programmatic screenshot capture helper
```

The dashboard consumes local API routes under `/api/*` from `cortex dashboard serve`.

For repo-level normal verification, use `./scripts/normal-verify.sh` from the repository root instead of building one giant chained command around `npm run typecheck`; the harness already gives the web step its own timeout and log file.

The preferred browser-safe repo command is `./scripts/normal-verify.sh --fast --serial-rust`. For the planner-side dashboard contract only, build the CLI once and run `CORTEX_BIN=target/debug/cortex ./scripts/dashboard-partner-api-proof.sh` from the repository root. For safe compact MCP resource readback, run `CORTEX_BIN=target/debug/cortex ./scripts/mcp-resource-read-proof.sh`. For an optional browser click-through proof of the planner panel, run `./scripts/dashboard-planner-browser-proof.sh`; it runs only the mocked planner Playwright spec, validates `Copy Compact Summary` plus the proof-status card, stays headless by default, uses a cross-platform artifact guard, and creates no screenshots/videos/traces/release artifacts on pass. Use `./scripts/dashboard-planner-browser-proof.sh --self-test` to run the cheap helper-only self-test.

## Release Polish

- Home, Provider Models, Dynamic Tools, Partner Planner Readiness, Partner Routing, Token Reduction, Provider Tool Parity, and Local Data now render as review-friendly cards for Local Alpha screenshots.
- Dashboard controls keep the same API behavior while exposing clearer state for screenshots and manual review.
- `npm run check` currently covers `100` frontend tests before the production build step.
- `npm run e2e:v01` currently covers `32` Playwright checks across the dashboard flows.

## v0.1.0-alpha.3 Notes

- Provider parity, AUTO, and HYBRID views remain runtime-derived from the Rust backend.
- The browser still does not expose any `Execute Real` control.
- `Partner Planner Readiness` is read-only and uses the existing planner, budget, and route API surfaces for the same 10 workflows shown by the CLI.
- The planner panel shows omitted items, selected items, provider decisions, and fallback chains without live provider calls or real task execution.
- The planner panel now shows a `Planner Proof Status` card with normal-mode command snippets for `./scripts/normal-verify.sh --fast --serial-rust`, `./scripts/dashboard-partner-api-proof.sh`, the optional browser proof, and `./scripts/mcp-resource-read-proof.sh`.
- The planner cards now update progressively as plan, budget, and route responses settle, so one successful section does not wait for the others to render.
- Workflow preset help text explains what each of the 10 read-only workflows is meant to inspect.
- `Copy Compact Summary` copies a short local planner summary and falls back to a visible message when the clipboard API is unavailable.
- The optional planner browser proof is `./scripts/dashboard-planner-browser-proof.sh`; it keeps the path normal-mode only, uses mocked planner endpoints, checks copy feedback plus copied summary content, and does not require live provider keys.
- `--headed` and `--debug` are local debugging options only; if screenshots or traces are intentionally wanted, use release mode or a manual debug run instead of the normal browser proof.
- If one of the planner, budget, or route requests fails, the successful cards still render and the failed card shows a concise endpoint-specific error.
- Backend partner planner, budget, route, dynamic tool, and MCP results are compact, capped, read-only summaries; the dashboard should not expose raw full file/search output.
- Repo-level code-review bundles now treat changed text files above `120000` bytes as patch-only by default, keep those files reviewable through `git_truth/large_file_patches`, and print bundle summary stats including the largest copied and patch-only files.
- MCP dynamic tools expose compact output schemas and return summary-first content, `resource_link` content only when a source URI has safe `resources/read` backing, plus `structuredContent` and `compact_result` for clients that need machine-readable sidecar context.
- Phase dogfood log summaries are currently packaged as review artifacts rather than shown in a dedicated dashboard panel.
- `v0.1.0-alpha.3` is the published GitHub pre-release for the current local alpha milestone; this README tracks the dashboard behavior that shipped in that release.
- Surfacing those dogfood summaries in the UI is deferred as a future enhancement, not a blocker for the safe RC proof.

## Screenshot Integrity

- Fresh release screenshots are generated by `scripts/ui-screenshot-overview.sh`.
- The programmatic capture helper lives at `apps/web/e2e/screenshot-overview.ts`.
- Capture output is selector-scoped and stored in `artifacts/ui-overview/`.
- `artifacts/ui-overview/screenshot-manifest.json` records timestamps, selectors,
  marker text, file size, and SHA-256 for every screenshot.
- Screenshot generation fails if duplicate images or secret-like values are detected.
- Review packaging rejects stale manifests, checksum mismatches, and duplicate screenshot content.

## Architecture

- `src/main.ts` — entry point, mounts dashboard
- `src/dashboard_ui.ts` — UI rendering and interaction
- `src/api.ts` — typed API client
- `src/types.ts` — TypeScript interfaces
- `src/safety.ts` — redaction, escape, capping
- `src/render_helpers.ts` — safe DOM text assignment

## Safety

- Dynamic values render through safe DOM text paths (no innerHTML injection)
- Secret-like strings redacted, long text capped
- No Execute Real control in the browser
- Partner Planner Readiness stays read-only and never invokes live providers
- No dashboard real-provider execution path; live provider calls remain CLI/script-only and env-gated
- No API key storage or display
- Dynamic tools remain read-only in browser flows
- Write tools and arbitrary shell execution remain disabled
