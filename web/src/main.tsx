import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./app/base.css"; // First: the components refine it.
import { App } from "./app/App";
import { keptLooks, wear } from "./settings/looks";

wear(keptLooks()); // Before anything is drawn.

const root = document.getElementById("root");
if (root !== null) {
  createRoot(root).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
}
