# Roadmap Final Hardening Notes

Working baseline: `bc3561c9e128eb5e77f560da514f373355ef6122`.

## Current Readiness

- Normal verification passes with `./scripts/normal-verify.sh --fast --serial-rust`.
- Web typechecking passes with `npm run typecheck` in `apps/web`.
- Dashboard partner planner, compact snapshot store, MCP resource reads, compact workflow proofs, and normal-mode review bundle policy are the near-release focus for this batch.
- Normal-mode packaging should produce only the changed-files code-review bundle.

## Remaining Gaps To Close

- Add a meta-audit that proves proof scripts check real assertions instead of false-positive pass strings.
- Re-audit dashboard async panels for loading, success, error, empty, read-only, and redaction behavior.
- Reconcile snapshot CLI, dashboard APIs, and MCP resource semantics around `read_mode`, `resource_mode`, `snapshot_uri`, `live_uri`, `compact_json_bytes`, and safe errors.
- Keep token-reduction documentation honest: local proofs use estimates unless provider usage is explicitly reported.
- Consolidate near-release documentation so normal operators do not need chat history.

## Non-Goals For Normal Mode

- Do not add write tools.
- Do not add dashboard Execute Real.
- Do not run live providers unless explicitly env-gated and requested.
- Do not create full source archives.
- Do not create screenshot or log review artifacts.
- Do not run strict release proof.
- Do not touch release tags or publish GitHub releases.
- Do not weaken snapshot-read `read_mode=snapshot`, prune confirmation, or MCP resource safety.
