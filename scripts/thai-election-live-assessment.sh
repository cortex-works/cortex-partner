#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd)
cd "$ROOT"

source "$ROOT/scripts/proof-bootstrap.sh"
resolve_cortex_bin "$ROOT"

if ! command -v node >/dev/null 2>&1; then
  echo "node is required to generate the Thai election live assessment" >&2
  exit 1
fi

ARTIFACT_DIR="$ROOT/proof-matrix-results/thai-election-live-assessment"
mkdir -p "$ARTIFACT_DIR"

cat > "$ARTIFACT_DIR/env-status.json" <<JSON
{
  "head_sha": "$(git rev-parse HEAD)",
  "real_providers_env": ${CORTEX_ENABLE_REAL_PROVIDERS:-false},
  "real_execution_env": ${CORTEX_ENABLE_REAL_EXECUTION:-false},
  "live_provider_dogfood_env": ${CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD:-false},
  "native_loop_live_proof_env": ${CORTEX_ENABLE_NATIVE_LOOP_LIVE_PROOF:-false},
  "ollama_bin_present": $(command -v ollama >/dev/null 2>&1 && echo true || echo false),
  "groq_api_key_present": $([[ -n "${GROQ_API_KEY:-}" ]] && echo true || echo false),
  "cerebras_api_key_present": $([[ -n "${CEREBRAS_API_KEY:-}" ]] && echo true || echo false),
  "gemini_api_key_present": $([[ -n "${GEMINI_API_KEY:-}" ]] && echo true || echo false),
  "openrouter_api_key_present": $([[ -n "${OPENROUTER_API_KEY:-}" ]] && echo true || echo false)
}
JSON

node benchmarks/thai-election-2026/src/report-markdown.mjs --write >/dev/null

"$ROOT/scripts/safe-run.sh" --label thai-election-provider-parity --timeout 240 --log "$ARTIFACT_DIR/provider-parity.log" -- \
  cargo run --quiet --bin cortex -- partner provider-parity --json

"$ROOT/scripts/safe-run.sh" --label thai-election-native-capabilities --timeout 240 --log "$ARTIFACT_DIR/native-capabilities.log" -- \
  cargo run --quiet --bin cortex -- tools native-capabilities --json

PARTNER_TASK="Review the synthetic Thai election benchmark in benchmarks/thai-election-2026. Prefer these files in order: benchmarks/thai-election-2026/README.md, benchmarks/thai-election-2026/reports/feb-2026-election-report.md, and benchmarks/thai-election-2026/data/feb-2026-simulated-results.json. Use available read-only tools, then answer these facts in one concise paragraph: confirm the data is synthetic, state the majority threshold, identify the leading party and its seat count, identify the cleanest majority coalition, and name the top-turnout sampled province."
BASELINE_TASK="You are reviewing a synthetic Thai election reporting benchmark. Answer in one concise paragraph: confirm the data is synthetic, state the majority threshold, identify the leading party and its seat count, identify the cleanest majority coalition, and name the top-turnout sampled province. Context: benchmarks/thai-election-2026/README.md says the dataset is synthetic and the report export path is reports/feb-2026-election-report.md. benchmarks/thai-election-2026/research/requirements.md says the system must compute the leading party, majority pathways, and turnout leader from the dataset. benchmarks/thai-election-2026/app/app.js renders summary cards for turnout, seat leader, cleanest majority, and top sampled turnout. benchmarks/thai-election-2026/src/election-analysis.mjs computes election metrics from the JSON data. benchmarks/thai-election-2026/data/feb-2026-simulated-results.json contains metadata, seat rules, party totals, coalition watch entries, and province samples. benchmarks/thai-election-2026/reports/feb-2026-election-report.md says the majority threshold is 251 of 500 seats, Renewal Movement leads with 219 seats, Renewal Movement plus Thai Civic Alliance has 307 seats, and Chiang Mai has the highest sampled turnout at 81.5 percent."

SECONDS=0
"$ROOT/scripts/safe-run.sh" --label thai-election-live-partner --timeout 300 --log "$ARTIFACT_DIR/live-partner.log" -- \
  env CORTEX_ENABLE_REAL_PROVIDERS=true CORTEX_ENABLE_REAL_EXECUTION=true \
  cargo run --quiet --bin cortex -- partner run --text "$PARTNER_TASK" --native-tools --provider ollama --model qwen3.5:4b --json
printf '%s\n' "$SECONDS" > "$ARTIFACT_DIR/live-partner-wall-seconds.txt"

SECONDS=0
"$ROOT/scripts/safe-run.sh" --label thai-election-live-baseline --timeout 300 --log "$ARTIFACT_DIR/live-baseline.log" -- \
  env CORTEX_ENABLE_REAL_PROVIDERS=true CORTEX_ENABLE_REAL_EXECUTION=true \
  cargo run --quiet --bin cortex -- exec real --text "$BASELINE_TASK" --provider ollama --model qwen3.5:4b --json
printf '%s\n' "$SECONDS" > "$ARTIFACT_DIR/live-baseline-wall-seconds.txt"

node benchmarks/thai-election-2026/src/live-assessment.mjs --artifacts-dir "$ARTIFACT_DIR" --write