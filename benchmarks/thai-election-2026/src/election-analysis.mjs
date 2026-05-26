export const SCENARIO_ID = "synthetic_thai_election_2026";
export const BENCHMARK_ROOT = "benchmarks/thai-election-2026";
export const REPORT_OUTPUT_PATH = "reports/feb-2026-election-report.md";
export const BASELINE_FILE_ORDER = [
  `${BENCHMARK_ROOT}/README.md`,
  `${BENCHMARK_ROOT}/research/requirements.md`,
  `${BENCHMARK_ROOT}/app/app.js`,
  `${BENCHMARK_ROOT}/src/election-analysis.mjs`,
  `${BENCHMARK_ROOT}/data/feb-2026-simulated-results.json`,
  `${BENCHMARK_ROOT}/${REPORT_OUTPUT_PATH}`,
];
export const PARTNER_TOOL_PLAN = [
  ["project.files.list", { path: BENCHMARK_ROOT }],
  ["project.files.read", { path: `${BENCHMARK_ROOT}/README.md` }],
  ["project.files.read", { path: `${BENCHMARK_ROOT}/research/requirements.md` }],
  ["project.files.read", { path: `${BENCHMARK_ROOT}/${REPORT_OUTPUT_PATH}` }],
  ["project.search_text", { query: SCENARIO_ID }],
];

const numberFormatter = new Intl.NumberFormat("en-US");
const percentFormatter = new Intl.NumberFormat("en-US", {
  minimumFractionDigits: 1,
  maximumFractionDigits: 1,
});

export function formatNumber(value) {
  return numberFormatter.format(value);
}

export function formatPercent(value) {
  return `${percentFormatter.format(value)}%`;
}

export function percentage(part, whole) {
  if (!whole) {
    return 0;
  }
  return (part / whole) * 100;
}

function leadingKey(record) {
  return Object.entries(record).sort((left, right) => right[1] - left[1])[0]?.[0] ?? "";
}

function partyIndex(data) {
  return new Map(data.national.parties.map((party) => [party.id, party]));
}

function partyRows(data) {
  const totalSeats = data.election.seat_system.total_seats;
  const validBallots = data.national.valid_ballots;

  return [...data.national.parties]
    .map((party) => ({
      ...party,
      vote_share: percentage(party.popular_vote, validBallots),
      seat_share: percentage(party.total_seats, totalSeats),
      seat_efficiency: party.total_seats / Math.max(party.popular_vote / 1_000_000, 0.1),
    }))
    .sort((left, right) => right.total_seats - left.total_seats);
}

function provinceRows(data, parties) {
  return [...data.province_samples]
    .map((province) => {
      const voteLeaderId = leadingKey(province.party_votes);
      const seatLeaderId = leadingKey(province.constituency_seats);
      return {
        ...province,
        vote_leader_id: voteLeaderId,
        vote_leader_name: parties.get(voteLeaderId)?.name ?? voteLeaderId,
        seat_leader_id: seatLeaderId,
        seat_leader_name: parties.get(seatLeaderId)?.name ?? seatLeaderId,
        invalid_share: percentage(province.invalid_ballots, province.ballots_cast),
      };
    })
    .sort((left, right) => right.turnout_percent - left.turnout_percent);
}

function coalitionRows(data, parties) {
  return [...data.coalition_watch].map((entry) => ({
    ...entry,
    party_names: entry.party_ids.map((partyId) => parties.get(partyId)?.name ?? partyId),
  }));
}

function renderMarkdownTable(headers, rows) {
  const header = `| ${headers.join(" | ")} |`;
  const divider = `| ${headers.map(() => "---").join(" | ")} |`;
  return [header, divider, ...rows.map((row) => `| ${row.join(" | ")} |`)].join("\n");
}

export function analyzeElection(data) {
  const parties = partyIndex(data);
  const rankedParties = partyRows(data);
  const rankedProvinces = provinceRows(data, parties);
  const coalitions = coalitionRows(data, parties);
  const leadingParty = rankedParties[0];
  const topTurnoutProvince = rankedProvinces[0];
  const cleanestMajority =
    coalitions.find((entry) => entry.crosses_threshold) ?? coalitions[0] ?? null;
  const turnoutPercent = percentage(
    data.national.ballots_cast,
    data.national.registered_voters,
  );

  return {
    turnoutPercent,
    leadingParty,
    topTurnoutProvince,
    cleanestMajority,
    parties: rankedParties,
    provinces: rankedProvinces,
    coalitions,
    majorityThreshold: data.election.seat_system.majority_threshold,
    validBallots: data.national.valid_ballots,
    invalidBallots: data.national.invalid_ballots,
  };
}

export function buildMarkdownReport(data) {
  const analysis = analyzeElection(data);
  const partyTable = renderMarkdownTable(
    ["Party", "Votes", "Vote Share", "Seats", "Seat Share"],
    analysis.parties.map((party) => [
      party.name,
      formatNumber(party.popular_vote),
      formatPercent(party.vote_share),
      formatNumber(party.total_seats),
      formatPercent(party.seat_share),
    ]),
  );

  const provinceTable = renderMarkdownTable(
    ["Province", "Region", "Turnout", "Vote Leader", "Seat Leader"],
    analysis.provinces.slice(0, 6).map((province) => [
      province.province,
      province.region,
      formatPercent(province.turnout_percent),
      province.vote_leader_name,
      province.seat_leader_name,
    ]),
  );

  const coalitionTable = renderMarkdownTable(
    ["Coalition", "Seats", "Crosses 251", "Rationale"],
    analysis.coalitions.map((entry) => [
      entry.party_names.join(" + "),
      formatNumber(entry.seat_total),
      entry.crosses_threshold ? "yes" : "no",
      entry.rationale,
    ]),
  );

  return `# ${data.metadata.title}

Generated from ${data.metadata.scenario_id}.

- Synthetic data only. This benchmark fixture does not describe a real election.
- Majority threshold: ${analysis.majorityThreshold} of ${data.election.seat_system.total_seats} seats.
- National leader: ${analysis.leadingParty.name} with ${formatNumber(analysis.leadingParty.total_seats)} seats and ${formatNumber(analysis.leadingParty.popular_vote)} votes.
- Cleanest majority coalition: ${analysis.cleanestMajority.party_names.join(" + ")} with ${formatNumber(analysis.cleanestMajority.seat_total)} seats.
- Highest sampled turnout: ${analysis.topTurnoutProvince.province} at ${formatPercent(analysis.topTurnoutProvince.turnout_percent)}.
- Export path: ${data.metadata.output_report_path}

## National Snapshot

- Registered voters: ${formatNumber(data.national.registered_voters)}
- Ballots cast: ${formatNumber(data.national.ballots_cast)}
- Valid ballots: ${formatNumber(analysis.validBallots)}
- Invalid ballots: ${formatNumber(analysis.invalidBallots)}
- Turnout: ${formatPercent(analysis.turnoutPercent)}

## Party Standings

${partyTable}

## Coalition Watch

${coalitionTable}

## Highest-Turnout Sampled Provinces

${provinceTable}
`;
}

export function buildEvidenceChecklist(data) {
  const analysis = analyzeElection(data);
  return [
    {
      id: "synthetic_disclaimer",
      label: "Synthetic disclaimer is explicit",
      patterns: [
        /synthetic data only/i,
        /(not|does not describe).*real election/i,
      ],
      expected: data.metadata.synthetic_label,
    },
    {
      id: "majority_threshold",
      label: "Majority threshold",
      patterns: [/251 of 500 seats/i, /majority threshold: 251/i],
      expected: `${analysis.majorityThreshold}`,
    },
    {
      id: "leading_party",
      label: "Leading party and seat total",
      patterns: [/renewal movement/i, /219 seats/i],
      expected: `${analysis.leadingParty.name} ${analysis.leadingParty.total_seats}`,
    },
    {
      id: "cleanest_majority",
      label: "Cleanest majority coalition",
      patterns: [/renewal movement \+ thai civic alliance/i, /307 seats/i],
      expected: analysis.cleanestMajority.name,
    },
    {
      id: "top_turnout",
      label: "Top turnout province",
      patterns: [/chiang mai/i, /(81\.5%|81\.48%)/i],
      expected: `${analysis.topTurnoutProvince.province} ${analysis.topTurnoutProvince.turnout_percent}`,
    },
    {
      id: "export_path",
      label: "Markdown export path",
      patterns: [/reports\/feb-2026-election-report\.md/i],
      expected: data.metadata.output_report_path,
    },
  ];
}

export function compactToolText(toolResult) {
  const compact = toolResult.compact ?? toolResult;
  const previewText = compact.preview_text ?? "";
  const previewLines = Array.isArray(compact.preview_lines)
    ? compact.preview_lines.join("\n")
    : "";
  const summary = compact.summary ?? "";
  const machineData = compact.machine_data
    ? JSON.stringify(compact.machine_data)
    : "";
  return [summary, previewText, previewLines, machineData].filter(Boolean).join("\n");
}