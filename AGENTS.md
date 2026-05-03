# AGENTS.md – cortex-partner

## Project Purpose
cortex-partner is a hybrid "worker layer" for coding assistants. It sits between a frontier coding agent (Claude Code, Cline, etc.) and a pool of cheaper/local LLMs. It routes tasks, enforces rate limits, compacts results, and exposes minimal MCP tools.

## Architecture
```
cortex-core/      — Domain types, registry, limits, routing, contracts, valve
cortex-storage/   — SQLite WAL persistence, prepared statements
cortex-adapters/  — ModelAdapter trait + OpenAI, Ollama, Mock adapters
cortex-cli/       — Developer CLI
cortex-mcp/       — MCP JSON-RPC stdio server (6 tools)
```

## Commit Policy
- Commit after every major task or logical unit of work.
- Use conventional commit-style messages: `type: brief description`.
- Types: `feat`, `fix`, `test`, `docs`, `refactor`, `chore`.
- Run verification before each commit.

## Before Every Commit
```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all
```
If any of these fail, fix before committing.

## ZIP / Export Policy
- NEVER manually zip the working directory.
- Use `git archive --format=zip --output cortex-partner-<tag>.zip HEAD` for clean archives.
- This avoids `__MACOSX`, `.DS_Store`, `target/`, and untracked junk.

## Code Style
- Edition 2024, Rust nightly 1.96+
- Follow existing patterns in each crate.
- No comments unless asked.
- English for code, commit messages, docs.

## Testing
- Unit tests in `#[cfg(test)] mod tests` at bottom of each source file.
- Integration tests in `tests/` directory if needed.
- Use `cortex_core::valve::hash_input()` for stable SHA-256 hashing.
- Use `Database::open_in_memory()` for tests; `Database::open(path)` for production.

## No-Bloat Rules
- No Tauri UI yet (Phase 2).
- No visual workflow builder.
- No shell commands from free/local models.
- No write-capable dynamic tools in Phase 1.
- Keep MCP tools minimal (currently 6).
- API keys via env vars only; never store in SQLite.
- Do not add new dependencies without updating workspace Cargo.toml.

## opencode Behavior Rules
- Read AGENTS.md before editing source code.
- Commit after each completed logical task.
- Use `git status --short` to verify clean state at end of sprint.
- Never skip hooks (`--no-verify`) unless explicitly asked.

## Quick Verification
```bash
cargo run --bin cortex -- config validate
cargo run --bin cortex -- provider list
cargo run --bin cortex -- provider doctor
cargo run --bin cortex -- job submit --tool worker.answer_simple --text "test"
```
