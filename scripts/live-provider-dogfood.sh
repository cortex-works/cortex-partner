#!/usr/bin/env bash
set -euo pipefail

PASS=0
FAIL=0
SKIP=0

pass() { echo "  PASS: $1"; PASS=$((PASS+1)); }
fail() { echo "  FAIL: $1"; FAIL=$((FAIL+1)); }
skip() { echo "  SKIP: $1"; SKIP=$((SKIP+1)); }

canonical_provider() {
  case "$1" in
    ollama) echo "ollama_local" ;;
    *) echo "$1" ;;
  esac
}

provider_model() {
  case "$1" in
    ollama) echo "qwen3.5:4b" ;;
    groq) echo "llama-3.3-70b-versatile" ;;
    cerebras) echo "gpt-oss-120b" ;;
    gemini) echo "gemini-2.5-flash-lite" ;;
    openrouter) echo "meta-llama/llama-3.2-3b-instruct:free" ;;
    *) return 1 ;;
  esac
}

provider_key_present() {
  case "$1" in
    ollama) return 0 ;;
    groq) [[ -n "${GROQ_API_KEY:-}" ]] ;;
    cerebras) [[ -n "${CEREBRAS_API_KEY:-}" ]] ;;
    gemini) [[ -n "${GEMINI_API_KEY:-}" ]] ;;
    openrouter) [[ -n "${OPENROUTER_API_KEY:-}" ]] ;;
    *) return 1 ;;
  esac
}

echo "=== Live Provider Dogfood ==="
BIN="cargo run --quiet --bin cortex --"
TASK="${CORTEX_LIVE_PROVIDER_DOGFOOD_TASK:-Use project.git.status, then summarize the repository state in one short sentence.}"

if [[ "${CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD:-}" != "true" ]]; then
  echo "live-provider-dogfood: SKIP (set CORTEX_ENABLE_LIVE_PROVIDER_DOGFOOD=true to run)"
  exit 0
fi

if [[ "${CORTEX_ENABLE_REAL_PROVIDERS:-}" != "true" ]]; then
  echo "live-provider-dogfood: SKIP (set CORTEX_ENABLE_REAL_PROVIDERS=true)"
  exit 0
fi

if [[ "${CORTEX_ENABLE_REAL_EXECUTION:-}" != "true" ]]; then
  echo "live-provider-dogfood: SKIP (set CORTEX_ENABLE_REAL_EXECUTION=true)"
  exit 0
fi

for provider in ollama groq cerebras gemini openrouter; do
  model="$(provider_model "$provider")"
  probe_provider="$(canonical_provider "$provider")"

  if ! provider_key_present "$provider"; then
    skip "$provider not configured"
    continue
  fi

  if [[ "$provider" == "ollama" ]]; then
    if ! command -v ollama >/dev/null 2>&1; then
      skip "ollama binary missing"
      continue
    fi
    if ! ollama list 2>/dev/null | grep -q "$model"; then
      skip "ollama model $model not installed"
      continue
    fi
  fi

  echo "--- $provider / $model ---"

  probe_output="$($BIN provider probe --provider "$probe_provider" --model "$model" 2>&1 || true)"
  if echo "$probe_output" | grep -q "status: ok"; then
    pass "$provider probe"
  else
    fail "$provider probe"
    continue
  fi

  run_output="$($BIN partner run --text "$TASK" --native-tools --provider "$provider" --model "$model" 2>&1 || true)"
  if echo "$run_output" | grep -q "final_answer:"; then
    pass "$provider native loop"
  else
    fail "$provider native loop"
  fi
done

echo ""
echo "=== Live Provider Dogfood: $PASS passed, $FAIL failed, $SKIP skipped ==="
[[ "$FAIL" -eq 0 ]]