import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import App from "./App";
import "./styles.css";

const rootElement = document.querySelector("#app");

if (!rootElement) {
  throw new Error("Missing app root element");
}

createRoot(rootElement).render(
  <StrictMode>
    <App />
  </StrictMode>,
);