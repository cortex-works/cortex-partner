import { getStatus } from "./api";
import "./styles.css";

const app = document.querySelector<HTMLDivElement>("#app");

if (!app) {
  throw new Error("dashboard root not found");
}

app.innerHTML = `
  <main class="shell">
    <h1>Cortex Partner Dashboard</h1>
    <p class="subtitle">Browser Dashboard MVP scaffold</p>
    <section id="status-card" class="card">Loading API status...</section>
  </main>
`;

const statusCard = document.querySelector<HTMLElement>("#status-card");

async function boot(): Promise<void> {
  if (!statusCard) {
    return;
  }

  try {
    const status = await getStatus();
    statusCard.innerHTML = `
      <h2>Status</h2>
      <p>App: ${status.app}</p>
      <p>Version: ${status.version}</p>
      <p>Uptime: ${status.uptime_seconds}s</p>
      <p>API: ${status.status}</p>
    `;
  } catch (error) {
    const message = error instanceof Error ? error.message : "unknown error";
    statusCard.textContent = `Unable to load status: ${message}`;
  }
}

void boot();
