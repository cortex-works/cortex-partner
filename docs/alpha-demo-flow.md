# Alpha Demo Flow

## Purpose

This document describes the safe, mock-only alpha demo flow for local dogfood runs.

## Safety Contract

- Execution mode is always `mock_only`.
- Real provider execution is not implemented.
- CLI prompt execution is not implemented.
- Demo scorecards are synthetic (`source: synthetic_dev`) and are not benchmark evidence.
- LanceDB semantic memory is optional future post-alpha work.
- Desktop/Tauri remains frozen.
- CI/CD and GitHub Actions rollout are not active in this phase.

## Recommended Local Flow

1. Start dashboard locally:
   - `cargo run --bin cortex -- dashboard serve --host 127.0.0.1 --port 8787`
2. Open `http://127.0.0.1:8787`.
3. In Alpha Demo Panel:
   - Click `Seed Demo Data`.
   - Click `Preview Demo Flow`.
   - Click `Create Mock Plan`.
   - Click `Execute Mock Plan`.
   - Click `Export Alpha Report`.
   - Click `Clear Demo Data`.

## API Sequence (Mock-only)

1. `GET /api/alpha/status`
2. `POST /api/alpha/demo-data/seed`
3. `POST /api/alpha/demo-flow/preview`
4. `POST /api/alpha/demo-flow/create-plan`
5. `POST /api/alpha/demo-flow/execute-mock`
6. `GET /api/alpha/report`
7. `POST /api/alpha/demo-data/clear`

## Safe Reporting

- Share plan IDs, statuses, and safe previews/hashes.
- Do not share secrets, private prompts, or raw provider payloads.
