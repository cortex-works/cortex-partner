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
        echo "ERROR: CORTEX_CLI_ENGINE_ID must be set when CORTEX_RUN_CLI_ENGINE_PROMPT=true"
        exit 1
    elif ! echo "$LIST_OUTPUT" | grep -q "${CORTEX_CLI_ENGINE_ID}"; then
        echo "WARN: selected engine ${CORTEX_CLI_ENGINE_ID} is not configured; skipping prompt run"
    else
        PROJECT_ROOT="${CORTEX_CLI_ENGINE_PROJECT_ROOT:-}"
        if [[ -z "$PROJECT_ROOT" ]]; then
            PROJECT_ROOT="$TMPDIR/smoke-project"
            echo "WARN: CORTEX_CLI_ENGINE_PROJECT_ROOT not set; using isolated temp root: $PROJECT_ROOT"
        fi
        mkdir -p "$PROJECT_ROOT"
        printf 'cli-engine smoke fixture\n' > "$PROJECT_ROOT/README.md"

        if ! git -C "$PROJECT_ROOT" rev-parse --is-inside-work-tree >/dev/null 2>&1; then
            if [[ "$PROJECT_ROOT" == "$TMPDIR"/* ]]; then
                git -C "$PROJECT_ROOT" init >/dev/null
            else
                echo "ERROR: CORTEX_CLI_ENGINE_PROJECT_ROOT must be a clean git repo or omitted for isolated temp validation"
                exit 1
            fi
        fi

        GIT_STATUS_BEFORE="$(git -C "$PROJECT_ROOT" status --porcelain)"
        if [[ -n "$GIT_STATUS_BEFORE" ]]; then
            echo "ERROR: CORTEX_CLI_ENGINE_PROJECT_ROOT must be clean before prompt validation"
            echo "$GIT_STATUS_BEFORE"
            exit 1
        fi

        TIMEOUT_MS="${CORTEX_CLI_ENGINE_PROMPT_TIMEOUT_MS:-15000}"
        echo "-- validate run: ${CORTEX_CLI_ENGINE_ID}"
        VALIDATE_OUTPUT=$(
            $BIN cli-engine validate \
                --engine-id "$CORTEX_CLI_ENGINE_ID" \
                --prompt \
                --text "smoke prompt" \
                --project-root "$PROJECT_ROOT" \
                --timeout-ms "$TIMEOUT_MS" \
                2>&1 || true
        )
        echo "$VALIDATE_OUTPUT"
        echo "$VALIDATE_OUTPUT" | grep -q "^engine_id: ${CORTEX_CLI_ENGINE_ID}$"
        echo "$VALIDATE_OUTPUT" | grep -q "^validation_level: "

        REPORT_OUTPUT=$($BIN cli-engine validation-report --engine-id "$CORTEX_CLI_ENGINE_ID" 2>&1 || true)
        echo "$REPORT_OUTPUT"
        echo "$REPORT_OUTPUT" | grep -q "^engine_id: ${CORTEX_CLI_ENGINE_ID}$"
        echo "$REPORT_OUTPUT" | grep -q "^validation_level: "

        GIT_STATUS_AFTER="$(git -C "$PROJECT_ROOT" status --porcelain)"
        if [[ "$GIT_STATUS_BEFORE" != "$GIT_STATUS_AFTER" ]]; then
            if [[ "${CORTEX_ALLOW_CLI_ENGINE_MUTATION:-false}" == "true" ]]; then
                echo "WARN: repository mutation detected but override is enabled"
            else
                echo "ERROR: repository mutation detected during CLI engine validation"
                echo "before:"
                echo "$GIT_STATUS_BEFORE"
                echo "after:"
                echo "$GIT_STATUS_AFTER"
                exit 1
            fi
        fi
    fi
fi

echo "=== CLI engine smoke test passed ==="
