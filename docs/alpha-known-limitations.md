# Alpha Known Limitations - v0.1.0-alpha

**Release**: v0.1.0-alpha  
**Effective Date**: 2026-05-11  
**Status**: Draft (Not published)

This document describes known limitations in the alpha release of cortex-partner. These are intentional design constraints for Phase 1, not bugs.

## Phase 1 Design Constraints

### Write Operations (Disabled)

**Limitation**: No snapshot modifications, deletions, or creation via MCP tools.

**Details**:
- Snapshot creation happens automatically when tools are executed
- No MCP write capabilities for snapshot management
- No `POST /api/tools/snapshots/delete` endpoint
- No `PUT /api/tools/snapshots/update` endpoint
- Dashboard and CLI provide read-only access only

**Reason**: Phase 1 focuses on observable snapshot capture and compaction. Write operations are Phase 2+.

**Workaround**: None. Use next release for mutation features.

---

### Model Execution (Disabled)

**Limitation**: Real model inference via `CORTEX_ENABLE_REAL_EXECUTION` is unavailable in Phase 1.

**Details**:
- `CORTEX_ENABLE_REAL_EXECUTION` must remain false
- CLI `cortex exec real` does not function
- MCP `tools/execute-real` is not available
- Free cloud providers (Ollama, Groq, Gemini) are not callable
- No local model inference

**Reason**: Real execution requires full provider lifecycle, cost controls, and rate limiting beyond Phase 1 scope.

**Current Status**:
- Mock execution works: `cortex exec mock --text "test"`
- Config/routing works: `cortex config validate`, `cortex provider list`
- Dashboard admin is read-only: snapshot capture/list only

**Workaround**: Use frontend coding agents for model calls; cortex-partner focuses on artifact management.

---

### Browser / Visual Operations (Disabled)

**Limitation**: Playwright browser operations not implemented.

**Details**:
- No `playwright:prune` snapshot operation
- No screenshot/log generation in proofs
- Dashboard planner browser proof is framework-only (no real browser control)
- Visual workflow builder not included

**Reason**: Browser operations require Playwright integration beyond Phase 1 scope.

**Workaround**: None. Use next release for browser features.

---

### Dynamic Tool Creation (Disabled)

**Limitation**: Tool registry is static; no runtime tool registration.

**Details**:
- Snapshot tools are fixed at startup
- No `MCP.registerTool()` at runtime
- No user-defined MCP capabilities
- Dashboard tool registry is read-only

**Reason**: Dynamic tool registration requires MCP server upgrades deferred to Phase 2.

**Workaround**: Rebuild/restart cortex-partner to modify tool registry.

---

### Shell Command Execution (Disabled)

**Limitation**: No shell command invocation from free/local models.

**Details**:
- LLM models cannot execute shell commands
- No bash/shell tool in MCP surface
- Dashboard does not expose shell execution
- Even with real execution enabled, no shell access

**Reason**: Shell execution is dangerous for untrusted models and requires sandboxing.

**Workaround**: Use container or VM sandboxing if shell access is needed.

---

### Token Billing (Estimates Only)

**Limitation**: Token counts are heuristic estimates, NOT billing-accurate.

**Details**:
- Token estimation uses character ratio heuristic (rough 4 chars = 1 token)
- Estimates are relative (good for comparing snapshot sizes) but not absolute
- Dashboard displays "estimate-based" mode
- Token counts cannot be used for actual billing or cost control
- Different tokenizers will produce different results

**Why Estimates**:
- Accurate token counting requires the specific model's tokenizer
- Running multiple tokenizers is expensive at scale
- Estimates suffice for Phase 1 optimization validation

**Workaround**: Use official tokenizer from your provider (tiktoken for OpenAI, etc.) for billing purposes. Cortex-partner estimates are informational only.

---

### Release Mode Effects (TBD)

**Limitation**: `CORTEX_RELEASE_MODE=true` has no current effect.

**Details**:
- Environment variable is recognized but not processed
- Intended for release-time behavior changes (e.g., analytics, crash reporting)
- Future use: telemetry, diagnostics, stability features

**Current Behavior**: Set to any value; has no runtime effect today.

**Workaround**: Ignore for now. Will be implemented in 0.2.0+.

---

### Environment Gating

**Limitation**: Live provider features require explicit environment gates.

**Details**:
- `CORTEX_ENABLE_REAL_PROVIDERS` must be `true` to call real models
- `CORTEX_ENABLE_REAL_EXECUTION` must be `true` to run execution (currently disabled)
- `CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD` must be `true` for internal testing
- All three must be explicitly set; no auto-detection

**Reason**: Safety first. Prevents accidental API calls or cost surprises.

**Workaround**: Set env vars explicitly before running:
```bash
export CORTEX_ENABLE_REAL_PROVIDERS=true
export CORTEX_ENABLE_REAL_EXECUTION=true
export CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD=true
./target/debug/cortex provider list
```

---

### Persistence Scope

**Limitation**: Snapshots are stored locally; no cloud sync or backup.

**Details**:
- All data in `$CORTEX_DATA_DIR` (defaults to `~/.cortex`)
- SQLite WAL mode ensures local durability
- No automatic cloud backup
- Manual export/import not yet available
- Snapshots not accessible across machines

**Reason**: Cloud sync requires authentication, key management, and compliance work deferred to Phase 2.

**Workaround**: Backup `$CORTEX_DATA_DIR` manually. Use tools like rsync or git to version control if needed.

---

## Supported Workflows

Despite these limitations, the following workflows are fully supported:

✓ **Snapshot Capture & Retention**: Automatic tool snapshot capture and compaction  
✓ **Snapshot Query**: Dashboard API and CLI queries (read-only)  
✓ **Compact Storage**: Token-optimized JSON storage with configurable retention  
✓ **Dashboard UI**: Real-time snapshot viewing and statistics  
✓ **MCP Resources**: Read-only MCP resources for snapshot access  
✓ **Partner Context**: Budget tracking and resource quota enforcement  
✓ **Mock Execution**: Test harness for workflow validation  
✓ **Code Review Bundles**: Patch-focused review artifacts with metadata  

---

## Path to Production (Roadmap)

### Phase 2 (0.2.0+)
- [ ] Write capabilities: snapshot deletion, modification
- [ ] Real model execution (with rate limits)
- [ ] Dynamic tool registration
- [ ] Browser operations via Playwright
- [ ] Cloud sync & backup

### Phase 3 (0.5.0+)
- [ ] Advanced scheduling & retries
- [ ] Multi-provider failover
- [ ] Cost analytics & billing integration
- [ ] Audit logs & compliance

### Production (1.0.0+)
- [ ] Full cost control & quotas
- [ ] Enterprise auth & SSO
- [ ] HA/clustering support
- [ ] SLA monitoring & alerting

---

## Feedback & Issues

Found a limitation that should be unlocked sooner? Have questions?

- Check [Release Candidate Readiness](release-candidate-readiness.md) for readiness status
- Open an issue in the repository
- Refer to [Phase 1 Roadmap](phase1-roadmap.md) for context

---

## Summary

v0.1.0-alpha is feature-complete for Phase 1 snapshot management. Write operations, real model execution, browser control, and cloud features are intentionally deferred to maintain focus on core reliability and observability.

**Key Takeaway**: This is a **read-mostly, locally-scoped tool** for snapshot observation and compaction in Phase 1. Mutations, remote execution, and cloud sync come later.
