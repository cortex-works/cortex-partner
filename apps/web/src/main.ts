import * as dashboardApi from "./api";
import { mountDashboard } from "./dashboard_ui";
import "./styles.css";

const app = document.querySelector<HTMLDivElement>("#app");

if (!app) {
  throw new Error("dashboard root not found");
}

void mountDashboard(app, dashboardApi);
