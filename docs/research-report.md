Cortex‑Partner Project Research Report (May 3 2026)

1. Project vision

Cortex‑Partner aims to create a hybrid “worker layer” that off‑loads routine or token‑heavy tasks from a frontier coding agent (e.g., Claude Code, Cline, Roo Code) to cheaper or local LLMs.  The system sits between the frontier model and a pool of worker models and tools.  It routes tasks, enforces provider quotas, compacts inputs/outputs, stores project history and provides asynchronous job handling via Model Context Protocol (MCP).  The goal is to reduce frontier token consumption while protecting privacy and maintaining reliability and speed.

2. Rate limits and free‑tier providers

Hybrid systems must understand the limitations of free or low‑cost LLM providers.  Quotas change frequently, so the system must expose defaults and let users override them.  Key providers as of April–May 2026 include:

2.1 OpenRouter

OpenRouter aggregates models through an OpenAI‑compatible API.  Its free tier allows 50 requests per day and 20 requests per minute on unfunded accounts; depositing US $10 expands the free‑model limit to 1 000 requests per day with the same 20 RPM .  Independent articles note that unfunded accounts are capped at roughly 200 free‑model requests/day across all models and that depositing US $10 lifts the cap to ~1 000 requests/day .

2.2 Groq

Groq’s public documentation does not expose limits directly, but community FAQs report that the free tier allows 30 requests/minute, 6 000 tokens/minute and a daily cap of 14 400 requests; the Developer tier (credit‑card verified) raises limits roughly ten‑fold .  The API returns Retry‑After headers when limits are exceeded, so clients must back‑off and switch providers.

2.3 Cerebras

The Cerebras inference service uses a token‑bucket rate limiter.  Free‑tier models such as gpt‑oss‑120b, llama3.1‑8b and qwen‑3‑235b allow 30 requests/minute, 900 requests/hour and 14 400 requests/day with token limits of 60 000–64 000 tokens per minute and 1 million tokens per day .  Pay‑as‑you‑go users share the same table with much higher thresholds (1 million TPM and 1 000 RPM) and no hourly/daily caps .

2.4 Other providers

* Gemini API/CLI – Google’s Gemini Code Assist offers a free quota of around 1 000 requests per user per day (requests may combine into multiple model calls).  Details are subject to change and vary by region.
* Qwen, DeepSeek, Mistral – Many models are available through OpenRouter or third‑party APIs.  Free or trial quotas typically allow a few hundred requests/day.  Your system should store these limits in a provider registry and let users edit them.

3. Local LLM engines and tool‑calling

3.1 Ollama

Ollama is an MIT‑licensed local model runner.  It supports OpenAI‑style function/tool calling.  When streaming responses, the caller must collect chunks of thinking, content and tool_calls fields and then send a follow‑up request with the tool results .  Ollama works via CLI or REST API and runs models such as Llama 3, Qwen and DeepSeek on consumer GPUs.

3.2 LM Studio

LM Studio exposes an OpenAI‑compatible REST API for local models.  Its “tool use” feature allows an LLM to request external functions through the /v1/chat/completions and /v1/responses endpoints.  Developers provide a list of tools; the model returns tool_calls which your code executes and feeds back into the conversation  .  Tool definitions use the same JSON schema as OpenAI’s function‑calling API .

3.3 Llama.cpp / Llama‑server

The open‑source llama.cpp project implements function calling for all supported models.  Native handlers cover chat templates such as Llama 3.x, Functionary v3, Qwen 2.5, Mistral Nemo and more.  When a template isn’t recognised, a generic handler is used, and optional parallel tool calls can be enabled with "parallel_tool_calls": true .  This makes llama‑server a viable local engine for dynamic tools.

3.4 vLLM

vLLM is a high‑throughput inference and serving engine with an OpenAI‑compatible API.  It supports “tool calling and reasoning parsers” and can serve hundreds of models through an API or gRPC server.  It also integrates an Anthropic messages API and supports GPUs, CPUs and NPUs .  vLLM’s advanced scheduling (PagedAttention and continuous batching) maximises GPU utilisation, enabling high throughput and low latency .  When used as a local engine, vLLM can host large models and still support tool calling.

4. Landscape of local‑first coding assistants (April 2026)

The local‑first AI coding ecosystem has matured.  Nimbalyst’s April 2026 comparison highlights three flavours of “local‑first”: keeping data local while using cloud models, running models locally, and self‑hosting for a team .  Most developers prefer local‑first data plus a hybrid model choice where a local model handles routine tasks and a frontier model handles the hardest 20 % of work  .

Key tools:

* Cline – a VS Code extension with BYOK model support (Claude, GPT‑5 or Ollama).  It keeps data local and uses the MCP marketplace for tools .
* Continue.dev – a lighter VS Code/JetBrains extension that works with any LLM and any MCP server .
* Aider – a terminal‑first assistant that records every change as a Git commit; pairs well with Ollama for full local control .
* Tabby – self‑hosted with enterprise dashboard and SSO; runs models locally by default and integrates with VS Code/JetBrains .
* Roo Code – a fork of Cline adding Code/Architect/Ask/Debug modes with scoped tool permissions .
* Kilo Code – a 2026 fork of Roo Code with multi‑agent orchestration, a “Memory Bank” for persistent context and a router for 500 + models .
* Goose – now under the Linux Foundation AI & Data Foundation.  Provides a desktop app and Agent Communication Protocol support; can integrate with Zed, JetBrains and VS Code.  Supports local Ollama, cloud models and hybrids .
* Zed – a Rust‑based editor with native MCP context_servers, experimental tool support and strong performance .
* Pieces for Developers – uses SQLite on‑device storage and its own runtime; good for snippet management and local AI assist .
* Nimbalyst – a local‑first desktop workspace with PGLite database and BYOK model routing.  Emphasises session management, visual editors and hybrid multi‑agent workflows .

This diversity reinforces the need for a unifying hybrid worker layer that can plug into any IDE agent and handle multiple providers and local engines.

5. Rust, Tokio 2.0 and gRPC

Rust offers memory safety and zero‑cost abstractions.  Tokio 1.x established an event‑driven, non‑blocking I/O platform for async applications .  Tokio 2.0 (released in 2026) introduces a work‑stealing executor that eliminates the work‑queue bottleneck and achieves 12 % higher throughput compared to Tokio 1.x .  The new #[tokio::main] macro now accepts worker_threads and use_std; channel APIs unify under mpsc with built‑in back‑pressure, and spawn allows closures capturing &mut self .  These features simplify building high‑concurrency services such as a provider router and job queue.

For remote procedure calls, the Tonic library provides a native async/await gRPC implementation built on top of Tokio.  It delivers high performance and supports streaming, authentication and interceptors .  Using Tonic, cortex‑partner can expose internal APIs to the Tauri UI and CLI while still integrating with MCP via stdio or HTTP.

6. Tauri 2.0 and desktop/mobile UI

Tauri is a Rust‑based framework for building desktop applications using web technologies.  Version 2.0, released in early 2026, introduces important improvements:

* The create-tauri-app CLI has been redesigned to bootstrap desktop or mobile projects quickly; it now provides templates for iOS and Android and integrates with build tooling .
* Hot Module Replacement (HMR) works on mobile devices and emulators, enabling live preview of frontend changes without full rebuilds .
* The plugin system has been modularised; core functionality has been moved into official plugins and the API allows writing native Swift/Kotlin code for mobile platforms.  Plugin API versioning is aligned with Tauri major versions, which simplifies maintenance .

These features make Tauri 2.0 a good choice for implementing the Cortex UI.  The desktop app can display job queues, provider status, quota usage and configuration pages.  Tauri’s plugin system can be used to integrate secure storage and cross‑platform notifications.

7. Database and secure storage

7.1 SQLite with write‑ahead logging

SQLite is a lightweight SQL database suitable for desktop applications.  When configured with Write‑Ahead Logging (WAL), reads and writes occur concurrently, improving throughput and avoiding blocking between readers and writers .  WAL mode also speeds up transactions, making it suitable for storing job history, provider quotas and caches.

7.2 Secure secret storage

Storing API keys securely on the user’s machine is critical.  The Tauri Stronghold plugin requires a 32‑byte password hash (Argon2 by default) and stores secrets in an encrypted vault .  Developers may customise the hashing algorithm if needed, and must enable destructive operations explicitly in the plugin configuration.  This plugin should be used to store provider API keys, local engine commands and other sensitive credentials.

8. MCP progress and task support

Model Context Protocol (MCP) requests may be long‑running.  Starting from the November 2025 spec, servers and clients can opt into progress notifications using progressToken values in the request metadata.  Progress notifications include a token, a progress value (0–100 %), optional total and a message; progress must increase monotonically .  The spec also introduces tasks, which are durable state machines representing long or batch requests.  Clients augment a request with a task key and must poll for results; servers indicate support via the tasks capability and provide endpoints for listing and cancelling tasks  .  These features allow cortex‑partner to return immediately from tool calls, provide progress updates and let agents resume after disconnection.

9. Proposed architecture

The cortex‑partner system should consist of the following modules (names are suggestions):

Module

Purpose

Provider Registry

Stores metadata for each model provider (cloud API, CLI or local engine).  Holds default limits from documentation, user overrides and runtime observations.  Produces an effective limit used by routing.

Limit Oracle

Uses provider data and runtime headers to predict whether a provider can accept a new request.  Understands RPM/TPM/RPD, token‑bucket algorithms and resets.

Route Brain

Chooses the best provider/model for each task based on availability, capacity, latency, quality, cost and privacy.  Supports user preferences (e.g., “free‑only”, “local‑only”).

Quota Guard

Reserves quota before dispatching a job, enforces back‑off after rate‑limits and triggers provider cooldowns.

Work Queue

Durable job queue supporting asynchronous tasks.  Jobs transition through queued, running, partial_ready, done and failed.  Each job has a lease and can be resumed after a restart.

Worker Swarm

Maintains a pool of adapters for each provider or local engine.  Dispatches jobs respecting concurrency limits.  Handles streaming and tool‑calling for local engines (via the Local Tool Broker).

Fallback Engine

Handles errors (rate limits, context too large, invalid JSON) by retrying, switching provider, splitting tasks or returning NEED_FRONTIER.

Batch Forge

Splits large or batched requests into smaller chunks and merges results.  Uses asynchronous map‑reduce for long logs or diffs.

Context Fitter

Estimates token usage, compresses input (deduplicate stack traces, extract relevant snippets) and ensures outputs respect budgets.

Result Valve

Compacts worker outputs before sending to the frontier.  Supports signal, packet and direct modes to minimise tokens.  Stores full results in the database for later viewing.

Memory Ledger

Stores job history, partial results and project summaries in SQLite WAL.  Offers a resume_context tool to reconstruct previous partner work.

SchemaForge

Generates tool schemas and docs from a single contract.  Outputs MCP tool definitions, OpenAI‑style function schemas and human‑readable docs.

Local Tool Broker

Executes local tool calls on behalf of local models.  Validates tool names/arguments, enforces read‑only policies and ensures results adhere to schema.

Tauri UI

A desktop/mobile interface for configuring providers, viewing job queues, editing tool definitions and inspecting results.  Uses Tauri 2.0 with plugin support for stronghold (secure storage) and notifications.

The system will expose a small set of MCP tools for frontier agents: cortex.run for synchronous tasks, cortex.submit/cortex.status/cortex.result for asynchronous jobs, cortex.batch for batch processing, cortex.resume_context for project memory, and optional inspection tools in advanced mode.

10. Roadmap and Phase 1 plan

Phase 1 focuses on establishing the core infrastructure:

1. Environment setup – Initialise a Rust workspace (edition 2024 or later) and a Tauri 2.0 app.  Add dependencies: tokio 2.0, tonic, serde, sqlx or rusqlite, tauri 2.0, tauri-plugin-stronghold, portable-pty for CLI adapters, and reqwest for HTTP providers.  Enable WAL mode in SQLite.
2. Provider registry & config – Define a provider.yaml or JSON schema capturing provider details, default limits, user overrides and local engine definitions (e.g., Ollama command).  Implement code to read, merge and update this at runtime.
3. Quota guard & limit oracle – Implement the logic to reserve quota and parse Retry‑After or custom headers.  Persist usage metrics in the database.
4. Work queue & job schema – Create tables for jobs, job events and results using SQLite.  Implement a job dispatcher loop using Tokio 2.0 tasks and channels with back‑pressure.  Add support for progress tokens and tasks per MCP spec  .
5. Provider adapters – Integrate at least one cloud provider (OpenRouter or Groq) using an OpenAI‑compatible API.  Integrate one local engine (Ollama or LM Studio) via its REST API or CLI.  Use the Local Tool Broker to handle tool calls for local models.
6. SchemaForge & tools – Define a few essential tools (e.g., summarize_logs, rank_files, review_diff, compress_context) with JSON schemas.  Generate MCP definitions and OpenAI tools from the same source.  Implement the tool runtime and result compaction.
7. Tauri configuration UI – Build a minimal Tauri interface to list providers, edit overrides, view quota usage and see running jobs.  Use the stronghold plugin to store API keys and local engine secrets securely .
8. Testing & monitoring – Add logging and telemetry.  Write integration tests covering provider switching, rate limits and job persistence.  Use benchmarks to verify that Tokio 2.0 improves throughput and latency .

Phase 2 and beyond will add more providers, implement advanced routing (heat maps, cost lens, shadow mode), extend the tool set, support CLI adapters like Gemini CLI and vLLM, implement an advanced Tauri dashboard and release an installer.

11. Prompt and instruction guidelines

To reduce token usage when delegating tasks to cheap or local models, partner prompts should:

* Send only the minimal necessary context to the worker.  Use Context Fitter to extract relevant lines and summarise logs or diffs before sending.
* Instruct the worker to return compact outputs.  Use structured formats (signal, packet, patch_hint) rather than verbose prose.  For example, “Return ROOT cause, FILE and CONF as JSON.  Omit explanations and greetings.”
* Leverage MCP progress and task features: return a job_id immediately for long jobs, then poll cortex.status periodically.  Do not block the frontier model waiting for the worker.
* Avoid sending secrets to cloud workers.  Check the provider’s data_policy tag and route sensitive tasks to local engines.
* Use the resume_context tool to reconstruct partner history when sessions restart.  This reduces the tokens needed to “catch up.”

By combining clear prompt templates with the modules above, cortex‑partner can maximise token savings while preserving accuracy and trust.