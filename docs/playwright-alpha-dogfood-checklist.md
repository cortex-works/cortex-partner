# Playwright Alpha Dogfood Checklist

Use this checklist when running browser-based dogfood via Playwright MCP.

## Automated Assertions (via Playwright MCP)

- [ ] Navigate to `http://127.0.0.1:8787`
- [ ] No console errors on page load
- [ ] Dashboard title "Cortex Partner Dashboard" visible
- [ ] Getting Started section visible
- [ ] Prototype Status section visible
- [ ] Alpha Demo Panel visible
- [ ] Run Safe Demo button visible
- [ ] "mock_only" label visible
- [ ] "Real Provider Execution: not implemented" text visible
- [ ] No "Execute Real" text anywhere
- [ ] No production-ready claims

## Run Safe Demo Flow

- [ ] Click "Run Safe Demo"
- [ ] All 5 steps show "done":
  - Seed demo data: done
  - Preview demo flow: done
  - Create mock plan: done
  - Execute mock plan: done
  - Generate alpha report: done
- [ ] Timeline has all key events
- [ ] Readiness shows yes for plan, mock, report
- [ ] No "Execute Real" text
- [ ] No SECRET_SHOULD_NOT_APPEAR in visible text

## Manual Step Flow

- [ ] Click "Reset Local Progress"
- [ ] Progress resets to pending
- [ ] Click "Seed Demo Data"
- [ ] Data seeded message appears
- [ ] Click "Preview Demo Flow"
- [ ] Preview created message appears
- [ ] Click "Create Mock Plan"
- [ ] Plan created message appears
- [ ] Click "Execute Mock Plan"
- [ ] Mock execution complete message appears
- [ ] Timeline updates after each step

## localStorage Safety

- [ ] Keys are namespaced: `cortex.alpha.*`
- [ ] No SECRET_SHOULD_NOT_APPEAR
- [ ] No API key values (sk-, ghp_, AIza)
- [ ] No raw task summary or prompt
- [ ] Reset Local Progress clears progress

## Report Export

- [ ] Click "Copy Alpha Report Markdown" — shows feedback
- [ ] JSON report has: real_provider_execution, cli_prompt_execution, prompt_execution
- [ ] JSON report has: known_limitations (Issue Checklist)
- [ ] JSON report has: execution_mode, mock_only markers
- [ ] No API key in report
- [ ] No SECRET_SHOULD_NOT_APPEAR in report

## Error Recovery

- [ ] Kill server: `pkill -f "dashboard serve"`
- [ ] Click "Run Safe Demo" — step shows "failed"
- [ ] Later steps NOT marked done
- [ ] Run Safe Demo button still clickable
- [ ] Restart server
- [ ] Click "Run Safe Demo" — completes successfully

## Security Checks

- [ ] No "Execute Real" anywhere in DOM
- [ ] No production-ready claim
- [ ] No API keys displayed
- [ ] Export templates use placeholder `<your_key>`
- [ ] Synthetic data marked as synthetic
