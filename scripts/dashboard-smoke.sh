#!/usr/bin/env bash
set -euo pipefail

echo "=== Dashboard API Smoke Test ==="

if [ "${CORTEX_ENABLE_DASHBOARD_SMOKE:-false}" != "true" ]; then
    echo "SKIP: set CORTEX_ENABLE_DASHBOARD_SMOKE=true to run dashboard API smoke"
    exit 0
fi

cargo build --release --bin cortex >/dev/null

BIN="$(pwd)/target/release/cortex"
TMPDIR=$(mktemp -d)
PORT="${CORTEX_DASHBOARD_SMOKE_PORT:-8787}"
HOST="127.0.0.1"
SECRET_LITERAL="SECRET_SHOULD_NOT_APPEAR"

cleanup() {
    if [ -n "${SERVER_PID:-}" ] && kill -0 "$SERVER_PID" 2>/dev/null; then
        kill "$SERVER_PID" >/dev/null 2>&1 || true
        wait "$SERVER_PID" 2>/dev/null || true
    fi
    rm -rf "$TMPDIR"
}
trap cleanup EXIT

export CORTEX_DATA_DIR="$TMPDIR"
export OPENROUTER_API_KEY="$SECRET_LITERAL"

echo "--- dashboard routes ---"
ROUTES_OUTPUT=$($BIN dashboard routes)
echo "$ROUTES_OUTPUT"
echo "$ROUTES_OUTPUT" | grep -q '^GET /api/status$'
echo "$ROUTES_OUTPUT" | grep -q '^POST /api/cli-engines/probe$'
echo "PASS: dashboard routes"

echo "--- starting dashboard server ---"
"$BIN" dashboard serve --host "$HOST" --port "$PORT" >"$TMPDIR/dashboard-server.log" 2>&1 &
SERVER_PID=$!

wait_for_server() {
    local url="$1"
    local retries=50
    while [ "$retries" -gt 0 ]; do
        if curl -sS "$url" >/dev/null 2>&1; then
            return 0
        fi
        retries=$((retries - 1))
        sleep 0.2
    done
    echo "FAIL: dashboard server did not become ready"
    echo "--- server log ---"
    cat "$TMPDIR/dashboard-server.log"
    exit 1
}

request_json() {
    local method="$1"
    local path="$2"
    local body="${3:-}"
    local response
    if [ -n "$body" ]; then
        response=$(curl -sS -X "$method" -H 'content-type: application/json' -d "$body" "http://$HOST:$PORT$path" -w '\n%{http_code}')
    else
        response=$(curl -sS -X "$method" "http://$HOST:$PORT$path" -w '\n%{http_code}')
    fi

    RESPONSE_BODY=$(echo "$response" | sed '$d')
    RESPONSE_CODE=$(echo "$response" | tail -n 1)
}

assert_contains() {
    local haystack="$1"
    local needle="$2"
    if ! printf '%s' "$haystack" | grep -F -q "$needle"; then
        echo "FAIL: expected response to contain: $needle"
        echo "Response body: $haystack"
        exit 1
    fi
}

assert_code() {
    local expected="$1"
    if [ "$RESPONSE_CODE" != "$expected" ]; then
        echo "FAIL: expected status $expected but got $RESPONSE_CODE"
        echo "Response body: $RESPONSE_BODY"
        exit 1
    fi
}

assert_no_secret_in_response() {
    if printf '%s' "$RESPONSE_BODY" | grep -F -q "$SECRET_LITERAL"; then
        echo "FAIL: secret literal leaked in response body"
        echo "Response body: $RESPONSE_BODY"
        exit 1
    fi
}

wait_for_server "http://$HOST:$PORT/api/status"

echo "--- GET endpoints ---"
for path in \
    /api/status \
    /api/config/status \
    /api/providers \
    /api/cli-engines \
    /api/cli-engines/validations \
    /api/tools \
    /api/partners \
    /api/arena/runs \
    /api/council/plans \
    /api/benchmarks/partners \
    /api/benchmarks/compare?task_role=coding \
    /api/cache/status
 do
    request_json GET "$path"
    assert_code 200
    assert_contains "$RESPONSE_BODY" '"ok":true'
    assert_no_secret_in_response

    if [ "$path" = "/api/cli-engines" ]; then
        if printf '%s' "$RESPONSE_BODY" | grep -F -q '"prompt_execution":true'; then
            echo "FAIL: GET /api/cli-engines should not imply prompt execution"
            echo "Response body: $RESPONSE_BODY"
            exit 1
        fi
    fi

    if [ "$path" = "/api/cache/status" ]; then
        assert_contains "$RESPONSE_BODY" '"lancedb_semantic_memory":"optional_future"'
        assert_contains "$RESPONSE_BODY" '"memory_cache"'
        assert_contains "$RESPONSE_BODY" '"sqlite_kv_cache"'
        assert_contains "$RESPONSE_BODY" '"enabled":true'
    fi

    echo "PASS: GET $path"
done

echo "--- POST /api/config/validate ---"
request_json POST /api/config/validate '{}'
assert_code 200
assert_contains "$RESPONSE_BODY" '"ok":true'
assert_contains "$RESPONSE_BODY" '"provider_config_loaded"'
assert_no_secret_in_response
echo "PASS: POST /api/config/validate"

echo "--- POST /api/cli-engines/probe ---"
request_json POST /api/cli-engines/probe '{"engine_id":"gemini_cli"}'
assert_code 200
assert_contains "$RESPONSE_BODY" '"ok":true'
assert_contains "$RESPONSE_BODY" '"prompt_execution":false'
assert_no_secret_in_response
echo "PASS: POST /api/cli-engines/probe"

echo "--- POST /api/cli-engines/probe (missing engine) ---"
request_json POST /api/cli-engines/probe '{"engine_id":"__missing_engine__"}'
if [ "$RESPONSE_CODE" != "404" ] && [ "$RESPONSE_CODE" != "400" ]; then
    echo "FAIL: expected 404 or 400 for missing engine, got $RESPONSE_CODE"
    echo "Response body: $RESPONSE_BODY"
    exit 1
fi
assert_contains "$RESPONSE_BODY" '"ok":false'
assert_no_secret_in_response
echo "PASS: POST /api/cli-engines/probe missing engine"

echo "--- POST /api/cache/refresh ---"
request_json POST /api/cache/refresh '{}'
assert_code 200
assert_contains "$RESPONSE_BODY" '"ok":true'
assert_contains "$RESPONSE_BODY" '"memory_cleared":true'
assert_contains "$RESPONSE_BODY" '"sqlite_expired_purged"'
assert_contains "$RESPONSE_BODY" '"refreshed_at"'
assert_no_secret_in_response
echo "PASS: POST /api/cache/refresh"

echo "--- GET /api/cache/status after refresh shows reset ---"
request_json GET /api/cache/status
assert_code 200
assert_contains "$RESPONSE_BODY" '"lancedb_semantic_memory":"optional_future"'
assert_no_secret_in_response
echo "PASS: GET /api/cache/status after refresh"

echo "--- GET /api/setup/providers ---"
request_json GET /api/setup/providers
assert_code 200
assert_contains "$RESPONSE_BODY" '"ok":true'
assert_contains "$RESPONSE_BODY" '"providers"'
assert_contains "$RESPONSE_BODY" '"summary"'
assert_no_secret_in_response
echo "PASS: GET /api/setup/providers"

echo "--- GET /api/setup/cli-engines ---"
request_json GET /api/setup/cli-engines
assert_code 200
assert_contains "$RESPONSE_BODY" '"ok":true'
assert_contains "$RESPONSE_BODY" '"engines"'
assert_contains "$RESPONSE_BODY" '"summary"'
assert_no_secret_in_response
if printf '%s' "$RESPONSE_BODY" | grep -F -q '"prompt_execution":true'; then
    echo "FAIL: GET /api/setup/cli-engines must not report prompt_execution true"
    exit 1
fi
echo "PASS: GET /api/setup/cli-engines"

echo "--- POST /api/setup/config/validate ---"
request_json POST /api/setup/config/validate '{}'
assert_code 200
assert_contains "$RESPONSE_BODY" '"ok":true'
assert_contains "$RESPONSE_BODY" '"provider_config_loaded"'
assert_contains "$RESPONSE_BODY" '"cli_engine_config_loaded"'
assert_contains "$RESPONSE_BODY" '"updated_cache_namespaces"'
assert_no_secret_in_response
echo "PASS: POST /api/setup/config/validate"

echo "--- POST /api/setup/cache/refresh ---"
request_json POST /api/setup/cache/refresh '{}'
assert_code 200
assert_contains "$RESPONSE_BODY" '"ok":true'
assert_contains "$RESPONSE_BODY" '"memory_cleared":true'
assert_contains "$RESPONSE_BODY" '"updated_cache_namespaces"'
assert_no_secret_in_response
echo "PASS: POST /api/setup/cache/refresh"

echo "--- POST /api/benchmarks/recommend ---"
request_json POST /api/benchmarks/recommend '{"task_summary":"Summarize a harmless build log","task_role_hint":"summarization","privacy_mode":"any","max_partners":2}'
assert_code 200
assert_contains "$RESPONSE_BODY" '"ok":true'
assert_contains "$RESPONSE_BODY" '"classification"'
assert_contains "$RESPONSE_BODY" '"selected_partners"'
assert_no_secret_in_response
if printf '%s' "$RESPONSE_BODY" | grep -F -q '"prompt_execution":true'; then
    echo "FAIL: benchmark recommend must not report prompt_execution true"
    exit 1
fi
echo "PASS: POST /api/benchmarks/recommend"

echo "--- POST /api/matchmaker/plan ---"
request_json POST /api/matchmaker/plan '{"task_summary":"review a harmless patch","mode":"auto","privacy_mode":"any","max_partners":3,"prefer_cheap":false,"require_tools":false}'
assert_code 200
assert_contains "$RESPONSE_BODY" '"ok":true'
assert_contains "$RESPONSE_BODY" '"dry_run":true'
assert_contains "$RESPONSE_BODY" '"strategy"'
assert_contains "$RESPONSE_BODY" '"selected_partners"'
assert_contains "$RESPONSE_BODY" '"prompt_execution":false'
assert_no_secret_in_response
if printf '%s' "$RESPONSE_BODY" | grep -F -q '"prompt_execution":true'; then
    echo "FAIL: matchmaker plan must not report prompt_execution true"
    exit 1
fi
echo "PASS: POST /api/matchmaker/plan"

echo "--- POST /api/matchmaker/plan local_only fallback ---"
request_json POST /api/matchmaker/plan '{"task_summary":"privacy-only preview","mode":"auto","privacy_mode":"local_only","max_partners":2,"prefer_cheap":false,"require_tools":false}'
assert_code 200
assert_contains "$RESPONSE_BODY" '"dry_run":true'
assert_contains "$RESPONSE_BODY" '"prompt_execution":false'
assert_contains "$RESPONSE_BODY" '"strategy":"fallback"'
assert_contains "$RESPONSE_BODY" '"fallback_message"'
assert_contains "$RESPONSE_BODY" '"rejected_partners"'
assert_contains "$RESPONSE_BODY" 'No local_only partners matched constraints'
assert_no_secret_in_response
echo "PASS: POST /api/matchmaker/plan local_only fallback"

echo "--- POST /api/matchmaker/plan require_tools over prefer_cheap ---"
request_json POST /api/matchmaker/plan '{"task_summary":"run tool-assisted diagnostics","mode":"mixed","privacy_mode":"any","max_partners":2,"prefer_cheap":true,"require_tools":true}'
assert_code 200
assert_contains "$RESPONSE_BODY" '"dry_run":true'
assert_contains "$RESPONSE_BODY" '"prompt_execution":false'
assert_contains "$RESPONSE_BODY" '"selected_partners"'
assert_contains "$RESPONSE_BODY" 'require_tools was prioritized over prefer_cheap'
if printf '%s' "$RESPONSE_BODY" | grep -F -q '"strategy":"fallback"'; then
    assert_contains "$RESPONSE_BODY" '"fallback_message"'
elif printf '%s' "$RESPONSE_BODY" | grep -F -q '"strategy":"specialist_split"'; then
    :
else
    echo "FAIL: expected require_tools preview strategy to be fallback or specialist_split"
    echo "Response body: $RESPONSE_BODY"
    exit 1
fi
assert_no_secret_in_response
if printf '%s' "$RESPONSE_BODY" | grep -F -q '"execute":true'; then
    echo "FAIL: matchmaker preview should not include execute=true indicators"
    exit 1
fi
echo "PASS: POST /api/matchmaker/plan require_tools over prefer_cheap"

echo "--- POST /api/matchmaker/plan secret not leaked ---"
request_json POST /api/matchmaker/plan "{\"task_summary\":\"${SECRET_LITERAL} do something\",\"mode\":\"auto\"}"
assert_code 200
assert_no_secret_in_response
echo "PASS: POST /api/matchmaker/plan secret redaction"

echo "--- POST /api/matchmaker/create-plan without confirm returns 400 ---"
request_json POST /api/matchmaker/create-plan '{"task_summary":"create without confirm","confirm_create":false}'
assert_code 400
echo "PASS: POST /api/matchmaker/create-plan without confirm returns 400"

echo "--- POST /api/matchmaker/create-plan with confirm creates plan ---"
request_json POST /api/matchmaker/create-plan "{\"task_summary\":\"smoke test create plan\",\"confirm_create\":true}"
assert_code 200
assert_contains "$RESPONSE_BODY" '"ok":true'
assert_contains "$RESPONSE_BODY" '"plan_id"'
assert_contains "$RESPONSE_BODY" '"status":"planned"'
assert_contains "$RESPONSE_BODY" '"prompt_execution":false'
assert_no_secret_in_response
CREATED_PLAN_ID=$(printf '%s' "$RESPONSE_BODY" | grep -o '"plan_id":"[^"]*"' | cut -d'"' -f4)
echo "PASS: POST /api/matchmaker/create-plan (plan_id=$CREATED_PLAN_ID)"

echo "--- GET /api/matchmaker/plans ---"
request_json GET /api/matchmaker/plans
assert_code 200
assert_contains "$RESPONSE_BODY" '"ok":true'
assert_contains "$RESPONSE_BODY" '"plans"'
assert_no_secret_in_response
echo "PASS: GET /api/matchmaker/plans"

echo "--- GET /api/matchmaker/plans/{plan_id} ---"
request_json GET "/api/matchmaker/plans/$CREATED_PLAN_ID"
assert_code 200
assert_contains "$RESPONSE_BODY" '"ok":true'
assert_contains "$RESPONSE_BODY" '"status":"planned"'
assert_no_secret_in_response
echo "PASS: GET /api/matchmaker/plans/{plan_id}"

echo "--- GET /api/matchmaker/plans/nonexistent returns 404 ---"
request_json GET /api/matchmaker/plans/mmp-nonexistent
assert_code 404
echo "PASS: GET /api/matchmaker/plans/nonexistent returns 404"

echo "--- POST /api/matchmaker/plans/{plan_id}/execute without confirm returns 400 ---"
request_json POST "/api/matchmaker/plans/$CREATED_PLAN_ID/execute" '{"confirm_execute":false,"execution_mode":"mock"}'
assert_code 400
echo "PASS: POST execute without confirm returns 400"

echo "--- POST /api/matchmaker/plans/{plan_id}/execute mock ---"
request_json POST "/api/matchmaker/plans/$CREATED_PLAN_ID/execute" '{"confirm_execute":true,"execution_mode":"mock"}'
assert_code 200
assert_contains "$RESPONSE_BODY" '"ok":true'
assert_contains "$RESPONSE_BODY" '"status":"done"'
assert_contains "$RESPONSE_BODY" '"execution_mode":"mock"'
assert_contains "$RESPONSE_BODY" '"prompt_execution":false'
assert_no_secret_in_response
echo "PASS: POST /api/matchmaker/plans/{plan_id}/execute mock"

echo "--- POST /api/matchmaker/plans/{plan_id}/execute configured returns not_enabled ---"
request_json POST /api/matchmaker/create-plan '{"task_summary":"configured exec smoke","confirm_create":true}'
assert_code 200
CONFIG_PLAN_ID=$(printf '%s' "$RESPONSE_BODY" | python3 -c "import sys,json; print(json.load(sys.stdin)['plan_id'])")
request_json POST "/api/matchmaker/plans/$CONFIG_PLAN_ID/execute" '{"confirm_execute":true,"execution_mode":"configured"}'
assert_code 200
assert_contains "$RESPONSE_BODY" '"status":"not_enabled"'
assert_no_secret_in_response
echo "PASS: POST execute configured returns not_enabled"

echo "--- POST /api/matchmaker/plans/{plan_id}/cancel on done plan returns 400 ---"
request_json POST "/api/matchmaker/plans/$CREATED_PLAN_ID/cancel" '{}'
assert_code 400
echo "PASS: POST cancel done plan returns 400"

echo "--- POST /api/matchmaker/create-plan secret not leaked ---"
request_json POST /api/matchmaker/create-plan "{\"task_summary\":\"${SECRET_LITERAL} secret task\",\"confirm_create\":true}"
assert_code 200
assert_no_secret_in_response
echo "PASS: POST /api/matchmaker/create-plan secret redaction"

echo "--- provider secret not in setup/providers response ---"
request_json GET /api/setup/providers
assert_code 200
if printf '%s' "$RESPONSE_BODY" | grep -F -q "$SECRET_LITERAL"; then
    echo "FAIL: secret literal leaked in /api/setup/providers response"
    exit 1
fi
echo "PASS: setup/providers secret redaction"

echo "--- unknown route returns JSON 404 ---"
request_json GET /api/not-a-route
assert_code 404
assert_contains "$RESPONSE_BODY" '"status":"not_found"'
assert_no_secret_in_response
echo "PASS: unknown route 404"

echo "--- provider endpoint does not leak env value ---"
request_json GET /api/providers
assert_code 200
if printf '%s' "$RESPONSE_BODY" | grep -F -q "$SECRET_LITERAL"; then
    echo "FAIL: secret literal leaked in /api/providers response"
    exit 1
fi
echo "PASS: provider secret redaction"

echo "=== Dashboard API Smoke Test PASSED ==="
