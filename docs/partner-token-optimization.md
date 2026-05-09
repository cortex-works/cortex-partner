# Partner Token Optimization Proof

Phase 1.69 keeps two token claims separate because only one of them currently meets the release thresholds:

- `partner_workflow_proof` checks the full `--partner-workflow` benchmark path.
- `tool_backed_large_proof` checks the tool-backed large-context benchmark that still enforces the release thresholds.

## Current Phase 1.69 Limitation

The `repo_summary_large --partner-workflow` benchmark currently measures end-to-end orchestration overhead rather than isolated tool-only token savings.

That means the command can succeed, report `tools used`, and still show low or zero input reduction because it includes workflow scaffolding, routing context, and summarization overhead in the optimized request.

Current observed output for the partner-workflow benchmark:

- input reduction: `0%`
- output reduction: `47%`
- total reduction: `0%`
- tools used: `3`

Current observed output for the tool-backed large benchmark stays above the release thresholds, but the exact percentages vary with local repository context because the benchmark includes current docs and git status data.

- tools used: `3`
- input reduction: consistently above the `25%` gate in proof runs
- total reduction: consistently above the `10%` gate in proof runs

For this phase, that result is reported as:

- `PASS` when partner workflow evidence is present and input reduction is at least 25%.
- `PARTIAL` when the benchmark succeeds, evidence is present, and the documented orchestration-overhead limitation explains why the workflow metric is not directly comparable to the tool-backed threshold.
- `FAIL` when the partner-workflow command fails or does not expose `tools used` / fallback evidence.

## Release Gate

The release still requires `tool_backed_large_proof: PASS`, which means:

- input reduction >= 25%
- total reduction >= 10%

`partner_workflow_proof: PARTIAL` is acceptable for Phase 1.69 only when the documented limitation above remains true and the supporting tool-backed large proof passes.

## Current Truth

- `partner_workflow_proof: PARTIAL`
- `tool_backed_large_proof: PASS`

The partner-workflow path currently optimizes output length on this measured scenario, but not total/input tokens.

## Future Work

- provider-reported token accounting for live partner workflows
- compact multi-step orchestration envelopes instead of synthetic fixed overhead
- small-task workflow routing that skips tools when the tool path would cost more than it saves