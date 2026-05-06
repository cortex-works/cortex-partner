# Phase 1.38 — Production Safety, Budget & Execution Observability

## Status
Complete. Safety policy enforces kill switches, quota limits, provider allowlists/denylists before and during real execution. Budget ledger tracks all execution events.

## Changes

### Safety Policy
- `RealExecutionSafetyPolicy` with conservative defaults
- Kill switch (`CORTEX_REAL_EXECUTION_KILL_SWITCH=true`)
- Daily request/token quota limits
- Provider allowlist/denylist
- Input size validation
- Max fallback enforcement
- Env overrides for all limits

### Budget Ledger
- `real_execution_budget_events` table
- Events: request_started, request_blocked, usage_recorded, quota_exceeded
- Daily summaries: requests, prompt tokens, completion tokens, total tokens

### Policy Enforcement
- Kill switch blocks before execution
- Input size checked before execution
- Provider allowed check before execution
- Daily quota checked before execution
- Budget events recorded at each step

### Observability
- `cortex exec budget` — budget summary
- `cortex exec policy` — policy status
- `cortex exec report` — full report (text, json, markdown)
- Read-only dashboard observation via existing API

## New CLI Commands
```
cortex exec budget
cortex exec policy
cortex exec report
cortex exec report --json
cortex exec report --markdown
```

## Env Overrides
```
CORTEX_REAL_EXECUTION_KILL_SWITCH=true
CORTEX_REAL_EXECUTION_DAILY_REQUEST_LIMIT=100
CORTEX_REAL_EXECUTION_DAILY_TOKEN_LIMIT=50000
CORTEX_REAL_EXECUTION_MAX_OUTPUT_TOKENS=256
CORTEX_REAL_EXECUTION_MAX_FALLBACKS=1
CORTEX_REAL_EXECUTION_PROVIDER_ALLOWLIST=groq,ollama_local
```
