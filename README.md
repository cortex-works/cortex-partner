cortex-partner

cortex-partner is a research-driven project designed to build a hybrid "worker layer" for coding assistants. It sits between a frontier coding agent (e.g. Claude Code, Cline, Roo Code) and a pool of cheaper or local LLMs. The system routes tasks, enforces provider rate limits, compacts inputs/outputs, executes dynamic tools on behalf of local engines, and returns results through the Model Context Protocol (MCP). The goal is to reduce token usage on expensive models while preserving privacy, reliability, and speed.

Status: Phase 1.2 complete. Core infrastructure compiles, 54 tests pass, CLI and MCP server functional with durable SQLite, worker recovery, and SchemaForge-driven tool schemas.

Core ideas

1. Hybrid routing - Off-load routine or context-heavy tasks (log summarisation, file ranking, diff review) to free or local models, reserving frontier models for complex reasoning.
2. Provider-aware - Understand each provider's rate limits and quotas. Switch providers or delay jobs automatically when limits are reached.
3. Asynchronous jobs - Long-running tasks return a job ID and progress. Agents poll for results; no tokens are wasted waiting.
4. Token optimisation - Compress inputs and outputs, and return structured packets instead of verbose prose.
5. Local-model integration - Use local engines such as Ollama, LM Studio, llama.cpp or vLLM via a unified adapter. A Local Tool Broker executes dynamic tools on behalf of local models.
6. Secure storage - Store API keys and local engine commands in a stronghold vault using the Tauri stronghold plugin.
7. Single source of truth - Tool definitions live in one schema and are transpiled to MCP, OpenAI functions, and human docs via a SchemaForge module.

Repository structure

├── Cargo.toml              - Rust workspace root
├── config/
│   └── default-providers.json - Provider config (OpenRouter, Groq, Cerebras, Ollama)
├── docs/
│   ├── phase1-roadmap.md   - Phase 1 scope and acceptance criteria
│   └── agent-kickoff.md    - Instructions for future agents
├── cortex-core/            - Domain types, registry, limits, routing, contracts, valve
├── cortex-storage/         - SQLite persistence (WAL) for jobs, results, quotas
├── cortex-adapters/        - ModelAdapter trait + OpenAI, Ollama, Mock adapters
├── cortex-cli/             - Developer CLI (cortex provider/job/config commands)
├── cortex-mcp/             - MCP JSON-RPC stdio server
└── README.md               - This file

Quickstart (Phase 1)

Prerequisites:
- Rust stable 1.95+ (edition 2024)
- cargo

```bash
git clone <repo-url>
cd cortex-partner

cargo build --release
cargo test --all

cargo run --bin cortex -- config validate
cargo run --bin cortex -- provider list

cargo run --bin cortex -- job submit --tool worker.answer_simple --text "What is Rust?"
# Returns job_id and status

cargo run --bin cortex -- job status --job-id <job_id>
cargo run --bin cortex -- job result --job-id <job_id>
```

MCP Server:
```bash
echo '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}' | cargo run --bin cortex-mcp 2>/dev/null
echo '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}' | cargo run --bin cortex-mcp 2>/dev/null
echo '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"cortex.submit","arguments":{"tool":"worker.answer_simple","text":"Hi"}}}' | cargo run --bin cortex-mcp 2>/dev/null
```

Key dependencies (actual resolved versions):
- Rust 1.96.0-nightly (edition 2024)
- tokio 1.52.1
- reqwest 0.12.28
- rusqlite 0.32.1 (bundled)
- schemars 0.8.22
- serde 1.0.228, serde_json 1.0.149
- thiserror 2.0.18, anyhow 1.0
- clap 4.6.1, chrono 0.4.44, uuid 1.23.1
- sha2 0.10.9
- tracing 0.1.44, tracing-subscriber 0.3.23

API keys (env vars):
- OPENROUTER_API_KEY
- GROQ_API_KEY
- CEREBRAS_API_KEY

API keys are NOT stored in SQLite. The mock adapter works without any keys.

No-bloat rules (enforced)
- No Tauri UI yet (Phase 2)
- No visual workflow builder
- No full autonomous editing
- No API keys in SQLite
- No shell commands from free/local models
- No write-capable dynamic tools in Phase 1
- Minimal MCP tools (6 tools)
- Free/local provider priority

License

cortex-partner is expected to be released under an open-source license once it reaches maturity. For now the repository serves as a research artefact. See LICENSE (to be added).
