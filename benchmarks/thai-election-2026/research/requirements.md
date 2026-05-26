# Reporting Requirements

The synthetic_thai_election_2026 fixture models a simulated Thai parliamentary election held in February 2026.

## Domain Assumptions

- The simulation covers the House of Representatives only.
- Total seats: 500.
- Constituency seats: 400.
- Party-list seats: 100.
- Majority threshold: 251 seats.
- The detailed province data is a sampled drilldown set for dashboard exploration.
- National totals are authoritative within this synthetic scenario.

## Product Requirements

The reporting surface must:

1. make the synthetic-data disclaimer obvious at first glance
2. show total turnout, valid ballots, invalid ballots, and the national seat leader
3. rank parties by total seats with both seat share and vote share
4. highlight the top turnout province from the sampled drilldown set
5. list coalition watch scenarios and clearly mark whether each crosses the 251-seat threshold
6. support a markdown export to reports/feb-2026-election-report.md

## Benchmark Questions

The comparison harness should be able to answer these facts from context alone:

1. Is the dataset synthetic?
2. What is the majority threshold?
3. Which party leads the simulation and with how many seats?
4. Which coalition in the watchlist is the cleanest majority?
5. Which sampled province has the highest turnout?
6. Where does the reporting system write the markdown export?

## Acceptance Notes

- The reporting layer must compute the leading party, majority pathways, and turnout leader from the dataset rather than hard-coding them into the UI.
- The markdown export path remains stable so external automation can regenerate the report deterministically.
- The synthetic-data disclaimer must appear in both the dashboard and the markdown briefing.