cortex-partner

cortex-partner is a Rust-first MCP sidecar for coding assistants. It sits between a frontier coding agent (e.g. Claude Code, Cline, Roo Code) and a pool of cheaper or local LLM workers. The system owns routing, quota policy, durable SQLite memory, compact result handling, and minimal MCP tools while keeping models replaceable behind adapters.

Status: Cortex Partner `v0.1.0-alpha.3` is published as a GitHub pre-release. The repository is back in normal development mode, the dashboard remains safe and mock-first, CLI real-provider execution remains env-gated, and beta follow-up work is tracked in [Beta Readiness Roadmap](docs/beta-readiness-roadmap.md). Beta Batch A through Beta Batch N closed the dry-run write-safety, sandbox-preview, disabled-executor, approval-audit-recovery, limited-executor preflight, fixture executor, repo-executor gate, disabled Execute Real UX, approval/signing readiness, recovery snapshot/restore modeling, production audit ledger modeling, patch application design groundwork, and the final write-readiness decision packet without enabling repository mutation: see [docs/write-tool-safety-model.md](docs/write-tool-safety-model.md), [docs/write-readiness-decision-packet.md](docs/write-readiness-decision-packet.md), [docs/beta-batch-a-write-safety-closure.md](docs/beta-batch-a-write-safety-closure.md), [docs/beta-batch-b-write-planning-closure.md](docs/beta-batch-b-write-planning-closure.md), [docs/beta-batch-c-sandbox-preview-closure.md](docs/beta-batch-c-sandbox-preview-closure.md), [docs/beta-batch-d-disabled-executor-closure.md](docs/beta-batch-d-disabled-executor-closure.md), [docs/beta-batch-e-approval-audit-recovery-closure.md](docs/beta-batch-e-approval-audit-recovery-closure.md), [docs/beta-batch-f-limited-executor-preflight-closure.md](docs/beta-batch-f-limited-executor-preflight-closure.md), [docs/beta-batch-g-fixture-executor-closure.md](docs/beta-batch-g-fixture-executor-closure.md), [docs/beta-batch-h-repo-executor-gate-closure.md](docs/beta-batch-h-repo-executor-gate-closure.md), [docs/beta-batch-i-execute-real-ux-closure.md](docs/beta-batch-i-execute-real-ux-closure.md), [docs/beta-batch-j-approval-signing-closure.md](docs/beta-batch-j-approval-signing-closure.md), [docs/beta-batch-k-recovery-model-closure.md](docs/beta-batch-k-recovery-model-closure.md), [docs/beta-batch-l-production-audit-closure.md](docs/beta-batch-l-production-audit-closure.md), [docs/beta-batch-m-patch-application-closure.md](docs/beta-batch-m-patch-application-closure.md), and [docs/beta-batch-n-write-readiness-closure.md](docs/beta-batch-n-write-readiness-closure.md). Beta Batches O through S then refreshed the standalone readiness architecture and restored the full normal-mode Rust matrix so `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test --all` are green while `write_readiness_status=not_ready`, `execute_real_allowed=false`, and metadata-only MCP write boundaries remain unchanged: see [docs/beta-batch-q-explicit-enablement-closure.md](docs/beta-batch-q-explicit-enablement-closure.md), [docs/beta-batch-r-write-readiness-architecture-closure.md](docs/beta-batch-r-write-readiness-architecture-closure.md), and [docs/beta-batch-s-full-rust-matrix-closure.md](docs/beta-batch-s-full-rust-matrix-closure.md). See [Published Alpha.3 Release Notes](docs/github-release-v0.1.0-alpha.3.md), [Release Candidate Readiness](docs/release-candidate-readiness.md), [Alpha Known Limitations](docs/alpha-known-limitations.md), [Future Release Draft](docs/github-release-draft-v0.1.0-alpha-next.md), `docs/phase1.70-live-provider-bugfix-closure.md`, `docs/provider-live-parity.md`, `docs/release-candidate-report.md`, and `docs/release-readiness-report.md`.

Beta Batch T freezes the final write-readiness decision across CLI, MCP, dashboard, proof-health, and docs with `write_readiness_freeze_status=frozen`, `write_readiness_final_decision_required=true`, `mcp_write_readiness_freeze_status=metadata_only`, `mcp_write_readiness_freeze_write_tools=false`, `execute_real_allowed=false`, and `enablement_allowed=false`: see [docs/beta-batch-t-write-readiness-freeze-closure.md](docs/beta-batch-t-write-readiness-freeze-closure.md).

Beta Batch U adds `cortex tools architecture-next --json`, MCP `cortex.architecture_next_status`, dashboard visibility, proof-health coverage, and docs alignment so normal-mode architecture work can continue automatically for docs-only, schema-only, metadata-only MCP, dashboard visibility, proof-only, and local fixture-only slices while release, tag, live-provider, and production-write actions remain blocked: see [docs/beta-batch-u-architecture-next-closure.md](docs/beta-batch-u-architecture-next-closure.md).

## Supported Providers

| Provider | Kind | Status |
|---|---|---|
| Ollama (Local) | Local | `qwen3.5:4b` is the primary local model and passed the live native-tool proof |
| Groq | Free Cloud | `llama-3.3-70b-versatile` is the healthy cloud fallback and passed the live native-tool proof |
| Google Gemini | Free Cloud | `gemini-2.5-flash-lite` is currently rate-limited in live proof; `gemini-2.0-flash-lite` is `unsupported_tools` |
| Cerebras | Free Cloud | `gpt-oss-120b` is currently `model_not_found` in live proof |
| OpenRouter | Free Cloud | named free model is currently `model_not_found`; `openrouter/free` remains unstable and demoted |

## Quick Start

```bash
# Configure local env
cp .env.example .env

# Build
cargo build --release

# Start dashboard
./target/release/cortex dashboard serve --host 127.0.0.1 --port 8787

# Check providers
./target/release/cortex provider free-doctor

# Run real execution (requires env gates)
export CORTEX_ENABLE_REAL_PROVIDERS=true
export CORTEX_ENABLE_REAL_EXECUTION=true
./target/release/cortex exec real --text "Say OK" --provider ollama --model qwen3.5:4b
```

## Architecture

```
cortex-core/      — Domain types, registry, limits, routing, contracts
cortex-storage/   — SQLite WAL persistence
cortex-adapters/  — ModelAdapter trait + OpenAI, Ollama, Gemini, Mock adapters
cortex-cli/       — CLI and dashboard API
cortex-mcp/       — MCP JSON-RPC stdio server
apps/web/         — Browser dashboard (Vite + TypeScript)
```

## Development Modes

### Normal Development Mode

Default mode for everyday work.

```bash
# default hang-proof normal verification
./scripts/normal-verify.sh

# faster targeted normal verification
./scripts/normal-verify.sh --fast

# current proof health summary across fast checks
./scripts/proof-health-summary.sh --json

# dry-run write planning proofs
CORTEX_BIN=target/debug/cortex ./scripts/write-plan-dry-run-proof.sh
CORTEX_BIN=target/debug/cortex ./scripts/write-executor-decision-proof.sh
CORTEX_BIN=target/debug/cortex ./scripts/write-fixture-apply-proof.sh
CORTEX_BIN=target/debug/cortex ./scripts/write-fixture-rollback-proof.sh
CORTEX_BIN=target/debug/cortex ./scripts/write-production-guard-proof.sh
CORTEX_BIN=target/debug/cortex ./scripts/write-sandbox-preview-proof.sh
CORTEX_BIN=target/debug/cortex ./scripts/write-rollback-preview-proof.sh
CORTEX_BIN=target/debug/cortex ./scripts/write-approval-model-proof.sh
CORTEX_BIN=target/debug/cortex ./scripts/write-approval-issue-proof.sh
CORTEX_BIN=target/debug/cortex ./scripts/write-plan-audit-proof.sh
CORTEX_BIN=target/debug/cortex ./scripts/write-audit-ledger-proof.sh
CORTEX_BIN=target/debug/cortex ./scripts/write-approval-issuer-proof.sh
CORTEX_BIN=target/debug/cortex ./scripts/write-audit-ledger-persistence-proof.sh
CORTEX_BIN=target/debug/cortex ./scripts/write-recovery-packet-proof.sh
CORTEX_BIN=target/debug/cortex ./scripts/write-limited-executor-chain-proof.sh
CORTEX_BIN=target/debug/cortex ./scripts/write-preflight-proof.sh
CORTEX_BIN=target/debug/cortex ./scripts/write-confirmation-proof.sh
CORTEX_BIN=target/debug/cortex ./scripts/write-recovery-drill-proof.sh
CORTEX_BIN=target/debug/cortex ./scripts/mcp-write-plan-proof.sh
CORTEX_BIN=target/debug/cortex ./scripts/mcp-write-executor-boundary-proof.sh
CORTEX_BIN=target/debug/cortex ./scripts/mcp-limited-executor-boundary-proof.sh
CORTEX_BIN=target/debug/cortex ./scripts/mcp-write-safety-metadata-proof.sh
CORTEX_BIN=target/debug/cortex ./scripts/mcp-write-preflight-metadata-proof.sh

# include clippy, the heavier full Rust suite, and serial tests when needed
./scripts/normal-verify.sh --clippy --full-rust --serial-rust

# default deliverable for review
./scripts/package-code-review-bundle.sh
```

- Default deliverable for normal work is `cortex-partner-code-review-<sha>.zip`, not a full source archive.
- Do not use giant chained normal-verification commands with one redirected log; use `./scripts/normal-verify.sh` so every step has visible progress, a timeout, and its own log file.
- For raw heavy commands such as `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --all`, `./scripts/proof-health-summary.sh --full`, or `npm test`, use `./scripts/safe-run.sh` one step at a time or `./scripts/rust-matrix-safe.sh` for the Rust matrix.
- `./scripts/normal-verify.sh` stays targeted by default and does not run strict release proof, release packaging, live providers, or `cargo test --all` unless you ask for `--full-rust`.
- If Rust test flake isolation is needed, use `./scripts/normal-verify.sh --full-rust --serial-rust` or set `./scripts/normal-verify.sh --rust-test-threads N`.
- Proof steps reuse `CORTEX_BIN=target/debug/cortex` when available so normal mode does not repeatedly invoke `cargo run --bin cortex`.
- Normal-mode architecture batches may continue automatically for docs-only, schema-only, metadata-only MCP, dashboard visibility, proof-only, and local fixture-only work; release, tag, live-provider, and production-write enablement still require explicit approval.
- Normal work should avoid strict proof, screenshots, full review artifacts, source archives, tag checks, and live provider dogfood unless they are explicitly requested.
- `./scripts/live-provider-rc-checklist.sh` is safe-by-default and returns `skipped` unless all live-provider env gates are true and `--run-live` is passed.
- Normal-work blockers should stay limited to secret exposure, data-loss risk, broken builds, or failing targeted validation.

### Dry-Run Write Planning

Beta Batch T freezes that final decision across CLI, MCP, dashboard, proof-health, and docs with `write_readiness_freeze_status=frozen`, `write_readiness_final_decision_required=true`, `write_readiness_stop_option_present=true`, `write_readiness_future_enablement_option_present=true`, `mcp_write_readiness_freeze_status=metadata_only`, `mcp_write_readiness_freeze_write_tools=false`, and the only remaining human options `stop` or `proceed_to_future_enablement_design`.

Write tools remain disabled for repository paths. Beta Batch A established the planning-only baseline, Beta Batch B added bounded diff previews, rollback manifests, approval previews, and audit summaries, Beta Batch C hardened that baseline with shared secret scanning, stricter path policy, temp-dir-only sandbox and rollback previews, preview-only approval issue and audit ledger previews, MCP visibility flags, and dashboard disabled-execution labels, Beta Batch D proved the limited executor boundary through decision previews, fixture-only apply and rollback proofs, and a permanent production guard, Beta Batch E added a fixture-only approval issuer, a persistent preview and fixture audit ledger, fixture-only recovery packets, read-only MCP safety metadata visibility, readiness-only dashboard labels, and proof-health integration, Beta Batch F added limited-executor preflight previews, staged confirmation previews, a fixture-only recovery drill proof, preview-only MCP preflight metadata, and disabled `Execute Real` dashboard status, Beta Batch G added the limited local executor for explicit temp fixture roots only plus fixture-only rollback and production-guard visibility, Beta Batch H added the repo-root executor design gate with modeled repo-root status, preflight, approval, and recovery requirements, a disabled repo-root attempt proof, metadata-only MCP repo-executor status or preview tools, dashboard design-gated labels, and proof-health reporting for `repo_executor_design_status=ready`, `repo_executor_preflight_status=blocked_by_design`, `repo_executor_approval_status=modeled`, `repo_executor_recovery_status=required_not_enabled`, `repo_root_execution_enabled=false`, and `repo_root_mutation_allowed=false`, Beta Batch I added disabled or inert Execute Real UX visibility, a draft-only operator approval ceremony model, a metadata-only MCP Execute Real status tool, and proof-health reporting for `execute_real_status=disabled`, `operator_approval_ceremony_status=draft_only`, and `mcp_execute_real_metadata_only=true`, Beta Batch J added an approval issuer modeled but draft-only, production token issuance unavailable, a signing policy modeled but not configured, no key material, no signature, a validation chain blocked by design, metadata-only MCP approval/signing status tools, and proof-health reporting for `approval_issuer_status=draft_only`, `production_token_issuance_available=false`, `signing_policy_status=modeled_not_configured`, `approval_validation_status=blocked_by_design`, and `mcp_approval_signing_metadata_only=true`, Beta Batch K added recovery snapshot status modeled but not enabled, snapshot capture unavailable, restore unavailable, repo-root snapshot capture disallowed, a restore validation chain blocked by design, metadata-only MCP recovery status tools, and proof-health reporting for `recovery_snapshot_status=modeled_not_enabled`, `snapshot_capture_available=false`, `restore_available=false`, `repo_root_snapshot_allowed=false`, `recovery_restore_validation_status=blocked_by_design`, and `mcp_recovery_metadata_only=true`, Beta Batch L added a modeled-but-disabled production audit ledger, production audit writes unavailable, explicit tamper-evidence, append-only, and external-export requirements, a metadata-only MCP production audit status tool, and proof-health reporting for `production_audit_ledger_status=modeled_not_enabled`, `production_audit_write_available=false`, and `mcp_production_audit_metadata_only=true`, Beta Batch M added a design-only patch application model, patch apply unavailable, no patch applied, supported `unified_diff` and `structured_file_ops` formats, required validation checks, a metadata-only MCP patch application status tool, and proof-health reporting for `patch_application_status=design_only`, `apply_available=false`, `no_patch_applied=true`, and `mcp_patch_application_metadata_only=true`, and Beta Batch N adds the final write-readiness decision packet plus `cortex.write_readiness_decision`, `write_readiness_status=not_ready`, `enablement_allowed=false`, and the initial human-decision packet before the later freeze state is applied. Beta Batches O, P, Q, and R then refresh that final boundary into standalone signing-policy, validation-chain, explicit-enablement, and final readiness architecture surfaces while keeping `write_readiness_status=not_ready`, `enablement_allowed=false`, `explicit_enablement_status=missing`, `execute_real_allowed=false`, and `repo_root_execution_allowed=false`. All major write-related surfaces now exist only as metadata or status views. No production enablement exists. Execute Real remains disabled. Fixture execution remains the only mutation-capable proof path; no repo-root writes are possible.

Batch U adds the architecture-next layer with `architecture_next_status=ready_for_continuous_architecture_work`, `continuous_architecture_work_allowed=true`, `irreversible_actions_blocked=true`, `release_actions_blocked=true`, `live_provider_actions_blocked=true`, and `production_write_actions_blocked=true`. That layer explicitly allows continuous normal-mode docs/schema/metadata-only MCP/dashboard/proof/local-fixture work while keeping release, tag, live-provider, and repo-root write enablement blocked.

```bash
# CLI dry-run write plan preview
cortex tools write-plan --path README.md --kind replace --summary "example dry run" --proposed-text "updated README content" --max-preview-lines 12 --json

# CLI write executor decision proof
CORTEX_BIN=target/debug/cortex ./scripts/write-executor-decision-proof.sh

# CLI fixture-only apply proof
CORTEX_BIN=target/debug/cortex ./scripts/write-fixture-apply-proof.sh

# CLI fixture-only rollback proof
CORTEX_BIN=target/debug/cortex ./scripts/write-fixture-rollback-proof.sh

# CLI production guard proof
CORTEX_BIN=target/debug/cortex ./scripts/write-production-guard-proof.sh

# CLI approval preview proof
CORTEX_BIN=target/debug/cortex ./scripts/write-approval-model-proof.sh

# CLI sandbox apply preview proof
CORTEX_BIN=target/debug/cortex ./scripts/write-sandbox-preview-proof.sh

# CLI rollback preview proof
CORTEX_BIN=target/debug/cortex ./scripts/write-rollback-preview-proof.sh

# CLI approval issue preview proof
CORTEX_BIN=target/debug/cortex ./scripts/write-approval-issue-proof.sh

# CLI audit proof
CORTEX_BIN=target/debug/cortex ./scripts/write-plan-audit-proof.sh

# CLI audit ledger preview proof
CORTEX_BIN=target/debug/cortex ./scripts/write-audit-ledger-proof.sh

# CLI approval issuer proof
CORTEX_BIN=target/debug/cortex ./scripts/write-approval-issuer-proof.sh

# CLI persistent audit ledger proof
CORTEX_BIN=target/debug/cortex ./scripts/write-audit-ledger-persistence-proof.sh

# CLI recovery packet proof
CORTEX_BIN=target/debug/cortex ./scripts/write-recovery-packet-proof.sh

# Integrated limited executor chain proof
CORTEX_BIN=target/debug/cortex ./scripts/write-limited-executor-chain-proof.sh

# CLI limited executor preflight proof
CORTEX_BIN=target/debug/cortex ./scripts/write-preflight-proof.sh

# CLI staged confirmation proof
CORTEX_BIN=target/debug/cortex ./scripts/write-confirmation-proof.sh

# CLI fixture-only recovery drill proof
CORTEX_BIN=target/debug/cortex ./scripts/write-recovery-drill-proof.sh

# CLI repo-root executor preflight proof
CORTEX_BIN=target/debug/cortex ./scripts/repo-executor-preflight-proof.sh

# CLI repo-root executor approval proof
CORTEX_BIN=target/debug/cortex ./scripts/repo-executor-approval-proof.sh

# CLI repo-root executor recovery requirements proof
CORTEX_BIN=target/debug/cortex ./scripts/repo-executor-recovery-plan-proof.sh

# CLI repo-root executor disabled proof
CORTEX_BIN=target/debug/cortex ./scripts/repo-executor-disabled-proof.sh

# CLI Execute Real status proof
CORTEX_BIN=target/debug/cortex ./scripts/execute-real-status-proof.sh

# CLI operator approval ceremony proof
CORTEX_BIN=target/debug/cortex ./scripts/operator-approval-ceremony-proof.sh

# CLI approval issuer status proof
CORTEX_BIN=target/debug/cortex ./scripts/approval-issuer-status-proof.sh

# CLI signing policy status proof
CORTEX_BIN=target/debug/cortex ./scripts/signing-policy-status-proof.sh

# CLI approval validation chain proof
CORTEX_BIN=target/debug/cortex ./scripts/approval-validation-chain-proof.sh

# CLI recovery snapshot status proof
CORTEX_BIN=target/debug/cortex ./scripts/recovery-snapshot-status-proof.sh

# CLI recovery restore validation proof
CORTEX_BIN=target/debug/cortex ./scripts/recovery-restore-validation-proof.sh

# CLI production audit ledger status proof
CORTEX_BIN=target/debug/cortex ./scripts/production-audit-ledger-status-proof.sh

# CLI patch application status proof
CORTEX_BIN=target/debug/cortex ./scripts/patch-application-status-proof.sh

# CLI write readiness architecture proof
CORTEX_BIN=target/debug/cortex ./scripts/write-readiness-architecture-proof.sh

# CLI write readiness freeze proof
CORTEX_BIN=target/debug/cortex ./scripts/write-readiness-freeze-proof.sh

# CLI architecture-next status
cortex tools architecture-next --json

# CLI architecture-next proof
CORTEX_BIN=target/debug/cortex ./scripts/architecture-next-proof.sh

# MCP architecture-next proof
CORTEX_BIN=target/debug/cortex ./scripts/mcp-architecture-next-proof.sh

# MCP dry-run write planner proof
CORTEX_BIN=target/debug/cortex ./scripts/mcp-write-plan-proof.sh

# MCP dry-run executor boundary proof
CORTEX_BIN=target/debug/cortex ./scripts/mcp-write-executor-boundary-proof.sh

# MCP limited executor status boundary proof
CORTEX_BIN=target/debug/cortex ./scripts/mcp-limited-executor-boundary-proof.sh

# MCP write safety metadata proof
CORTEX_BIN=target/debug/cortex ./scripts/mcp-write-safety-metadata-proof.sh

# MCP limited executor preflight metadata proof
CORTEX_BIN=target/debug/cortex ./scripts/mcp-write-preflight-metadata-proof.sh

# MCP repo-root executor metadata boundary proof
CORTEX_BIN=target/debug/cortex ./scripts/mcp-repo-executor-boundary-proof.sh

# MCP Execute Real metadata boundary proof
CORTEX_BIN=target/debug/cortex ./scripts/mcp-execute-real-boundary-proof.sh

# MCP approval/signing metadata boundary proof
CORTEX_BIN=target/debug/cortex ./scripts/mcp-approval-signing-boundary-proof.sh

# MCP recovery metadata boundary proof
CORTEX_BIN=target/debug/cortex ./scripts/mcp-recovery-boundary-proof.sh

# MCP write readiness freeze proof
CORTEX_BIN=target/debug/cortex ./scripts/mcp-write-readiness-freeze-proof.sh
```

- Policy anchor: `docs/write-tool-safety-model.md`
- Final readiness packet: `docs/write-readiness-decision-packet.md`
- Closure notes: `docs/beta-batch-a-write-safety-closure.md`, `docs/beta-batch-b-write-planning-closure.md`, `docs/beta-batch-c-sandbox-preview-closure.md`, `docs/beta-batch-d-disabled-executor-closure.md`, `docs/beta-batch-e-approval-audit-recovery-closure.md`, `docs/beta-batch-f-limited-executor-preflight-closure.md`, `docs/beta-batch-g-fixture-executor-closure.md`, `docs/beta-batch-h-repo-executor-gate-closure.md`, `docs/beta-batch-i-execute-real-ux-closure.md`, `docs/beta-batch-j-approval-signing-closure.md`, `docs/beta-batch-k-recovery-model-closure.md`, `docs/beta-batch-l-production-audit-closure.md`, `docs/beta-batch-m-patch-application-closure.md`, `docs/beta-batch-n-write-readiness-closure.md`, `docs/beta-batch-o-signing-policy-closure.md`, `docs/beta-batch-p-validation-chain-closure.md`, `docs/beta-batch-q-explicit-enablement-closure.md`, `docs/beta-batch-r-write-readiness-architecture-closure.md`, `docs/beta-batch-s-full-rust-matrix-closure.md`, and `docs/beta-batch-t-write-readiness-freeze-closure.md`
- Dashboard proof card now shows the final frozen boundary with `Write readiness: not ready`, `Repo-root execution: disabled`, `Enablement allowed: no`, `MCP write tools: none`, and `Final decision required: stop or future enablement design`; it links `docs/write-readiness-decision-packet.md`, `./scripts/write-readiness-freeze-proof.sh`, and `./scripts/mcp-write-readiness-freeze-proof.sh` alongside the normal-mode proof commands. Execute Real remains disabled, no production token issuance exists, no signature exists, the validation chain remains blocked by design, explicit enablement remains missing, recovery snapshot capture and restore remain unavailable, production audit writes remain unavailable, patch application remains design-only, all major write models remain metadata or status only, no production enablement exists, and no repo-root writes are possible.

### Release Mode

Release packaging is explicit.

Run the approval gate sanity check before any release-mode action:

```bash
./scripts/release-mode-approval-check.sh --json | python3 -m json.tool
```

Required approval envs are explicit and all must be `true` before any release-mode action is authorized:

```bash
export CORTEX_RELEASE_MODE_APPROVED=true
export CORTEX_STRICT_PROOF_APPROVED=true
export CORTEX_RELEASE_ARTIFACTS_APPROVED=true
export CORTEX_TAG_APPROVED=true
export CORTEX_PUBLISH_APPROVED=true
```

```bash
export CORTEX_RELEASE_MODE=true

# full release proof and release artifacts
PHASE_NAME=phase1.70 CORTEX_FINAL_RELEASE_STRICT=true RUST_TEST_THREADS=1 ./scripts/final-release-proof.sh
PHASE_NAME=phase1.70 ./scripts/package-review-artifacts.sh
git archive --format=zip --output cortex-partner-v0.1.0-alpha.3-source.zip HEAD
```

- Only produce full source archives and screenshot/log-backed review artifacts when release mode is explicitly requested.
- Release mode may include strict proof, screenshots, phase logs, tag checks, and optional env-gated live dogfood when a release task asks for them.
- `./scripts/release-mode-approval-check.sh` validates approval env gates only; it never runs strict proof, generates artifacts, tags, publishes, or calls providers.

## Compact Tool Results

Dynamic tools now return compact result envelopes for normal partner workflows and MCP calls. The envelope is summary-first and includes capped previews, counts, omitted counts, byte counts, token estimates, resource references, compact machine data, and safety flags (`read_only=true`, `secret_scanned=true`, `raw_output_stored=false`).

- `cortex tools dynamic-run <tool_id> --json-args '{}' --compact --json` prints the compact envelope.
- `cortex partner workflow --use-case repo_summary --mock-tools --compact --json` passes compact envelopes into the workflow planner instead of raw file/search output.
- MCP dynamic `tools/call` responses return concise summary text first, then a `resource_link` content item only when the referenced URI has a safe `resources/read` backing, then the machine-readable compact envelope.
- Large-context workflows should use compact tools; small tasks may skip tools in hybrid mode when extra context would cost more than it saves.
- File reads, search hits, git status/diff summaries, and provider health reports are capped and secret-scanned by default. Safe compact URIs can be read back through MCP `resources/read`; `.env`, traversal, and out-of-project paths remain denied. Write tools remain disabled.

## Compact Snapshot Storage

Compact tool results can be persisted as local snapshots in the cortex SQLite database for IDE workflows and offline reference. Snapshots are stored alongside execution history, not as raw full file/search outputs.

### Snapshot Retention Policy

By default, compact snapshots are retention-limited to 150 most-recent results. Configure the retention limit via environment variable:

```bash
export CORTEX_COMPACT_SNAPSHOT_RETENTION=200

# Query snapshot store status
cortex tools snapshot-status --json

# List recent compact snapshots (read-only)
cortex tools snapshot-list [--limit N] [--json]

# Read compact result for a specific snapshot (read-only)
cortex tools snapshot-read --id <invocation-id> [--json]

# Prune snapshots (requires explicit confirmation to prevent accidental deletion)
cortex tools snapshot-prune --confirm prune-compact-snapshots
```

### Snapshot Commands

- `cortex tools snapshot-status [--json]` — Report total snapshots, retention limit, and byte counts (source, response, compact JSON).
- `cortex tools snapshot-list [--limit N] [--json]` — List recent compact snapshots. Default limit 20, max 100. Returns id, tool_id, created_at, resource_mode, byte counts, and snapshot URI. Read-only.
- `cortex tools snapshot-read --id <invocation-id> [--json]` — Read the compact result JSON for a single snapshot by invocation id. Exits with code 1 if not found. **Read-only, serves persisted envelope** (`read_mode=snapshot`). Includes `read_stability_note` and `compact_json_bytes` to prove persisted, non-live reads.
- `cortex tools snapshot-prune --confirm prune-compact-snapshots` — **Requires explicit confirmation string.** Deletes old snapshots, keeping only the most recent N (default 150). Without `--confirm` or with an incorrect string, the command fails safely.

**Safety**: The `--confirm` flag has no default value. Running `cortex tools snapshot-prune` without the confirmation argument will fail. This prevents accidental pruning.

### Snapshot Read Modes

- **read_mode** (`snapshot`): Indicates that `snapshot-read` serves a persisted compact envelope from SQLite, not a recomputed live state. This is always `snapshot` for `cortex tools snapshot-read`.
- **resource_mode** (varies): Describes the semantics of the compact resource inside the envelope. Values: `snapshot` (capped at tool time), `live` (recomputed), `metadata_only` (structured not computed). The `resource_mode` is determined by the tool's output policy when the snapshot was created.

Example: A `snapshot-read` call with `read_mode=snapshot` and `resource_mode=snapshot` means both the envelope read and the inner resource use snapshot semantics. The `compact_json_bytes` field proves the envelope is persisted locally.

### Snapshot Metrics

`snapshot-status` reports three separate byte counts:
- **total_source_bytes** — Original byte size of inputs (files, search results, etc.).
- **total_response_bytes** — Byte size of tool response before compaction.
- **total_compact_json_bytes** — Byte size of final compact JSON envelope stored in SQLite.

Example text output:
```
Compact snapshots: 42
Retention limit: 150
Total source bytes: 524288
Total response bytes: 262144
Total compact JSON bytes: 98304
Oldest snapshot: 2026-05-10T12:34:56.789Z
Newest snapshot: 2026-05-10T15:23:45.123Z
Tip: prune with cortex tools snapshot-prune --confirm prune-compact-snapshots
```

### Proof Scripts

IDE dogfood and MCP proofs validate that snapshot reads are working safely:

```bash
# Compact MCP resource proof (all tool types)
CORTEX_BIN=target/debug/cortex ./scripts/mcp-resource-read-proof.sh

# Compact snapshot store proof (retention, pruning, byte metrics)
# Uses isolated temp database and small retention limit to test overflow behavior
CORTEX_BIN=target/debug/cortex ./scripts/compact-snapshot-store-proof.sh

# IDE MCP dogfood proof (context savings, safety checks, resource reads)
CORTEX_BIN=target/debug/cortex ./scripts/mcp-ide-dogfood-proof.sh --json

# Snapshot dashboard API proof (status, recent, security)
CORTEX_BIN=target/debug/cortex ./scripts/dashboard-snapshot-api-proof.sh
```

### Dashboard Snapshot Store API

The dashboard exposes read-only API endpoints for snapshot store operations. These endpoints are **local-only** and do not make live provider calls:

- **GET /api/tools/snapshots/status** — Returns snapshot store status summary: total count, retention limit, byte metrics, oldest/newest timestamps.
- **GET /api/tools/snapshots/recent?limit=N** — Returns array of recent snapshots (default 10, max 50). Each entry includes id, tool_id, created_at, byte counts, and read stability information.
- **GET /api/tools/snapshots/read?id=<invocation-id>** — Returns a single snapshot by id, including compact JSON result. Returns 404 if not found.

**Characteristics:**
- All endpoints return JSON.
- No raw full outputs; JSON is bounded and safe for browser display.
- No API keys or environment variables exposed.
- No provider calls or live recomputation.
- All data read from local SQLite persistent storage.
- Suitable for dashboard browser integration and local tooling.

Example browser JavaScript:
```typescript
// Fetch snapshot status
const status = await fetch('/api/tools/snapshots/status').then(r => r.json());
console.log(`${status.total_snapshots} snapshots, ${status.total_compact_json_bytes} bytes`);

// Fetch recent snapshots
const recent = await fetch('/api/tools/snapshots/recent?limit=5').then(r => r.json());
for (const snap of recent.snapshots) {
  console.log(`${snap.tool_id} at ${snap.created_at}`);
}

// Fetch single snapshot
const single = await fetch(`/api/tools/snapshots/read?id=${encodeURIComponent(id)}`).then(r => r.json());
console.log(single.compact_result);
```

**Browser Snapshot Store Card:**
The dashboard Compact Snapshot Store card renders status and recent snapshots from independent API fetches. If status fails, the recent list still renders (and vice versa). The CLI command grid is always visible regardless of API state. No browser prune endpoint exists; pruning remains CLI-confirmed only.

**Proof Script (`dashboard-snapshot-api-proof.sh`):**
The proof script starts a local dashboard server on a temporary port and database, then makes real HTTP requests to all three snapshot endpoints. It asserts JSON structure, safe error responses, no secret leakage, and correct limit-cap behavior. CLI snapshot commands are checked as supporting checks.

### Snapshot Size Safety Policy

Compact snapshots enforce size bounds based on resource kind:

- **Large source bounded** (file_preview, search_hits, directory_listing): If source ≥ 1024 bytes, response must not exceed source bytes. This prevents inflation of compact results.
- **Metadata allowed** (git_status, git_diff_summary, provider_health): No strict bounds, as metadata is inherently small.
- **Response validation**: All snapshots must have response_byte_count > 0 (non-empty).

The `mcp-ide-dogfood-proof.sh` script validates this policy and reports `snapshot_size_policy` as "large_source_bounded", "metadata_allowed", or "mixed".

### Snapshot Policy Enforcement

Snapshot size policy is validated by **two** independent proofs:

1. **mcp-resource-read-proof.sh**: Validates policy for each resource/read call deterministically using named payload variables (`FILE_READ_OUT`, `SEARCH_READ_OUT`). Parse failures are hard errors — no silent skip on malformed JSON. Enforces:
  - `resource_mode == "snapshot"` for snapshot URIs
  - `response_byte_count > 0` (non-empty)
  - `source_byte_count >= 0`
  - Large source bounded when source ≥ 1024 bytes
  - Fails if any snapshot has `snapshot_size_policy == "unknown"`
  - Output: `snapshot_size_policy_checked: PASS`

2. **mcp-ide-dogfood-proof.sh**: Validates policy across all tool calls. Enforces:
  - Same resource_mode, byte count, and size policy checks
  - Collects policy types from all snapshots
  - Reports `snapshot_size_policy` as one of: "large_source_bounded", "metadata_allowed", "mixed"
  - **Rejects** if `snapshot_size_policy == "unknown"`
  - Outputs `snapshot_policy_failures: []` when all checks pass
  - JSON summary: `snapshot_size_policy_checked: true`, `snapshot_safety_passed: true`

3. **compact-snapshot-store-proof.sh**: Validates tool IDs and retention:
  - Verifies required tool IDs exist in catalog before use
  - Changed `provider.health.check` → `cortex.provider.health` (correct ID)
  - Tests confirmation requirement and prune count
  - Validates all three byte count fields (source, response, compact JSON)
  - Asserts `Snapshot prune requires explicit confirmation.` on rejection
  - Asserts `Pruned compact snapshots:` and `Remaining compact snapshots:` on success
  - Output: 39 assertions, all PASS when policy enforced

### Storage Model

- Snapshots are stored in local SQLite (`~/.cortex/cortex.db` by default).
- Snapshots are compact envelopes, not raw full file contents or outputs.
- Snapshot URIs are in the form `cortex://compact/tool-result/<invocation-id>`.
- Snapshots are read-only and cannot be written via MCP tools.
- Pruning is automatic after each snapshot insertion and respects the retention limit.
- `.env`, traversal, and sensitive paths are denied at the tool level and never appear in snapshots.
- Snapshots include byte counts, safety flags, and resource stability notes but omit raw output.

### MCP Resource Templates

The MCP server exposes `resources/templates/list` with four URI templates:

| URI Template | Description |
|---|---|
| `cortex://compact/tool-result/{invocation_id}` | Read compact snapshot result by invocation ID |
| `cortex://project/file-preview/{path}` | Safe capped file preview |
| `cortex://project/dir-list/{path}` | Safe capped directory listing |
| `cortex://project/search/{query}` | Safe capped text search |

All templates are read-only and bounded. No raw full outputs, no secrets.
Template discovery is method-based via `resources/templates/list`; initialize remains capability-minimal and does not advertise a top-level `resourceTemplates` capability field.

## Coding Sidecar Workflows

Cortex Partner now exposes a deterministic coding-sidecar layer for IDEs and agents that need to reduce context before model calls. It classifies tasks into ten read-only workflows, chooses safe dynamic tools, builds a budgeted context pack, and routes the final prompt through AUTO/HYBRID provider selection.

```bash
cargo run --bin cortex -- partner plan --text "summarize this repo and current git status" --json
cargo run --bin cortex -- partner plan --workflow diff_triage --json
cargo run --bin cortex -- partner budget --workflow repo_summary --json
cargo run --bin cortex -- partner budget --workflow diff_triage --max-input-tokens 2000 --json
cargo run --bin cortex -- partner route --workflow repo_summary --json
cargo run --bin cortex -- partner workflow --all --mock-tools --json
```

Supported workflows: `repo_summary`, `diff_triage`, `bug_investigation_readonly`, `failing_test_triage`, `code_search_and_explain`, `provider_health_report`, `release_readiness_check`, `docs_consistency_check`, `dependency_surface_review`, and `mcp_tool_audit`.

Planner JSON includes `workflow_id`, `task_classification`, `mode`, selected/skipped tools, provider/model recommendation, context budget, estimated input tokens, expected savings, safety notes, reason, and next actions. Budget JSON includes a `compact_context_pack` and `budget_decision`; workflow JSON includes context item counts, omitted item counts, raw context avoided tokens, compact context tokens, final prompt estimate, savings estimate percent, and `workflow_ready_for_model`.

The browser dashboard now exposes the same planner, budget, and route surfaces in a read-only `Partner Planner Readiness` panel. It lets you switch between all 10 workflows, review omitted items and fallback chains, refresh the data without live provider calls or real task execution, progressively update the plan, budget, and route cards as each endpoint settles, show workflow preset help text, use `Copy Compact Summary` to copy a short local summary without triggering execution, and show a `Planner Proof Status` card with the normal-mode proof commands and safety labels for planner review readiness.

MCP dynamic tools now advertise compact `outputSchema` metadata and return `structuredContent` equal to `compact_result`, while preserving summary-first `content`, MCP-spec-friendly `resource_link` content items, and `resource_links` compatibility fields. Safe compact resource refs for file previews, directory listings, search hits, git summaries, and provider health are backed by `resources/read` and remain capped/redacted on readback.

## Proof and Artifacts

```bash
# default review artifact for normal work
./scripts/package-code-review-bundle.sh

# hang-proof normal verification harness
./scripts/normal-verify.sh
./scripts/normal-verify.sh --fast --serial-rust
./scripts/normal-verify.sh --clippy --full-rust --serial-rust

# standalone proof scripts using the prebuilt cortex binary
cargo build --bin cortex
CORTEX_BIN=target/debug/cortex ./scripts/partner-command-surface-proof.sh
CORTEX_BIN=target/debug/cortex ./scripts/partner-context-budget-proof.sh
CORTEX_BIN=target/debug/cortex ./scripts/dashboard-partner-api-proof.sh
CORTEX_BIN=target/debug/cortex ./scripts/mcp-resource-read-proof.sh
CORTEX_BIN=target/debug/cortex ./scripts/token-optimization-proof.sh

# optional normal-mode browser proof for the planner panel; mocked endpoints, copy check, cross-platform artifact guard, no screenshots/videos/traces/release artifacts on pass
./scripts/dashboard-planner-browser-proof.sh

# cheap self-test for the browser proof artifact guard helpers
./scripts/dashboard-planner-browser-proof.sh --self-test

# cheap completeness check for bundle coverage
./scripts/package-code-review-bundle.sh --self-test

# cross-platform timeout helper used by normal-verify
python3 scripts/run-with-timeout.py --self-test

# normal-mode command surface proof
./scripts/partner-command-surface-proof.sh

# normal-mode compact workflow and token proofs
./scripts/partner-context-budget-proof.sh
./scripts/token-optimization-proof.sh

# strict proof runs clippy, safe workflow dogfood, provider loop matrix checks,
# fresh log generation, fresh screenshots, and review artifact packaging
export CORTEX_RELEASE_MODE=true
PHASE_NAME=phase1.70 CORTEX_FINAL_RELEASE_STRICT=true RUST_TEST_THREADS=1 ./scripts/final-release-proof.sh

# regenerate the phase dogfood log bundle from current HEAD (release mode only)
PHASE_NAME=phase1.70 ./scripts/generate-phase-dogfood-logs.sh

# regenerate fresh manifest-backed screenshots (release mode only)
CORTEX_ENABLE_UI_SCREENSHOT_OVERVIEW=true ./scripts/ui-screenshot-overview.sh

# package the phase1.70 review artifact (release mode only)
PHASE_NAME=phase1.70 ./scripts/package-review-artifacts.sh

# create the clean source archive from HEAD (release mode only)
git archive --format=zip --output cortex-partner-v0.1.0-alpha.3-source.zip HEAD

# optional live dogfood (env-gated)
CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD=true \
CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD=true \
CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF=true \
CORTEX_ENABLE_REAL_PROVIDERS=true \
CORTEX_ENABLE_REAL_EXECUTION=true \
./scripts/live-provider-dogfood.sh --json

CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD=true \
CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD=true \
CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF=true \
CORTEX_ENABLE_REAL_PROVIDERS=true \
CORTEX_ENABLE_REAL_EXECUTION=true \
./scripts/live-partner-workflow-dogfood.sh --json

CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD=true \
CORTEX_ENABLE_LIVE_PARTNER_DOGFOOD=true \
CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF=true \
CORTEX_ENABLE_REAL_PROVIDERS=true \
CORTEX_ENABLE_REAL_EXECUTION=true \
./scripts/native-loop-live-proof.sh --json
```

- Default code-review artifact: `cortex-partner-code-review-<sha>.zip`
- Changed text files above `120000` bytes are patch-only by default in the code-review bundle; their redacted patch hunks stay included under `git_truth/large_file_patches/` so review coverage stays complete.
- Allowlisted changed text files may still be copied in full when they stay at or below the `250KB` hard cap; larger files remain patch-only.
- `./scripts/package-code-review-bundle.sh` now prints head/base refs, changed-path counts, full vs patch-only counts, `full_file_max_bytes`, zip size, and the largest copied vs patch-only files, and writes the same bundle summary into `REVIEW_MANIFEST.md`.
- Patch-only files remain review-covered through `git_truth/large_file_patches/` and are called out directly in the manifest bundle summary.
- `./scripts/normal-verify.sh` writes one log per step under `logs/normal-verify/<timestamp>/` by default and stops immediately on the first failed or timed-out step.
- `./scripts/partner-command-surface-proof.sh` proves the `partner plan`, `partner budget`, `partner route`, and `partner workflow` JSON surfaces without live providers.
- `./scripts/partner-context-budget-proof.sh` now reuses that baseline, proves the `--max-input-tokens 2000` override, validates routes for `repo_summary`, `diff_triage`, and `provider_health_report`, and checks MCP compact `resource_link` output.
- `./scripts/dashboard-partner-api-proof.sh` now checks all 10 workflows by default and keeps the dashboard planner, budget, route, and web type surfaces read-only and drift-resistant.
- `./scripts/mcp-resource-read-proof.sh` proves that safe compact MCP `resource_link` URIs can be read back through `resources/read`, stay bounded/redacted, and still deny `.env` plus traversal paths.
- `./scripts/dashboard-planner-browser-proof.sh` is an optional targeted browser proof for `Partner Planner Readiness`; it uses mocked planner endpoints, validates `Copy Compact Summary`, stays headless by default, uses a cross-platform artifact guard, checks that passing runs do not create screenshots/videos/traces/release artifacts, and is not part of default `./scripts/normal-verify.sh --fast --serial-rust`.
- `./scripts/dashboard-planner-browser-proof.sh --self-test` runs the browser-proof guard helper self-test without Playwright.
- `--headed` and `--debug` are local debugging options only; if you intentionally want screenshots or traces, this is the wrong normal-mode proof path and you should use release mode or a manual debug run instead.
- `./scripts/token-optimization-proof.sh` mirrors the budget-aware route and override checks while proving large-context compact workflow savings.
- `./scripts/normal-verify-self-test.sh` proves that the timeout helper and normal verification harness fail fast, create per-step logs, and print a summary without running release-mode checks.
- `./scripts/normal-verify.sh --fast --serial-rust` remains the preferred normal-mode verification path and includes the dashboard partner API proof step.
- `./scripts/proof-health-summary.sh` rolls up the cheap post-release safety checks by default and runs the heavier normal-mode proof slice only when `--full` is requested.
- Screenshot manifest: `artifacts/ui-overview/screenshot-manifest.json` (release mode only)
- Review artifact: `cortex-partner-phase1.70-review-artifacts.zip` (release mode only)
- Source archive: `cortex-partner-v0.1.0-alpha.3-source.zip` (release mode only)
- Rust tests: `563`
- Frontend tests: `100`
- Playwright tests: `32`
- Strict proof checks: `21`
- Release readiness: RC-ready for a local alpha pre-release, not a production claim
- Safe dogfood: `live-provider-dogfood=SKIP/PASS`, `live-partner-workflow-dogfood=PASS`, `native-loop-live-proof=not_run`, `provider-loop-matrix-proof=PASS`
- Live dogfood: current Phase 1.70 evidence is classified, not binary; unavailable and rate-limited models are downgraded instead of hidden
- Partner workflow token proof: `compact_workflow_proof: PASS`, `context_budget_proof: PASS`, `mcp_compact_result_proof: PASS`, `repo_summary_large_proof: PASS`, and `diff_triage_large_proof: PASS` using local token estimates

## v0.1 Roadmap (≤4 sessions remaining)

1. Browser local UX final
2. OSS install + config final
3. Local data export / reset / backup
4. v0.1 Local Alpha release prep

## Out of Scope / Deferred

- LanceDB semantic memory
- LLM-as-judge
- Desktop/Tauri (frozen, experimental code retained for reference)
- CI/CD / GitHub Actions
- Playwright / browser automation
- Cloud deployment / SaaS
- Enterprise auth / multi-user
- Write tools / autonomous execution
- Advanced circuit breaker / cost accounting
- Additional provider integrations
- Paid-first providers

## Security

- API keys from env vars only, never stored
- No raw prompts/outputs in database (hashes, capped previews, and compact metadata)
- Dashboard execution remains safe and mock-first; `Execute Real` remains disabled or inert in the browser, the operator approval ceremony is modeled but draft-only, the approval issuer is modeled but draft-only, the signing policy is modeled but not configured, the validation chain remains blocked by design, explicit enablement remains missing with `execute_real_allowed=false` and `repo_root_execution_allowed=false`, recovery snapshot capture and restore remain unavailable, the production audit ledger remains modeled but unavailable with tamper evidence, append-only storage, and external export still required, patch application remains design-only with patch apply unavailable, write readiness remains `not_ready` and frozen with `write_readiness_freeze_status=frozen`, `write_readiness_final_decision_required=true`, and `enablement_allowed=false`, and no production enablement exists
- CLI real-provider execution remains env-gated behind `CORTEX_ENABLE_REAL_PROVIDERS=true` and `CORTEX_ENABLE_REAL_EXECUTION=true`
- Local binding enforced by default
- MCP tools remain read-only, and the write-adjacent MCP surfaces are `cortex.write_plan_dry_run`, `cortex.write_executor_decision_dry_run`, `cortex.write_approval_preview`, `cortex.write_audit_status`, `cortex.write_recovery_preview`, `cortex.repo_executor_status`, `cortex.repo_executor_preflight_preview`, `cortex.repo_executor_approval_preview`, `cortex.repo_executor_recovery_requirements`, `cortex.execute_real_status`, `cortex.approval_issuer_status`, `cortex.signing_policy_status`, `cortex.approval_validation_chain`, `cortex.recovery_snapshot_status`, `cortex.recovery_restore_validation`, `cortex.production_audit_ledger_status`, `cortex.patch_application_status`, `cortex.write_readiness_decision`, and `cortex.write_readiness_freeze_status`; each is non-executable and metadata-only

## Current Limitations

- Live provider calls remain env-gated, but runtime recommendations now reflect the latest classified live evidence when present
- `cerebras/gpt-oss-120b` is `model_not_found` in the current live evidence
- `gemini/gemini-2.5-flash-lite` is `rate_limited` in the current live evidence
- `openrouter/meta-llama/llama-3.2-3b-instruct:free` is `model_not_found` in the current live evidence
- `openrouter/free` remains unstable and demoted for tool workflows even when it returns a final answer
- Provider-reported token usage is not wired into the compact workflow benchmark yet; token reduction proof values are local estimates unless a provider reports usage.
- Execute Real remains disabled or inert, the operator approval ceremony is modeled but draft-only, the approval issuer is modeled but draft-only, production token issuance unavailable, the signing policy is modeled but not configured, no key material exists, no signature exists, the validation chain is blocked by design, explicit enablement is missing with `execute_real_allowed=false` and `repo_root_execution_allowed=false`, recovery snapshot is modeled but not enabled, snapshot capture unavailable, restore unavailable, repo-root snapshot capture disallowed, restore validation blocked by design, patch application is design-only, write readiness is `not_ready` and frozen with `enablement_allowed=false`, `write_readiness_final_decision_required=true`, `write_readiness_stop_option_present=true`, `write_readiness_future_enablement_option_present=true`, and the only remaining human decision is to stop or authorize future enablement design; no execution path or production enablement exists
- MCP Execute Real, approval/signing, and recovery surfaces are metadata-only, repo-root executor remains design-gated only, `repo_root_execution_enabled=false`, `repo_root_mutation_allowed=false`, and no repo-root writes are possible while fixture execution remains the only mutation-capable proof path
- Dashboard does not yet surface phase dogfood log summaries; parity remains visible through existing runtime panels
- Dynamic write tools remain disabled
- Browser real execution remains unavailable

## Philosophy

- Good enough for local use. Easy to install, run, and understand.
- Free/local providers first.
- Users who need enterprise behavior can fork and extend.
- Hybrid routing — off-load routine tasks to free/local models, reserve frontier models for complex reasoning.
- Asynchronous jobs with ID-based polling.
- Token optimisation through compression and structured packets.
