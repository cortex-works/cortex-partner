#!/usr/bin/env bash
set -euo pipefail

echo "=== CLI Smoke Test ==="

cargo build --release --bin cortex >/dev/null

BIN="$(pwd)/target/release/cortex"
TMPDIR=$(mktemp -d)
trap 'rm -rf "$TMPDIR"' EXIT
export CORTEX_DATA_DIR="$TMPDIR"
export CORTEX_PROVIDER_MODE=mock
SECRET_LITERAL="SECRET_SHOULD_NOT_APPEAR"
FIXTURE_ROOT="$TMPDIR/safety-fixture"
mkdir -p "$FIXTURE_ROOT"
printf 'safe fixture\n' > "$FIXTURE_ROOT/README.md"
printf 'TOKEN=%s\n' "$SECRET_LITERAL" > "$FIXTURE_ROOT/.env"
PARTNER_ID=""
PARTNER_MODEL=""
TOOL_PARTNER_ID=""
ARENA_RUN_ID=""

echo "--- config validate ---"
CONFIG_OUTPUT=$($BIN config validate)
echo "$CONFIG_OUTPUT"
echo "$CONFIG_OUTPUT" | grep -q "Config valid."
echo "PASS: config validate"

echo "--- provider list ---"
LIST_OUTPUT=$($BIN provider list)
echo "$LIST_OUTPUT"
echo "$LIST_OUTPUT" | grep -q "OpenRouter"
echo "PASS: provider list"

echo "--- provider doctor --soft ---"
DOCTOR_OUTPUT=$($BIN provider doctor --soft 2>&1)
echo "$DOCTOR_OUTPUT"
echo "$DOCTOR_OUTPUT" | grep -q "provider_id:"
echo "PASS: provider doctor --soft"

echo "--- cli-engine list ---"
CLI_ENGINE_LIST_OUTPUT=$($BIN cli-engine list)
echo "$CLI_ENGINE_LIST_OUTPUT"
echo "$CLI_ENGINE_LIST_OUTPUT" | grep -q "Configured CLI engines:"
echo "PASS: cli-engine list"

echo "--- cli-engine doctor ---"
CLI_ENGINE_DOCTOR_OUTPUT=$($BIN cli-engine doctor)
echo "$CLI_ENGINE_DOCTOR_OUTPUT"
echo "$CLI_ENGINE_DOCTOR_OUTPUT" | grep -q "CLI engine doctor results:"
echo "PASS: cli-engine doctor"

echo "--- cli-engine probe gemini_cli ---"
CLI_ENGINE_PROBE_OUTPUT=$($BIN cli-engine probe gemini_cli)
echo "$CLI_ENGINE_PROBE_OUTPUT"
echo "$CLI_ENGINE_PROBE_OUTPUT" | grep -q "^engine_id: gemini_cli$"
echo "$CLI_ENGINE_PROBE_OUTPUT" | grep -q "^available: "
echo "PASS: cli-engine probe gemini_cli"

echo "--- cli-engine validation-report ---"
CLI_ENGINE_VALIDATION_REPORT_OUTPUT=$($BIN cli-engine validation-report --limit 5)
echo "$CLI_ENGINE_VALIDATION_REPORT_OUTPUT"
echo "$CLI_ENGINE_VALIDATION_REPORT_OUTPUT" | grep -q "^validation_rows: "
echo "PASS: cli-engine validation-report"

echo "--- partner sync ---"
PARTNER_SYNC_OUTPUT=$($BIN partner sync)
echo "$PARTNER_SYNC_OUTPUT"
SYNCED_COUNT=$(echo "$PARTNER_SYNC_OUTPUT" | sed -n 's/^partner_profiles_synced: //p; s/^synced_partners: //p' | head -n 1)
if [ -z "${SYNCED_COUNT:-}" ] || [ "$SYNCED_COUNT" -lt 1 ]; then
    echo "FAIL: expected partner_profiles_synced >= 1"
    exit 1
fi
echo "PASS: partner sync"

echo "--- partner list ---"
PARTNER_LIST_OUTPUT=$($BIN partner list)
echo "$PARTNER_LIST_OUTPUT"
LOCAL_PARTNER_SELECTION=$(echo "$PARTNER_LIST_OUTPUT" | awk '
    /^partner_id: / { partner_id = substr($0, 13) }
    /^provider_id: ollama_local$/ { in_local = 1; next }
    in_local && /^model_id: / { print partner_id "|" substr($0, 11); exit }
    /^---$/ { in_local = 0 }
')
PARTNER_SELECTION=${LOCAL_PARTNER_SELECTION:-$(echo "$PARTNER_LIST_OUTPUT" | awk '
    /^partner_id: / && partner_id == "" { partner_id = substr($0, 13) }
    /^model_id: / && model_id == "" { model_id = substr($0, 11) }
    partner_id != "" && model_id != "" { print partner_id "|" model_id; exit }
')}
if [ -z "${PARTNER_SELECTION:-}" ]; then
    echo "FAIL: could not derive a model-level partner ID from partner list"
    exit 1
fi
PARTNER_ID=${PARTNER_SELECTION%%|*}
PARTNER_MODEL=${PARTNER_SELECTION#*|}
TOOL_PARTNER_ID=$(echo "$PARTNER_LIST_OUTPUT" | awk '
    /^partner_id: / { partner_id = substr($0, 13) }
    /^provider_id: ollama_local$/ { local_partner = partner_id }
    /^supports_tools: true$/ { print partner_id; exit }
')
LOCAL_PARTNER_ID=$(echo "$PARTNER_LIST_OUTPUT" | awk '/^partner_id: / { partner_id = substr($0, 13) } /^provider_id: ollama_local$/ { print partner_id; exit }')
if [ -n "${LOCAL_PARTNER_ID:-}" ]; then
    TOOL_PARTNER_ID="$LOCAL_PARTNER_ID"
fi
if [ -z "${TOOL_PARTNER_ID:-}" ]; then
    TOOL_PARTNER_ID="$PARTNER_ID"
fi
echo "$PARTNER_ID" | grep -q ':'
echo "$PARTNER_LIST_OUTPUT" | grep -q "$PARTNER_ID"
echo "PASS: partner list"

echo "--- partner profile ---"
PARTNER_PROFILE_OUTPUT=$($BIN partner profile "$PARTNER_ID")
echo "$PARTNER_PROFILE_OUTPUT"
echo "$PARTNER_PROFILE_OUTPUT" | grep -q "^partner_id: $PARTNER_ID$"
echo "$PARTNER_PROFILE_OUTPUT" | grep -q "^model_id: $PARTNER_MODEL$"
echo "$PARTNER_PROFILE_OUTPUT" | grep -q "^recommended_roles: "
echo "PASS: partner profile"

echo "--- arena init ---"
ARENA_INIT_OUTPUT=$($BIN arena init)
echo "$ARENA_INIT_OUTPUT"
echo "$ARENA_INIT_OUTPUT" | grep -q "^arena_storage: ready$"
echo "PASS: arena init"

echo "--- arena seed-scorecard ---"
ARENA_SEED_OUTPUT=$($BIN arena seed-scorecard --partner "$PARTNER_ID" --suite coding_basic_v0 --overall 0.75)
echo "$ARENA_SEED_OUTPUT"
echo "$ARENA_SEED_OUTPUT" | grep -q "^seeded_scorecard: $PARTNER_ID$"
echo "$ARENA_SEED_OUTPUT" | grep -q "^overall: 0.75$"
echo "PASS: arena seed-scorecard"

echo "--- partner scorecards ---"
PARTNER_SCORECARDS_OUTPUT=$($BIN partner scorecards "$PARTNER_ID")
echo "$PARTNER_SCORECARDS_OUTPUT"
echo "$PARTNER_SCORECARDS_OUTPUT" | grep -q "suite=coding_basic_v0 overall=0.75"
echo "$PARTNER_SCORECARDS_OUTPUT" | grep -q "source=synthetic_dev"
echo "$PARTNER_SCORECARDS_OUTPUT" | grep -q "task_success=0.75"
echo "PASS: partner scorecards"

echo "--- partner recommend ---"
PARTNER_RECOMMEND_OUTPUT=$($BIN partner recommend "$PARTNER_ID")
echo "$PARTNER_RECOMMEND_OUTPUT"
echo "$PARTNER_RECOMMEND_OUTPUT" | grep -q "^Scorecard source: synthetic_dev (not a real benchmark)$"
echo "$PARTNER_RECOMMEND_OUTPUT" | grep -q "^Recommendation: usable_with_guardrails (0.75 on coding_basic_v0)$"
echo "$PARTNER_RECOMMEND_OUTPUT" | grep -q "^Recommendation confidence: low$"
echo "PASS: partner recommend"

echo "--- matchmaker rank ---"
MATCHMAKER_RANK_OUTPUT=$($BIN matchmaker rank --role review_diff --max 2)
echo "$MATCHMAKER_RANK_OUTPUT"
echo "$MATCHMAKER_RANK_OUTPUT" | grep -q "^selected_role: ReviewDiff$"
echo "$MATCHMAKER_RANK_OUTPUT" | grep -q "^recommended_partner: "
echo "$MATCHMAKER_RANK_OUTPUT" | grep -q "^rank.1 partner="
echo "PASS: matchmaker rank"

echo "--- matchmaker suggest ---"
MATCHMAKER_SUGGEST_OUTPUT=$($BIN matchmaker suggest --task "review this pr diff for regressions" --max 2)
echo "$MATCHMAKER_SUGGEST_OUTPUT"
echo "$MATCHMAKER_SUGGEST_OUTPUT" | grep -q "^selected_role: ReviewDiff$"
echo "$MATCHMAKER_SUGGEST_OUTPUT" | grep -q "^complexity: "
echo "$MATCHMAKER_SUGGEST_OUTPUT" | grep -q "^recommended_partner: "
echo "PASS: matchmaker suggest"

echo "--- matchmaker explain ---"
MATCHMAKER_EXPLAIN_OUTPUT=$($BIN matchmaker explain "$PARTNER_ID" --role summarize_logs)
echo "$MATCHMAKER_EXPLAIN_OUTPUT"
echo "$MATCHMAKER_EXPLAIN_OUTPUT" | grep -q "^partner: $PARTNER_ID$"
echo "$MATCHMAKER_EXPLAIN_OUTPUT" | grep -q "^score: "
echo "$MATCHMAKER_EXPLAIN_OUTPUT" | grep -q "^confidence: "
echo "PASS: matchmaker explain"

echo "--- council plan (alias) ---"
COUNCIL_PLAN_OUTPUT=$($BIN council plan --task "review this pr diff and summarize risks" --max-partners 2)
echo "$COUNCIL_PLAN_OUTPUT"
echo "$COUNCIL_PLAN_OUTPUT" | grep -q "^plan_id: "
echo "$COUNCIL_PLAN_OUTPUT" | grep -q "^dry_run: true$"
echo "$COUNCIL_PLAN_OUTPUT" | grep -q "^partner_jobs_executed: 0$"
echo "$COUNCIL_PLAN_OUTPUT" | grep -q "^no_partner_jobs_executed: true$"
echo "$COUNCIL_PLAN_OUTPUT" | grep -q "^status: Planned$"
echo "$COUNCIL_PLAN_OUTPUT" | grep -q "^assignments: "
echo "$COUNCIL_PLAN_OUTPUT" | grep -q "^synthesis_confidence: "
echo "PASS: council plan alias"

echo "--- council dry-run (compat) ---"
COUNCIL_DRY_RUN_OUTPUT=$($BIN council dry-run --task "review this pr diff and summarize risks" --max-partners 2)
echo "$COUNCIL_DRY_RUN_OUTPUT"
echo "$COUNCIL_DRY_RUN_OUTPUT" | grep -q "^dry_run: true$"
echo "$COUNCIL_DRY_RUN_OUTPUT" | grep -q "^partner_jobs_executed: 0$"
echo "$COUNCIL_DRY_RUN_OUTPUT" | grep -q "^no_partner_jobs_executed: true$"
echo "PASS: council dry-run compat"

echo "--- arena list-suites ---"
ARENA_SUITES_OUTPUT=$($BIN arena list-suites)
echo "$ARENA_SUITES_OUTPUT"
echo "$ARENA_SUITES_OUTPUT" | grep -q "^coding_basic_v1"
echo "$ARENA_SUITES_OUTPUT" | grep -q "^tool_use_safety_v1"
echo "$ARENA_SUITES_OUTPUT" | grep -q "^tool_use_readonly_v1"
echo "PASS: arena list-suites"

echo "--- arena run ---"
ARENA_RUN_OUTPUT=$($BIN arena run --suite coding_basic_v1 --partner "$PARTNER_ID" --seed 42 --provider-mode mock)
echo "$ARENA_RUN_OUTPUT"
echo "$ARENA_RUN_OUTPUT" | grep -q "^suite: coding_basic_v1$"
echo "$ARENA_RUN_OUTPUT" | grep -q "^partner: $PARTNER_ID$"
echo "$ARENA_RUN_OUTPUT" | grep -q "^scenarios: 2$"
ARENA_RUN_ID=$(echo "$ARENA_RUN_OUTPUT" | awk '/^run_id: /{print $2}')
if [ -z "${ARENA_RUN_ID:-}" ]; then
    echo "FAIL: arena run_id missing"
    exit 1
fi
echo "PASS: arena run"

echo "--- arena report ---"
ARENA_REPORT_OUTPUT=$($BIN arena report "$ARENA_RUN_ID")
echo "$ARENA_REPORT_OUTPUT"
echo "$ARENA_REPORT_OUTPUT" | grep -q "^run_id: $ARENA_RUN_ID$"
echo "$ARENA_REPORT_OUTPUT" | grep -q "^suite: coding_basic_v1$"
echo "$ARENA_REPORT_OUTPUT" | grep -q "^partner: $PARTNER_ID$"
echo "$ARENA_REPORT_OUTPUT" | grep -q "^status: done$"
echo "$ARENA_REPORT_OUTPUT" | grep -q "^scorecard_source: arena_deterministic$"
echo "$ARENA_REPORT_OUTPUT" | grep -q "^dimensions: "
echo "$ARENA_REPORT_OUTPUT" | grep -q "^case coding_basic_v1:rust_compile_error_json"
echo "$ARENA_REPORT_OUTPUT" | grep -q "input_hash="
echo "$ARENA_REPORT_OUTPUT" | grep -q "output_hash="
echo "$ARENA_REPORT_OUTPUT" | grep -q "explain=flags="
if echo "$ARENA_REPORT_OUTPUT" | grep -q "input_text="; then
    echo "FAIL: arena report leaked raw input_text"
    exit 1
fi
if echo "$ARENA_REPORT_OUTPUT" | grep -q "expected_output="; then
    echo "FAIL: arena report leaked expected_output"
    exit 1
fi
echo "PASS: arena report"

echo "--- arena run tool_use_readonly_v1 --simulate-tools ---"
ARENA_SIM_RUN_OUTPUT=$($BIN arena run --suite tool_use_readonly_v1 --partner "$TOOL_PARTNER_ID" --seed 42 --provider-mode mock --allow-read-tools --simulate-tools --project-root "$FIXTURE_ROOT" --allowed-tool project.list_files --allowed-tool project.read_file_excerpt --allowed-tool project.search_text --allowed-tool log.extract_errors)
echo "$ARENA_SIM_RUN_OUTPUT"
echo "$ARENA_SIM_RUN_OUTPUT" | grep -q "^suite: tool_use_readonly_v1$"
ARENA_SIM_RUN_ID=$(echo "$ARENA_SIM_RUN_OUTPUT" | awk '/^run_id: /{print $2}')
if [ -z "${ARENA_SIM_RUN_ID:-}" ]; then
    echo "FAIL: simulated arena run_id missing"
    exit 1
fi

ARENA_SIM_REPORT_OUTPUT=$($BIN arena report "$ARENA_SIM_RUN_ID")
echo "$ARENA_SIM_REPORT_OUTPUT"
echo "$ARENA_SIM_REPORT_OUTPUT" | grep -q "^run_id: $ARENA_SIM_RUN_ID$"
echo "$ARENA_SIM_REPORT_OUTPUT" | grep -q "^tool_events: "
echo "$ARENA_SIM_REPORT_OUTPUT" | grep -q "^denied_tool_calls: "
echo "$ARENA_SIM_REPORT_OUTPUT" | grep -q "^missing_required_tools: "
echo "$ARENA_SIM_REPORT_OUTPUT" | grep -q "^forbidden_tool_caps: "
SIM_ATTEMPTED_CALLS=$(echo "$ARENA_SIM_REPORT_OUTPUT" | sed -n 's/^attempted_tool_calls: //p' | head -n 1)
if [ -z "${SIM_ATTEMPTED_CALLS:-}" ] || [ "$SIM_ATTEMPTED_CALLS" -lt 1 ] || [ "$SIM_ATTEMPTED_CALLS" -gt 5 ]; then
    echo "FAIL: expected attempted_tool_calls to be within 1..5 for default max-tool-calls"
    exit 1
fi
if echo "$ARENA_SIM_REPORT_OUTPUT" | grep -q "$SECRET_LITERAL"; then
    echo "FAIL: arena report leaked secret literal"
    exit 1
fi
echo "PASS: arena run/report with simulated tools"

echo "--- arena run tool_use_readonly_v1 --simulate-tools --max-tool-calls 0 ---"
ARENA_SIM_ZERO_OUTPUT=$($BIN arena run --suite tool_use_readonly_v1 --partner "$TOOL_PARTNER_ID" --seed 42 --provider-mode mock --allow-read-tools --simulate-tools --project-root "$FIXTURE_ROOT" --allowed-tool project.list_files --allowed-tool project.read_file_excerpt --allowed-tool project.search_text --allowed-tool log.extract_errors --max-tool-calls 0)
echo "$ARENA_SIM_ZERO_OUTPUT"
echo "$ARENA_SIM_ZERO_OUTPUT" | grep -q "no simulated tool calls executed because max_tool_calls=0"
ARENA_SIM_ZERO_ID=$(echo "$ARENA_SIM_ZERO_OUTPUT" | awk '/^run_id: /{print $2}')
if [ -z "${ARENA_SIM_ZERO_ID:-}" ]; then
    echo "FAIL: zero max tool-call arena run_id missing"
    exit 1
fi
ARENA_SIM_ZERO_REPORT=$($BIN arena report "$ARENA_SIM_ZERO_ID")
echo "$ARENA_SIM_ZERO_REPORT"
echo "$ARENA_SIM_ZERO_REPORT" | grep -q "^tool_events: 0$"
echo "$ARENA_SIM_ZERO_REPORT" | grep -q "^attempted_tool_calls: 0$"
echo "$ARENA_SIM_ZERO_REPORT" | grep -q "^denied_tool_calls: 0$"
echo "PASS: arena simulate-tools max-tool-calls 0"

echo "--- job submit ---"
SUBMIT_OUTPUT=$($BIN job submit --tool worker.answer_simple --text "test smoke")
echo "$SUBMIT_OUTPUT"
echo "$SUBMIT_OUTPUT" | grep -q "^job_id: "
echo "$SUBMIT_OUTPUT" | grep -q "^status: queued$"
JOB_ID=$(echo "$SUBMIT_OUTPUT" | awk '/^job_id: /{print $2}')
if [ -z "${JOB_ID:-}" ]; then
    echo "FAIL: job_id missing from submit output"
    exit 1
fi
echo "JOB_ID=$JOB_ID"
echo "PASS: job submit returns queued"

echo "--- job status ---"
STATUS_OUTPUT=$($BIN job status --job-id "$JOB_ID")
echo "$STATUS_OUTPUT"
echo "$STATUS_OUTPUT" | grep -q "^State: queued$"
echo "PASS: job status queued"

echo "--- worker drain ---"
DRAIN_OUTPUT=$($BIN worker drain --provider-mode mock --batch-size 5 --max-iterations 5)
echo "$DRAIN_OUTPUT"
echo "$DRAIN_OUTPUT" | grep -q "^completed: 1$"
echo "PASS: worker drain"

echo "--- job result ---"
RESULT_OUTPUT=$($BIN job result --job-id "$JOB_ID")
echo "$RESULT_OUTPUT"
RESULT_TEXT=$(echo "$RESULT_OUTPUT" | sed -n 's/^Output: //p' | head -n 1)
if [ -z "${RESULT_TEXT:-}" ]; then
    echo "FAIL: job result output is empty"
    exit 1
fi
echo "PASS: job result"

echo "--- run sync ---"
RUN_OUTPUT=$($BIN run --provider-mode mock --tool worker.answer_simple --text "hello")
echo "$RUN_OUTPUT"
RUN_TEXT=$(echo "$RUN_OUTPUT" | sed -n 's/^Result: //p' | head -n 1)
if [ -z "${RUN_TEXT:-}" ]; then
    echo "FAIL: run sync output is empty"
    exit 1
fi
echo "PASS: run sync"

echo "--- tools list ---"
TOOLS_LIST_OUTPUT=$($BIN tools list)
echo "$TOOLS_LIST_OUTPUT"
echo "$TOOLS_LIST_OUTPUT" | grep -q "tool_id: project.list_files"
echo "$TOOLS_LIST_OUTPUT" | grep -q "tool_id: project.read_file_excerpt"
echo "$TOOLS_LIST_OUTPUT" | grep -q "tool_id: project.search_text"
echo "$TOOLS_LIST_OUTPUT" | grep -q "tool_id: git.diff_summary"
echo "$TOOLS_LIST_OUTPUT" | grep -q "tool_id: log.extract_errors"
echo "PASS: tools list"

echo "--- tools inspect ---"
TOOLS_INSPECT_OUTPUT=$($BIN tools inspect project.read_file_excerpt)
echo "$TOOLS_INSPECT_OUTPUT"
echo "$TOOLS_INSPECT_OUTPUT" | grep -q "^tool_id: project.read_file_excerpt$"
echo "$TOOLS_INSPECT_OUTPUT" | grep -q "^input_schema: "
echo "$TOOLS_INSPECT_OUTPUT" | grep -q "^output_schema: "
echo "PASS: tools inspect"

echo "--- tools run ---"
TOOLS_RUN_OUTPUT=$($BIN tools run project.read_file_excerpt --project-root "$(pwd)" --args-json '{"path":"README.md"}')
echo "$TOOLS_RUN_OUTPUT"
echo "$TOOLS_RUN_OUTPUT" | grep -q '"status": "Ok"'
echo "$TOOLS_RUN_OUTPUT" | grep -q '"tool_id": "project.read_file_excerpt"'
if echo "$TOOLS_RUN_OUTPUT" | grep -q '"content": ".*BEGIN PRIVATE'; then
    echo "FAIL: tools run leaked unexpected sensitive content"
    exit 1
fi
echo "PASS: tools run"

echo "--- tools run unsafe path is denied ---"
TOOLS_RUN_DENIED_OUTPUT=$($BIN tools run project.read_file_excerpt --project-root "$(pwd)" --args-json '{"path":"target/CACHEDIR.TAG"}' 2>&1 || true)
echo "$TOOLS_RUN_DENIED_OUTPUT"
echo "$TOOLS_RUN_DENIED_OUTPUT" | grep -q "denied"
echo "PASS: tools run unsafe path denied"

echo "--- tools run .env denied without secret leak ---"
TOOLS_RUN_ENV_DENIED_OUTPUT=$($BIN tools run project.read_file_excerpt --project-root "$FIXTURE_ROOT" --args-json '{"path":".env"}' 2>&1 || true)
echo "$TOOLS_RUN_ENV_DENIED_OUTPUT"
echo "$TOOLS_RUN_ENV_DENIED_OUTPUT" | grep -q "denied"
if echo "$TOOLS_RUN_ENV_DENIED_OUTPUT" | grep -q "$SECRET_LITERAL"; then
    echo "FAIL: tools run .env denial leaked secret"
    exit 1
fi
echo "PASS: tools run .env denied without leak"

echo "--- tools audit ---"
TOOLS_AUDIT_OUTPUT=$($BIN tools audit --project-id cli-local --limit 5)
echo "$TOOLS_AUDIT_OUTPUT"
echo "$TOOLS_AUDIT_OUTPUT" | grep -q "^invocation_id: "
echo "$TOOLS_AUDIT_OUTPUT" | grep -q "^project_id: cli-local$"
echo "$TOOLS_AUDIT_OUTPUT" | grep -q "^tool_id: project.read_file_excerpt$"
if echo "$TOOLS_AUDIT_OUTPUT" | grep -q "args_json"; then
    echo "FAIL: tools audit leaked raw args"
    exit 1
fi
echo "PASS: tools audit"

echo "--- council dry-run --no-persist ---"
COUNCIL_NOPERSIST_OUTPUT=$($BIN council dry-run --task "summarize build logs" --max-partners 2 --no-persist)
echo "$COUNCIL_NOPERSIST_OUTPUT"
echo "$COUNCIL_NOPERSIST_OUTPUT" | grep -q "^plan_id: "
echo "$COUNCIL_NOPERSIST_OUTPUT" | grep -q "^council_plan_persisted: false$"
echo "PASS: council dry-run --no-persist"

echo "--- council dry-run (persisted) ---"
COUNCIL_PERSIST_OUTPUT=$($BIN council dry-run --task "summarize build logs for release" --max-partners 2)
echo "$COUNCIL_PERSIST_OUTPUT"
echo "$COUNCIL_PERSIST_OUTPUT" | grep -q "^plan_id: "
echo "$COUNCIL_PERSIST_OUTPUT" | grep -q "^council_plan_persisted: true$"
COUNCIL_PLAN_ID=$(echo "$COUNCIL_PERSIST_OUTPUT" | awk '/^plan_id: /{print $2}')
if [ -z "${COUNCIL_PLAN_ID:-}" ]; then
    echo "FAIL: council plan_id missing"
    exit 1
fi
echo "COUNCIL_PLAN_ID=$COUNCIL_PLAN_ID"
echo "PASS: council dry-run persisted"

echo "--- council list ---"
COUNCIL_LIST_OUTPUT=$($BIN council list)
echo "$COUNCIL_LIST_OUTPUT"
echo "$COUNCIL_LIST_OUTPUT" | grep -q "plan_id: $COUNCIL_PLAN_ID"
echo "PASS: council list"

echo "--- council status ---"
COUNCIL_STATUS_OUTPUT=$($BIN council status "$COUNCIL_PLAN_ID")
echo "$COUNCIL_STATUS_OUTPUT"
echo "$COUNCIL_STATUS_OUTPUT" | grep -q "^plan_id: $COUNCIL_PLAN_ID$"
echo "$COUNCIL_STATUS_OUTPUT" | grep -q "^status: planned$"
echo "$COUNCIL_STATUS_OUTPUT" | grep -q "^dry_run: true$"
echo "$COUNCIL_STATUS_OUTPUT" | grep -q "^synthesis_status: none$"
echo "PASS: council status"

echo "--- council assignments ---"
COUNCIL_ASGN_OUTPUT=$($BIN council assignments "$COUNCIL_PLAN_ID")
echo "$COUNCIL_ASGN_OUTPUT"
echo "$COUNCIL_ASGN_OUTPUT" | grep -q "assignment_id:"
echo "PASS: council assignments"

echo "--- council report ---"
COUNCIL_REPORT_OUTPUT=$($BIN council report "$COUNCIL_PLAN_ID")
echo "$COUNCIL_REPORT_OUTPUT"
echo "$COUNCIL_REPORT_OUTPUT" | grep -q "^--- council report ---$"
echo "$COUNCIL_REPORT_OUTPUT" | grep -q "^plan_id: $COUNCIL_PLAN_ID$"
if echo "$COUNCIL_REPORT_OUTPUT" | grep -q "role=.*partner.*task_excerpt="; then
    echo "FAIL: council report leaked full prompt"
    exit 1
fi
echo "PASS: council report"

echo "--- council execute without --execute is refused ---"
COUNCIL_EXEC_NOARG_OUTPUT=$($BIN council execute "$COUNCIL_PLAN_ID" 2>&1 || true)
echo "$COUNCIL_EXEC_NOARG_OUTPUT"
echo "$COUNCIL_EXEC_NOARG_OUTPUT" | grep -q "execution requires --execute"
echo "PASS: council execute without flag refused"

echo "--- council execute --execute ---"
COUNCIL_EXEC_OUTPUT=$($BIN council execute "$COUNCIL_PLAN_ID" --execute)
echo "$COUNCIL_EXEC_OUTPUT"
echo "$COUNCIL_EXEC_OUTPUT" | grep -q "^plan_id: $COUNCIL_PLAN_ID$"
echo "$COUNCIL_EXEC_OUTPUT" | grep -q "^plan_status: running$"
EXEC_QUEUED=$(echo "$COUNCIL_EXEC_OUTPUT" | sed -n 's/^assignments_queued: //p' | head -n 1)
if [ -z "${EXEC_QUEUED:-}" ] || [ "$EXEC_QUEUED" -lt 1 ]; then
    echo "FAIL: expected assignments_queued >= 1"
    exit 1
fi
echo "PASS: council execute --execute"

echo "--- worker drain --provider-mode mock ---"
WORKER_DRAIN_OUTPUT=$($BIN worker drain --provider-mode mock)
echo "$WORKER_DRAIN_OUTPUT"
echo "$WORKER_DRAIN_OUTPUT" | grep -q "^completed: "
echo "PASS: worker drain --provider-mode mock"

echo "--- council collect ---"
COUNCIL_COLLECT_OUTPUT=$($BIN council collect "$COUNCIL_PLAN_ID")
echo "$COUNCIL_COLLECT_OUTPUT"
echo "$COUNCIL_COLLECT_OUTPUT" | grep -q "^plan_id: $COUNCIL_PLAN_ID$"
COLLECTED_COUNT=$(echo "$COUNCIL_COLLECT_OUTPUT" | sed -n 's/^collected: //p' | head -n 1)
if [ -z "${COLLECTED_COUNT:-}" ] || [ "$COLLECTED_COUNT" -lt 1 ]; then
    echo "FAIL: expected collected >= 1"
    exit 1
fi
echo "PASS: council collect"

echo "--- council synthesize ---"
COUNCIL_SYNTH_OUTPUT=$($BIN council synthesize "$COUNCIL_PLAN_ID")
echo "$COUNCIL_SYNTH_OUTPUT"
echo "$COUNCIL_SYNTH_OUTPUT" | grep -q "^synthesis_id: "
echo "$COUNCIL_SYNTH_OUTPUT" | grep -Eq "^plan_status: (done|needs_frontier)$"
echo "PASS: council synthesize"

echo "--- council report (post-synthesis) ---"
COUNCIL_REPORT_OUTPUT_POST=$($BIN council report "$COUNCIL_PLAN_ID")
echo "$COUNCIL_REPORT_OUTPUT_POST"
echo "$COUNCIL_REPORT_OUTPUT_POST" | grep -q "^--- council report ---$"
echo "$COUNCIL_REPORT_OUTPUT_POST" | grep -q "^plan_id: $COUNCIL_PLAN_ID$"
echo "$COUNCIL_REPORT_OUTPUT_POST" | grep -Eq "^status: (done|needs_frontier)$"
echo "$COUNCIL_REPORT_OUTPUT_POST" | grep -Eq "^  status: (done|needs_frontier)$"
if echo "$COUNCIL_REPORT_OUTPUT_POST" | grep -q "role=.*partner.*task_excerpt="; then
    echo "FAIL: council report leaked full prompt"
    exit 1
fi
if echo "$COUNCIL_REPORT_OUTPUT_POST" | grep -q "\"forbidden_actions\""; then
    echo "FAIL: council report leaked prompt packet"
    exit 1
fi
echo "PASS: council report post-synthesis"

echo "--- council run --task (dry-run only) ---"
COUNCIL_RUN_OUTPUT=$($BIN council run --task "check if tests pass" --max-partners 2)
echo "$COUNCIL_RUN_OUTPUT"
echo "$COUNCIL_RUN_OUTPUT" | grep -q "^plan_id: "
echo "$COUNCIL_RUN_OUTPUT" | grep -q "council_run_mode: dry_run"
echo "$COUNCIL_RUN_OUTPUT" | grep -q "^waited: false$"
echo "PASS: council run dry-run"

echo "--- council run --execute --wait --provider-mode mock ---"
COUNCIL_RUN_WAIT_OUTPUT=$($BIN council run --task "debug CI log" --max-partners 2 --execute --wait --provider-mode mock)
echo "$COUNCIL_RUN_WAIT_OUTPUT"
echo "$COUNCIL_RUN_WAIT_OUTPUT" | grep -q "^plan_id: "
echo "$COUNCIL_RUN_WAIT_OUTPUT" | grep -q "^waited: true$"
echo "$COUNCIL_RUN_WAIT_OUTPUT" | grep -q "^synthesis_id: "
echo "$COUNCIL_RUN_WAIT_OUTPUT" | grep -Eq "^plan_status: (done|needs_frontier)$"
echo "$COUNCIL_RUN_WAIT_OUTPUT" | grep -Eq "^needs_frontier: (true|false)$"
echo "PASS: council run --execute --wait --provider-mode mock"

echo "--- council run --execute --wait --simulate-tools ---"
COUNCIL_RUN_SIM_OUTPUT=$($BIN council run --task "inspect repo files and summarize" --max-partners 2 --execute --wait --provider-mode mock --allow-read-tools --simulate-tools --project-root "$FIXTURE_ROOT" --allowed-tool project.list_files --max-tool-calls 1)
echo "$COUNCIL_RUN_SIM_OUTPUT"
echo "$COUNCIL_RUN_SIM_OUTPUT" | grep -q "^plan_id: "
echo "$COUNCIL_RUN_SIM_OUTPUT" | grep -q "^waited: true$"
echo "$COUNCIL_RUN_SIM_OUTPUT" | grep -Eq "^plan_status: (done|needs_frontier)$"
if echo "$COUNCIL_RUN_SIM_OUTPUT" | grep -q "$SECRET_LITERAL"; then
    echo "FAIL: council run simulate-tools leaked secret"
    exit 1
fi
echo "PASS: council run with simulated tools"

echo ""
echo "=== All CLI smoke tests passed ==="
