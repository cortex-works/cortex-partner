# Cortex Partner v0.1.0-alpha.3 Release Notes

## Summary

Cortex Partner `v0.1.0-alpha.3` is the published GitHub pre-release for the current local alpha milestone.

The exact published release text lives in `docs/github-release-v0.1.0-alpha.3.md`. This root file stays as the current release-notes entry point while the repository continues in normal development mode.

## Release Snapshot

- GitHub pre-release: published
- Tag: `v0.1.0-alpha.3`
- Tagged commit SHA: `04362ba553f18f1e6b0c092476ba85b55c554a4c`
- Strict release proof: `21` passed, `0` failed, `0` skipped
- Post-release verifier: `status=pass`

## What This Release Delivers

- Local dashboard with safe demo-first behavior and no browser `Execute Real` control
- Read-only MCP and partner tool flows with compact bounded outputs
- Snapshot store status, list, and read flows backed by local SQLite
- Code-review bundle packaging for changed-files review in normal mode
- Provider routing and recommendation logic with explicit env-gated real execution

## Current Artifacts

- Source archive: `cortex-partner-v0.1.0-alpha.3-source.zip`
- Review artifact: `cortex-partner-phase1.70-review-artifacts.zip`
- Release execution review bundle: `cortex-partner-code-review-04362ba.zip`

## Known Limitations

- Write tools remain disabled
- Browser `Execute Real` remains unavailable
- Snapshot storage remains local SQLite only
- Live provider workflows remain explicit and env-gated
- Token usage remains heuristic when provider telemetry is unavailable

## Next Planning Docs

- `docs/beta-readiness-roadmap.md` tracks the beta blockers and next batches
- `docs/alpha-known-limitations.md` tracks the active post-release limitation set
- `docs/github-release-draft-v0.1.0-alpha-next.md` is the template for the next release notes cycle
