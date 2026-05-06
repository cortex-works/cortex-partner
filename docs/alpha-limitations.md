# Alpha Limitations

These are known limitations of the Phase 1.31 alpha. They are by design for a safe local prototype.

## Not Implemented

- **Real provider execution** — LLM API calls are not made in this alpha
- **CLI prompt execution** — running prompts against providers from the CLI is not implemented
- **LanceDB semantic memory** — deferred to optional future post-alpha work
- **CI/CD / GitHub Actions** — not in scope for Phase 1
- **Tauri UI** — deferred to optional future post-alpha work
- **Shell commands from free/local models** — not permitted per design rules

## Data

- All scorecard data in the alpha demo is synthetic (`source: synthetic_dev`)
- Scores are not from real benchmark runs
- The `not_real_benchmark: true` flag is always present on synthetic data

## Execution Mode

- `execution_mode` is always `"mock_only"` in this alpha
- `prompt_execution` is always `false`
- The dashboard will never show an "Execute Real" button
- Exported alpha reports are informational and mock-only; they do not indicate production readiness

## Provider Config

- API keys are read from environment variables only (never stored)
- Missing keys are expected and do not cause errors — they show `missing_api_key` status

## Known Issues

- The dashboard requires a local build of the frontend (`apps/web`)
- SQLite WAL is used; concurrent write access from multiple processes is not tested
