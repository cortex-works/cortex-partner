# Agent Kickoff Guide

## How Future Agents Should Continue This Project

### Source of Truth
- `README.md` — Product vision and quickstart
- `docs/phase1-roadmap.md` — Phase 1 scope, acceptance criteria, commands, changelog
- `config/default-providers.json` — Provider configuration (editable defaults with metadata)
- `Cargo.toml` (root) — Workspace dependency versions (actual resolved versions)
- All `cortex-*/src/` — Source code is the definitive behavior

### Architecture
```
cortex-core/      — Domain types, registry, limits, routing, contracts, valve, hash_input
cortex-storage/   — SQLite persistence (WAL), migrations, prepared statements
cortex-adapters/  — ModelAdapter trait, OpenAI, Ollama, Mock adapters
cortex-cli/        — Developer CLI (testing surface, exits non-zero on errors)
cortex-mcp/        — MCP JSON-RPC stdio server (durable DB, notification-safe, 6 tools)
```

### Data Flow
```
Frontier Agent --MCP--> cortex-mcp (stdio)
                          |
                     cortex.submit -> Job stored in SQLite (~/.cortex/cortex.db)
                        returns: {job_id, status: "queued", poll_after_ms: 100}
                          |
                     [Background thread completes mock job in ~50ms]
                          |
                     cortex.status -> Read Job from SQLite
                        returns: {job_id, state, progress}
                          |
                     cortex.result -> If done: {output, output_mode}
                        If pending: {status: "not_ready", state}
                          |
                     All data survives MCP process restart
```

### Key Design Decisions (Phase 1.1)
1. **SHA-256 hashing** replaces DefaultHasher for stable input hashes
2. **Durable SQLite** at `~/.cortex/cortex.db` (CORTEX_DATA_DIR respected)
3. **MCP notifications** accepted silently (notifications/initialized, initialized)
4. **cortex.submit** returns queued, worker completes in background thread
5. **cortex.result** returns not_ready until job is done/failed
6. **Model-level context** is authoritative over provider-level defaults
7. **Explicit signal detection**: only OK, NO_ISSUE, NEED_FRONTIER, ERR:* = Signal mode
8. **Unicode-safe truncation**: trims by char count, not byte count
9. **WorkerRuntime is mock + durable**: SQLite-backed recovery exists, but this is not a production scheduler yet

### No-Bloat Rules
1. Do NOT implement Tauri UI yet (Phase 2)
2. Do NOT implement visual workflow builder
3. Do NOT implement full autonomous editing
4. Do NOT expose full provider internals to the frontier model in auto mode
5. Do NOT store API keys in SQLite (env vars only)
6. Do NOT run shell commands from free/local models
7. Do NOT allow write-capable dynamic tools in Phase 1
8. Keep default MCP tools minimal (6 tools)
9. Priorities: compiling code > clean types > tests > docs
10. Do not add new dependencies without updating workspace Cargo.toml

### Testing Commands
```bash
cargo fmt --all -- --check
cargo test --all
cargo clippy --all-targets
cargo build --release

cortex config validate
cortex provider list
cortex provider doctor
cortex provider verify-models --provider ollama_local --soft
cortex job submit --tool worker.answer_simple --text "test"
cortex worker drain
cortex job status <job_id>
cortex job result <job_id>
```

### Design Constraints
- Providers are replaceable engines; tools, policy, memory, routing belong to cortex-partner
- MCP tool schemas cost context; keep exposed tools minimal
- cortex.submit must return quickly (< 100ms)
- cortex.status returns max 250 chars progress
- cortex.result returns compact by default; full output only on explicit request
- All results stored in SQLite WAL
- Background worker completes async (mock for Phase 1)
- API keys via env vars: OPENROUTER_API_KEY, GROQ_API_KEY, CEREBRAS_API_KEY
- Edition 2024, Rust stable. Prefer current stable via rustup. Do not require nightly/beta unless documented.

### Next Steps (Phase 1.4 and later)
1. Add real adapter integration behind explicit provider execution policy and env gating
2. Wire parsed rate-limit headers into LimitOracle and runtime observations
3. Wire real adapters to the worker CLI and MCP server while keeping mock as the default
4. Add integration tests with mock providers for real adapter request and response handling
5. Implement robust async job dispatch loop (Tokio tasks + channels)
6. Add Tauri UI (Phase 2)
7. Add HeatMap/MAB routing (Phase 2)
