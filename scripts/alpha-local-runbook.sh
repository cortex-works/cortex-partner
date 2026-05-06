#!/usr/bin/env bash
set -euo pipefail

cat <<'EOF'
# Phase 1.31 Alpha Local Runbook (commands only)

# 1) Build the local binary
cargo build --bin cortex

# 2) Start dashboard (localhost only)
cargo run --bin cortex -- dashboard serve --host 127.0.0.1 --port 8787

# 3) CLI alpha dogfood flow (mock-only)
cortex alpha status
cortex alpha doctor
cortex alpha seed-demo-data
cortex alpha report --json
cortex alpha report --markdown
cortex alpha demo-plan
cortex alpha demo-plan --mock-execute
cortex alpha clear-demo-data

# 4) API alpha dogfood smoke (auto-start temporary server + temp DB)
CORTEX_ENABLE_ALPHA_DOGFOOD_SMOKE=true \
CORTEX_ALPHA_SMOKE_START_SERVER=true \
./scripts/alpha-demo-flow-smoke.sh

# 5) CLI alpha dogfood smoke (temp DB)
CORTEX_ENABLE_ALPHA_DOGFOOD_SMOKE=true ./scripts/alpha-dogfood-smoke.sh

# 6) Frontend checks
cd apps/web && npm run check

# 7) Required verification bundle
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all
./scripts/cli-smoke.sh
./scripts/mcp-smoke.sh
./scripts/dashboard-smoke.sh
./scripts/web-dashboard-smoke.sh
./scripts/alpha-dogfood-smoke.sh
./scripts/alpha-demo-flow-smoke.sh
EOF
