import "@fontsource-variable/inter/index.css";
import "./styles/theme.css";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";

// Reloading the page would lose sight of a running job, so the browser's ways to
// do it are turned off. Text boxes keep their menu for copying and pasting.
window.addEventListener("keydown", (event) => {
  if (event.key === "F5" || (event.ctrlKey && event.key.toLowerCase() === "r")) {
    event.preventDefault();
  }
});
window.addEventListener("contextmenu", (event) => {
  if (!(event.target instanceof HTMLInputElement)) {
    event.preventDefault();
  }
});

const root = document.getElementById("root");
if (root) {
  createRoot(root).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
}
