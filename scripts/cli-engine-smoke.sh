#!/usr/bin/env bash
set -euo pipefail

if [[ "${CORTEX_ENABLE_CLI_ENGINE_SMOKE:-false}" != "true" ]]; then
    echo "SKIP: cli-engine smoke disabled"
    exit 0
fi

echo "=== CLI Engine Smoke Test ==="

cargo build --release --bin cortex >/dev/null

BIN="$(pwd)/target/release/cortex"
TMPDIR=$(mktemp -d)
trap 'rm -rf "$TMPDIR"' EXIT

LIST_OUTPUT="$($BIN cli-engine list 2>&1)"
echo "$LIST_OUTPUT"

DOCTOR_OUTPUT="$($BIN cli-engine doctor 2>&1)"
echo "$DOCTOR_OUTPUT"

ENGINE_MATRIX="${CORTEX_CLI_ENGINE_MATRIX:-gemini_cli opencode_cli aider_cli}"
for engine in $ENGINE_MATRIX; do
    echo "-- probe: $engine"
    PROBE_OUTPUT="$($BIN cli-engine probe "$engine" 2>&1 || true)"
    echo "$PROBE_OUTPUT"
    echo "$PROBE_OUTPUT" | grep -q "^engine_id: ${engine}$"
    echo "$PROBE_OUTPUT" | grep -q "^available: "
    echo "$PROBE_OUTPUT" | grep -q "^version: "
    echo "$PROBE_OUTPUT" | grep -q "^safety_status: "
    echo "$PROBE_OUTPUT" | grep -q "^latency_ms: "
done

if [[ "${CORTEX_RUN_CLI_ENGINE_PROMPT:-false}" == "true" ]]; then
    if [[ -z "${CORTEX_CLI_ENGINE_ID:-}" ]]; then
        echo "WARN: CORTEX_CLI_ENGINE_ID not set; skipping prompt run"
    elif ! echo "$LIST_OUTPUT" | grep -q "${CORTEX_CLI_ENGINE_ID}"; then
        echo "WARN: selected engine ${CORTEX_CLI_ENGINE_ID} is not configured; skipping prompt run"
    else
        PROJECT_ROOT="${CORTEX_CLI_ENGINE_PROJECT_ROOT:-$TMPDIR/smoke-project}"
        mkdir -p "$PROJECT_ROOT"
        printf 'cli-engine smoke fixture\n' > "$PROJECT_ROOT/README.md"

        GIT_STATUS_BEFORE=""
        REPO_MUTATION_CHECK=false
        if git -C "$PROJECT_ROOT" rev-parse --is-inside-work-tree >/dev/null 2>&1; then
            REPO_MUTATION_CHECK=true
            GIT_STATUS_BEFORE="$(git -C "$PROJECT_ROOT" status --porcelain)"
        fi

        TIMEOUT_MS="${CORTEX_CLI_ENGINE_PROMPT_TIMEOUT_MS:-15000}"
        echo "-- prompt run: ${CORTEX_CLI_ENGINE_ID}"
        RUN_OUTPUT=$( 
            $BIN cli-engine run \
                --engine-id "$CORTEX_CLI_ENGINE_ID" \
                --text "smoke prompt" \
                --project-root "$PROJECT_ROOT" \
                --timeout-ms "$TIMEOUT_MS" \
                2>&1 || true
        )
        echo "$RUN_OUTPUT"
        echo "$RUN_OUTPUT" | grep -q "^engine_id: ${CORTEX_CLI_ENGINE_ID}$"
        echo "$RUN_OUTPUT" | grep -q "^status: "

        if [[ "$REPO_MUTATION_CHECK" == "true" ]]; then
            GIT_STATUS_AFTER="$(git -C "$PROJECT_ROOT" status --porcelain)"
            if [[ "$GIT_STATUS_BEFORE" != "$GIT_STATUS_AFTER" ]]; then
                if [[ "${CORTEX_ALLOW_CLI_ENGINE_MUTATION:-false}" == "true" ]]; then
                    echo "WARN: repository mutation detected but override is enabled"
                else
                    echo "ERROR: repository mutation detected during CLI engine run"
                    echo "before:"
                    echo "$GIT_STATUS_BEFORE"
                    echo "after:"
                    echo "$GIT_STATUS_AFTER"
                    exit 1
                fi
            fi
        fi
    fi
fi

echo "=== CLI engine smoke test passed ==="
