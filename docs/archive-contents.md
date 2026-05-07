# v0.1 Archive Contents

## Source Archive

`cortex-partner-v0.1.0-alpha.1-source.zip` contains the full source code for building locally.

### Included

| Path | Purpose |
|---|---|
| `Cargo.toml`, `Cargo.lock` | Rust workspace manifest |
| `cortex-core/` | Domain types, limits, routing |
| `cortex-storage/` | SQLite persistence |
| `cortex-adapters/` | Model adapters (OpenAI, Gemini, Ollama, Mock) |
| `cortex-cli/` | CLI and dashboard API |
| `cortex-mcp/` | MCP stdio server |
| `apps/web/` | Browser dashboard source (TypeScript) |
| `config/` | Default provider and CLI engine configs |
| `scripts/` | Smoke, doctor, and release scripts |
| `docs/` | Documentation |
| `.env.example` | Environment template (no real keys) |
| `.gitignore` | Git ignore rules |
| `README.md` | Project overview |
| `RELEASE_NOTES.md` | Release notes |
| `CHANGELOG.md` | Version history |

### NOT Included

| Path | Reason |
|---|---|
| `.env` | Contains keys — never committed |
| `target/` | Build artifacts |
| `apps/web/node_modules/` | npm dependencies |
| `apps/web/dist/` | Build output |
| `.DS_Store` | macOS junk |
| `__MACOSX/` | macOS junk |
| `*.zip` | Previous archives |
| `.github/` | CI removed for v0.1 |

## Build From Archive

```bash
unzip cortex-partner-v0.1.0-alpha.1-source.zip
cd cortex-partner
cargo build --release
cd apps/web && npm install && npm run build && cd ../..
./target/release/cortex dashboard serve
```

No binaries are attached. Build from source only for v0.1.
