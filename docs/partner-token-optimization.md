# Partner Token Optimization Proof

Phase 1.65 separates two different claims:

- `partner_workflow_proof` checks the full `--partner-workflow` benchmark path.
- `tool_backed_large_proof` checks the tool-backed large-context benchmark that still enforces the release thresholds.

## Current Phase 1.65 Limitation

The `repo_summary_large --partner-workflow` benchmark currently measures end-to-end orchestration overhead rather than isolated tool-only token savings.

That means the command can succeed, report `tools used`, and still show low or zero input reduction because it includes workflow scaffolding, routing context, and summarization overhead in the optimized request.

For this phase, that result is reported as:

- `PASS` when partner workflow evidence is present and input reduction is at least 25%.
- `PARTIAL` when the benchmark succeeds, evidence is present, and the documented orchestration-overhead limitation explains why the workflow metric is not directly comparable to the tool-backed threshold.
- `FAIL` when the partner-workflow command fails or does not expose `tools used` / fallback evidence.

## Release Gate

The release still requires `tool_backed_large_proof: PASS`, which means:

- input reduction >= 25%
- total reduction >= 10%

`partner_workflow_proof: PARTIAL` is acceptable for Phase 1.65 only when the documented limitation above remains true and the supporting tool-backed large proof passes.