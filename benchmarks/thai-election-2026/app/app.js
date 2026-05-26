import {
  analyzeElection,
  buildMarkdownReport,
  formatNumber,
  formatPercent,
} from "../src/election-analysis.mjs";

const dashboard = document.querySelector("#dashboard");
const downloadButton = document.querySelector("#download-report");

function escapeHtml(value) {
  return String(value)
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");
}

function barWidth(percent) {
  return `${Math.max(percent, 4)}%`;
}

function render(data) {
  const analysis = analyzeElection(data);

  dashboard.innerHTML = `
    <section class="panel summary-panel">
      <div class="disclaimer-pill">${escapeHtml(data.metadata.synthetic_label)}</div>
      <div class="card-grid">
        <article class="metric-card accent-orange">
          <p class="metric-label">National turnout</p>
          <h2>${escapeHtml(formatPercent(analysis.turnoutPercent))}</h2>
          <p>${escapeHtml(formatNumber(data.national.ballots_cast))} ballots cast</p>
        </article>
        <article class="metric-card accent-teal">
          <p class="metric-label">Seat leader</p>
          <h2>${escapeHtml(analysis.leadingParty.name)}</h2>
          <p>${escapeHtml(formatNumber(analysis.leadingParty.total_seats))} seats</p>
        </article>
        <article class="metric-card accent-blue">
          <p class="metric-label">Cleanest majority</p>
          <h2>${escapeHtml(analysis.cleanestMajority.party_names.join(" + "))}</h2>
          <p>${escapeHtml(formatNumber(analysis.cleanestMajority.seat_total))} seats</p>
        </article>
        <article class="metric-card accent-slate">
          <p class="metric-label">Top sampled turnout</p>
          <h2>${escapeHtml(analysis.topTurnoutProvince.province)}</h2>
          <p>${escapeHtml(formatPercent(analysis.topTurnoutProvince.turnout_percent))}</p>
        </article>
      </div>
    </section>

    <section class="panel split-panel">
      <div>
        <p class="section-eyebrow">National standings</p>
        <h3>Party leaderboard</h3>
        <div class="party-stack">
          ${analysis.parties
            .map(
              (party) => `
                <article class="party-row">
                  <div class="party-head">
                    <div>
                      <strong>${escapeHtml(party.name)}</strong>
                      <span>${escapeHtml(party.short_name)}</span>
                    </div>
                    <div class="party-metrics">
                      <span>${escapeHtml(formatNumber(party.total_seats))} seats</span>
                      <span>${escapeHtml(formatPercent(party.vote_share))} vote share</span>
                    </div>
                  </div>
                  <div class="seat-bar-track">
                    <div class="seat-bar-fill" style="width:${barWidth(party.seat_share)}; background:${escapeHtml(
                      party.color,
                    )}"></div>
                  </div>
                </article>
              `,
            )
            .join("")}
        </div>
      </div>
      <div>
        <p class="section-eyebrow">Coalition watch</p>
        <h3>Majority pathways</h3>
        <div class="coalition-list">
          ${analysis.coalitions
            .map(
              (entry) => `
                <article class="coalition-card ${entry.crosses_threshold ? "is-majority" : "is-short"}">
                  <div class="coalition-head">
                    <strong>${escapeHtml(entry.party_names.join(" + "))}</strong>
                    <span>${escapeHtml(formatNumber(entry.seat_total))} seats</span>
                  </div>
                  <p>${escapeHtml(entry.rationale)}</p>
                </article>
              `,
            )
            .join("")}
        </div>
      </div>
    </section>

    <section class="panel table-panel">
      <div class="table-header">
        <div>
          <p class="section-eyebrow">Provincial drilldown</p>
          <h3>Sampled provinces</h3>
        </div>
        <p class="table-note">The province set is a sampled drilldown layer inside the synthetic benchmark.</p>
      </div>
      <div class="table-wrap">
        <table>
          <thead>
            <tr>
              <th>Province</th>
              <th>Region</th>
              <th>Turnout</th>
              <th>Vote leader</th>
              <th>Seat leader</th>
            </tr>
          </thead>
          <tbody>
            ${analysis.provinces
              .map(
                (province) => `
                  <tr>
                    <td>${escapeHtml(province.province)}</td>
                    <td>${escapeHtml(province.region)}</td>
                    <td>${escapeHtml(formatPercent(province.turnout_percent))}</td>
                    <td>${escapeHtml(province.vote_leader_name)}</td>
                    <td>${escapeHtml(province.seat_leader_name)}</td>
                  </tr>
                `,
              )
              .join("")}
          </tbody>
        </table>
      </div>
    </section>
  `;

  downloadButton.addEventListener("click", () => {
    const report = buildMarkdownReport(data);
    const blob = new Blob([report], { type: "text/markdown;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const anchor = document.createElement("a");
    anchor.href = url;
    anchor.download = "feb-2026-election-report.md";
    anchor.click();
    URL.revokeObjectURL(url);
  });
}

async function init() {
  const response = await fetch("../data/feb-2026-simulated-results.json");
  if (!response.ok) {
    throw new Error(`failed to load election dataset: ${response.status}`);
  }
  const data = await response.json();
  render(data);
}

init().catch((error) => {
  dashboard.innerHTML = `
    <section class="panel loading-panel">
      <p>Failed to load the synthetic election dataset.</p>
      <pre>${escapeHtml(error.message)}</pre>
    </section>
  `;
});