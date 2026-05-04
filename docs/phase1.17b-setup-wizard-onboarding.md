# Phase 1.17B-QC — Setup Wizard UI Robustness + Static Safety Tests

Status: complete and superseded by Phase 1.18 Desktop Release Packaging Matrix for release tooling and packaging workflow scaffolding.

## Summary

Phase 1.17B-QC extends the original 1.17B implementation with verification and robustness work:

- frontend test harness in `apps/desktop` (Vitest)
- progress-model test coverage for warning/healthy transitions
- escaping and redaction test coverage for helper functions
- snippet/copy helper test coverage
- static desktop safety scanner wired into `npm run check`
- helper extraction to keep main wizard orchestration testable and stable

Phase 1.17B improves the Tauri desktop setup wizard with:

- **Progress model** (`progress.ts`): Pure function `computeWizardProgress()` that
  maps live status data to step cards with status, summaries, and actionable next steps.
- **Provider onboarding UI**: Per-provider cards showing `display_name`, `kind`, `class`,
  `model_count`, `api_key_env` (present/missing badge), and a copyable
  `export ENV_VAR=your_key_here` hint. Provider-specific help texts for
  OpenRouter, Groq, Cerebras, Ollama, etc. API key *values* are never displayed.
- **CLI engine onboarding UI**: Cards showing executable availability, version, validation
  level, probe status, mutation guard status, and latest validation timestamp.
  Copyable probe and prompt-validation commands with explicit opt-in notice.
- **MCP setup UX**: Client selector (Claude Desktop / generic stdio), snippet preview with
  copy button, placeholder path warning, and a four-step setup checklist.
- **Diagnostics UX**: Collapsible sections per category, redaction notice, timestamp/version
  display, and download-to-disk option.
- **UI helpers**: `statusBadge`, `boolBadge`, `presentBadge`, `envVarHint`, `copyCmd`,
  `stepCard`, `safetyNotice`, `jsonPreview` component functions.
- **CSS additions**: `.progress-grid`, `.step-card`, `.badge`, `.card`, `.copy-row`,
  `.env-hint`, `.checklist`, `.diag-section`, `.client-selector`.
- **`check` script**: `npm run check` runs `typecheck`, `test`, `build`, and `static-safety`.

## Safety Model

- No API key values are rendered anywhere in the wizard UI.
- No provider completion calls are triggered by this wizard.
- No CLI prompt execution is triggered by default; commands shown are copy-only.
- All displayed strings pass through `escapeHtml()` or `sanitizeDisplayText()`.
- Diagnostics JSON is sanitized with `sanitizeSnippetRaw()` before display.
- `SECRET_SHOULD_NOT_APPEAR` sentinel guards all output paths.

## Files Changed

| File | Change |
|------|--------|
| `apps/desktop/src/progress.ts` | New — wizard progress model |
| `apps/desktop/src/main.ts` | Rewritten — all modules 1-6 |
| `apps/desktop/src/styles.css` | Extended — new component CSS |
| `apps/desktop/package.json` | Added `check` script |

## Verification Commands

```bash
cd apps/desktop
npm run check        # tsc --noEmit && vite build
```

## Next Phase

Phase 1.19 — Desktop Interaction Smoke + Provider Setup UX.
