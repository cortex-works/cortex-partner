# AGENTS.md – cortex-partner

## Commit Policy
- Commit after every major task or logical unit of work.
- Use conventional commit-style messages: `type: brief description`.
- Types: `feat`, `fix`, `test`, `docs`, `refactor`, `chore`.
- Example: `fix: add SHA-256 hashing, replace DefaultHasher everywhere`

## Before Every Commit
```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all
```

If any of these fail, fix before committing.

## Code Style
- Edition 2024, Rust nightly 1.96+
- Follow existing patterns in each crate.
- No comments unless asked.
- English for code, comm messages, docs.

## Testing
- Unit tests go in `#[cfg(test)] mod tests` at the bottom of each source file.
- Integration tests go in `tests/` directory if a crate needs them.
- Use `cortex_core::valve::hash_input()` for stable SHA-256 hashing.
- Use `Database::open_in_memory()` for tests; `Database::open(path)` for production.

## No-Bloat Rules
- No Tauri UI yet (Phase 2).
- No visual workflow builder.
- No shell commands from free/local models.
- No write-capable dynamic tools in Phase 1.
- Keep MCP tools minimal (currently 6).
- API keys via env vars only; never store in SQLite.

## Quick Verification
```bash
cargo run --bin cortex -- config validate
cargo run --bin cortex -- provider list
cargo run --bin cortex -- provider doctor
cargo run --bin cortex -- job submit --tool worker.answer_simple --text "test"
```
