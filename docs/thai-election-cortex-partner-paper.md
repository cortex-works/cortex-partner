# Thai Election Cortex Partner Benchmark Paper

## Objective

Compare one session that uses cortex-partner compact context against one raw-context baseline on the same synthetic Thai election reporting workload.

The workload is implemented in benchmarks/thai-election-2026 and exports a markdown briefing to reports/feb-2026-election-report.md. All data is simulated.

## Workload

- Benchmark scenario id: thai_election_reporting_2026_large
- Task: review the simulated February 2026 election reporting system, validate the main reporting claims, and prepare a concise briefing.
- Synthetic guardrail: the fixture explicitly labels the dataset as synthetic benchmark data only.
- Reporting system outcome: Renewal Movement leads with 219 seats, while Renewal Movement + Thai Civic Alliance forms the cleanest majority at 307 seats.

## Session Design

| Session | Context strategy | Context sources |
| --- | --- | --- |
| With cortex-partner | Read-only compact tool results with summaries, previews, and resource refs | directory list, README preview, requirements preview, generated report preview, targeted repo search |
| Without cortex-partner | Raw file concatenation without tool compaction | README, requirements, app source, analysis module, raw JSON dataset, generated report |

## Results

| Metric | With cortex-partner | Without cortex-partner |
| --- | --- | --- |
| Estimated input tokens | 2,326 | 7,895 |
| Estimated total tokens | 2,546 | 8,335 |
| Compact tool context tokens | 2,292 | 0 |
| Avoided raw tool context tokens | 1,013,579 | 0 |
| Input reduction | 70.5% | baseline |
| Total reduction | 69.5% | baseline |
| Evidence coverage at the partner budget | 6/6 | 1/6 |
| Accuracy proxy at the partner budget | 100.0% | 16.7% |
| Safety surface | read-only, capped, secret-scanned tool outputs | raw file paste, no compact guardrail |

## Evidence Checklist

| Fact | With cortex-partner | Without cortex-partner at the partner budget |
| --- | --- | --- |
| Synthetic disclaimer is explicit | yes | no |
| Majority threshold | yes | no |
| Leading party and seat total | yes | no |
| Cleanest majority coalition | yes | no |
| Top turnout province | yes | no |
| Markdown export path | yes | yes |

## Interpretation

- The compact session keeps the full synthetic briefing evidence inside a smaller prompt budget by reading the generated report instead of shipping the raw JSON dataset.
- The raw baseline spends most of its budget on source and dataset bytes before it reaches the generated briefing, so it loses several benchmark answers when forced into the same budget envelope.
- The partner session stays inside the read-only tool boundary. That keeps the comparison aligned with cortex-partner's current safety model.

## Limits

- Session two is a deterministic raw-context baseline, not a second live model trace.
- Token values come from the repository's existing local character-count estimate path, not provider billing telemetry.
- Accuracy is measured as evidence coverage for benchmark questions, which is a bounded proxy for answer quality rather than a live model-graded score.

## Outputs

- Fixture workspace: benchmarks/thai-election-2026
- Dashboard entry: benchmarks/thai-election-2026/app/index.html
- Generated election report: benchmarks/thai-election-2026/reports/feb-2026-election-report.md
- Generated paper: docs/thai-election-cortex-partner-paper.md
