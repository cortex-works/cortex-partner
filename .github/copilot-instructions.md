# Copilot Instructions

- Heavy commands must use `./scripts/safe-run.sh`.
- Do not chain multiple heavy commands with `&&` or newline blocks.
- Do not use silent redirects for heavy commands without a timeout and a log file.
- Split heavy verification into one command per step.
- Use log files under `/tmp` or `proof-matrix-results/`.
- Always report timeout or failure with the log path and a tail of the log.
- For `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, and `cargo test --all`, run each step separately via `./scripts/safe-run.sh` or use `./scripts/rust-matrix-safe.sh`.
- `./scripts/proof-health-summary.sh --full`, Playwright flows, `npm test`, and `cargo test --all` must run via `./scripts/safe-run.sh`.
- On timeout, do not rerun blindly. Inspect the log tail, identify the active phase, then either repair the failing slice or report the blocker.