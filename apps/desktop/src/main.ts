import "./styles.css";

const root = document.querySelector("#app");
if (!root) {
  throw new Error("Missing app root element");
}

root.innerHTML = `
  <main class="container">
    <h1>Cortex Partner Setup Wizard</h1>
    <p>Phase 1.15 MVP scaffold is ready.</p>
    <ul>
      <li>Read-only setup diagnostics</li>
      <li>Provider and CLI engine inspection</li>
      <li>MCP config snippet generation</li>
    </ul>
  </main>
`;
