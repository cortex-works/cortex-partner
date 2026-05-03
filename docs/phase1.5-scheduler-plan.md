# Phase 1.5 Scheduler Plan

## Status: Scheduler QC Complete

Phase 1.5 QC is now complete in the current codebase with:

- shared bounded scheduler queue used by CLI and MCP paths
- provider reservation checks before dispatch
- rate-limit deferral with waiting events and cooldown-aware retry timing
- project fairness caps during pending-job seeding
- batch MVP with durable parent/child linkage and compact aggregation polling
- scheduler telemetry counters exposed in CLI worker reports
- stress and cap coverage for scheduler iteration bounds, queue bounds, and MCP batch/resource paths

Recommended next phase: Phase 1.6 Partner Profiles + Benchmark/Arena Storage Groundwork.

## Goal

This sprint starts Phase 1.5.

Replace the current synchronous `WorkerRuntime` drain loop with a bounded Tokio-based scheduler that can:

- dispatch queued jobs without busy waiting
- respect provider runtime limits and `max_parallel`
- retry and back off cleanly on transient failures
- preserve durable SQLite state across restarts
- avoid one noisy project starving the rest of the queue

This phase should keep the existing storage model, routing rules, and adapter interfaces intact where possible. The scheduler is an execution layer, not a new product surface.

## Proposed Architecture

### Runtime shape

- Add a long-lived scheduler runtime inside the existing worker surface rather than creating a separate service.
- Keep SQLite as the source of truth for queued, running, done, failed, and cancelled job state.
- Use a bounded Tokio `mpsc` queue for executable work items.
- Use one dispatcher task to lease jobs from SQLite and enqueue them.
- Use a small fixed worker pool to execute leased jobs.
- Keep routing and limit decisions in the existing `ProviderRegistry`, `LimitOracle`, and adapter registry path.

### Core components

1. `SchedulerLoop`
   Polls for queued jobs, refreshes runtime observations, and attempts dispatch.

2. `DispatchQueue`
   Bounded Tokio `mpsc::channel<DispatchItem>` that applies backpressure when workers are saturated.

3. `WorkerTask`
   Pulls a `DispatchItem`, executes the routed adapter attempt sequence, persists results, and releases reservations.

4. `ReservationTable`
   In-memory map keyed by provider/model and job id, backed by the existing runtime reservation counters in `LimitOracle`.

5. `RetryPlanner`
   Computes retry delay, retry budget, and next eligible attempt time for transient failures.

6. `CancellationRegistry`
   Stores a cancellation token per active job so CLI or MCP callers can cancel work cleanly.

## Bounded Queue Model

- The scheduler should have a configurable queue capacity.
- If the queue is full, the dispatcher stops leasing more jobs from SQLite until workers drain capacity.
- Leasing should be conservative: do not move more jobs into `running` than the in-memory queue and worker pool can actually absorb.
- The queue should carry only execution metadata needed by workers, not full unbounded payload copies.

Suggested defaults for Phase 1.5:

- worker concurrency: 4
- dispatch queue capacity: 64
- per-provider `max_parallel`: enforced from model/provider limits, never exceeded even if global worker concurrency is higher

## Provider Reservation Lifecycle

1. Load a fresh runtime snapshot from SQLite into `ProviderRegistry`.
2. Select candidate providers with `RouteBrain`.
3. For the first eligible candidate, ask `LimitOracle::can_dispatch(...)` using current usage plus active reservations.
4. If dispatch is allowed, create a reservation for that provider/model and store it in memory.
5. Lease the job in SQLite by moving it to `running`, setting `provider_id`, `model_id`, and an updated timestamp.
6. Enqueue a `DispatchItem` carrying job id, project id, selected route policy, reservation key, and attempt count.
7. Worker executes the adapter call.
8. On success, persist result and provider-chain metadata, clear cancellation state, and release the reservation.
9. On retryable failure, release the reservation, persist failure events/runtime updates, compute backoff, and move the job back to `queued` with a next-attempt timestamp.
10. On terminal failure, release the reservation and mark the job `failed`.
11. On cancellation, release the reservation and mark the job `cancelled`.

Reservations must always be released in a `drop`-safe path so panics, task aborts, or early returns do not leak concurrency slots.

## Max Parallel Enforcement

- `max_parallel` is enforced before a job is enqueued, not after the worker starts.
- Active reservations count against `max_parallel` immediately once the dispatcher leases the job.
- Worker completion or cancellation releases the slot.
- If provider runtime state is stale after restart, recovery should rebuild active reservations from `running` jobs before new dispatch begins.

This keeps provider concurrency correct even when the global worker pool is larger than any individual provider limit.

## Cancellation Token Design

- Each leased job gets a cancellation token registered by job id.
- Worker tasks must check cancellation before adapter execution, after each fallback attempt, and before persisting the final result.
- Cancellation should be best-effort for in-flight HTTP requests; if the adapter cannot interrupt a call, the result should still be discarded and the job marked `cancelled` once control returns.
- MCP and CLI cancellation paths should be able to trigger the same token without duplicating logic.

If a new dependency is acceptable, `tokio_util::sync::CancellationToken` is the simplest fit. Otherwise a small `watch`-based wrapper is enough for Phase 1.5.

## Retry and Backoff Policy

### Retryable failures

- `rate_limited`
- `timeout`
- `unreachable`
- selected `provider_error` cases that are clearly transient

### Non-retryable failures

- `auth_error`
- `invalid_json`
- malformed request construction
- explicit cancellation

### Backoff rules

- Respect `retry_after_secs` when present.
- Otherwise use exponential backoff with jitter, bounded by a max delay.
- Rate-limit retries should also honor provider cooldown timestamps stored in runtime observations.
- Retry budget should be per job attempt chain, not infinite per provider.
- Falling back to another provider should happen immediately when the error classification allows it.

Suggested initial policy:

- base delay: 2 seconds
- multiplier: 2x
- jitter: +/- 20%
- max delay: 5 minutes
- max retry attempts for transient failures: 5

## Cooldown Handling

- Scheduler dispatch must consult persisted cooldown state before leasing a provider.
- A provider in cooldown is skipped during routing unless it is the only candidate and the job has no remaining alternatives.
- Recovery on process start must preserve cooldown state from SQLite instead of resetting to a clean in-memory registry.
- `retry_after_secs` from real providers should update both job retry timing and provider cooldown timing.

## Fair Scheduling Per Project

- Maintain fairness at the project level before provider selection.
- Dispatcher should group queued jobs by project and use round-robin selection across non-empty project queues.
- Within a project queue, keep FIFO order.
- Allow a small configurable burst per project, but do not let one project monopolize the global queue.

Practical Phase 1.5 rule:

- one job per project per dispatch round
- optional burst of 2 when only one project has pending work

This gives predictable fairness without introducing weighted scheduling complexity yet.

## Batch Jobs

- Batch submission should create a parent batch record plus ordinary child jobs.
- Scheduler only executes child jobs; the batch record is an aggregation view.
- Child jobs participate in the same fairness and provider-limit rules as normal jobs.
- Batch completion is derived from child states.
- Batch fan-out should be capped so one large batch cannot flood the bounded queue in a single pass.

Suggested initial batch cap:

- enqueue at most 10 child jobs from the same batch per dispatch round

## Recovery Semantics

- On startup, scan `running` jobs and rebuild in-memory reservations before dispatching new work.
- Jobs left in `running` with no active worker should be re-queued or resumed based on lease age.
- Recovery should not duplicate result rows or leak reservations.
- MCP `initialize` recovery and CLI `worker recover` should share the same scheduler recovery path.

## Out Of Scope For Phase 1.5

- distributed multi-process scheduling
- remote queue brokers
- speculative parallel execution across providers
- streaming partial result fan-out to clients
- automatic provider pricing optimization
- HeatMap/MAB routing
- UI work
- Playwright or tauri-mcp end-to-end coverage

## Acceptance Criteria

- A bounded Tokio queue exists and prevents unbounded in-memory work growth.
- Global worker concurrency is configurable and enforced.
- Provider `max_parallel` is enforced via reservations before execution starts.
- Job cancellation is supported for running or queued jobs with reservation cleanup.
- Rate-limited providers enter cooldown and are skipped until eligible again.
- Retryable failures re-queue with bounded exponential backoff and jitter.
- Non-retryable failures mark jobs failed without useless retries.
- Fair scheduling prevents one project from starving others.
- Batch jobs are represented as child jobs with capped per-round dispatch.
- Recovery rebuilds reservations from persisted `running` jobs without duplicating results.
- CLI and MCP worker entry points share the same scheduler implementation.
- Existing sync smoke paths still pass after the scheduler is introduced.