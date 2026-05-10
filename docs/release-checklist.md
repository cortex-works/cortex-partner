# v0.1 Local Alpha Release Checklist

## Before Release

Normal work should stop before this checklist and use `./scripts/normal-verify.sh` plus `./scripts/package-code-review-bundle.sh` instead of giant chained commands, release archives, or strict release proof.

Normal-mode replacements:

- `./scripts/normal-verify.sh`
- `./scripts/normal-verify.sh --fast`
- `./scripts/normal-verify.sh --clippy --full-rust --serial-rust`
- `./scripts/package-code-review-bundle.sh`

Standalone normal-mode proof pattern:

- `cargo build --bin cortex`
- `CORTEX_BIN=target/debug/cortex ./scripts/partner-command-surface-proof.sh`
- `CORTEX_BIN=target/debug/cortex ./scripts/partner-context-budget-proof.sh`
- `CORTEX_BIN=target/debug/cortex ./scripts/token-optimization-proof.sh`

Each normal-verify step has its own timeout and log file, and proof steps reuse `CORTEX_BIN=target/debug/cortex` when available. Strict release proof and release archives remain release-mode only.

- [ ] Export `CORTEX_RELEASE_MODE=true`

- [ ] Run `./scripts/v0.1-release-check.sh`
- [ ] Run `./scripts/local-alpha-doctor.sh`
- [ ] Run `cortex provider free-doctor` with keys sourced
- [ ] Verify `.env` is not tracked: `git ls-files .env` returns empty
- [ ] Verify archive is clean: no `.DS_Store`, no `target/`, no `node_modules/`, no `.env`
- [ ] Read `RELEASE_NOTES.md` for accuracy

## Rotate Keys If Exposed

If API keys were ever accidentally shared in screenshots, chat logs, or git history:
- [ ] Rotate `GROQ_API_KEY` at https://console.groq.com
- [ ] Rotate `GEMINI_API_KEY` at https://aistudio.google.com/apikey
- [ ] Rotate `CEREBRAS_API_KEY` at https://cerebras.ai
- [ ] Rotate `OPENROUTER_API_KEY` at https://openrouter.ai

## Create Release

```bash
# Tag the release
git tag -a v0.1.0-alpha.2 -m "Cortex Partner v0.1.0-alpha.2 local alpha"

# Push tag
git push origin v0.1.0-alpha.2

# Create source archive
git archive --format=zip --output cortex-partner-v0.1.0-alpha.2-source.zip HEAD
```

## GitHub Release (Manual, Optional)

1. Go to https://github.com/cortex-works/cortex-partner/releases
2. Click "Draft a new release"
3. Tag: `v0.1.0-alpha.2`
4. Check "Set as pre-release"
5. Title: "v0.1.0-alpha.2 — Local Alpha Packaging Refresh"
6. Paste `RELEASE_NOTES.md` content
7. Attach `cortex-partner-v0.1.0-alpha.2-source.zip`
8. Do NOT attach `.env`

## Post-Release
- [ ] Announce to interested users
- [ ] Wait for manual dogfood feedback
- [ ] Triage issues without rushing v0.2
