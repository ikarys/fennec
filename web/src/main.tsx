import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./app/base.css"; // First: the components refine it.
import "./ui/Select.css";
import { takeKey } from "./api/key";
import { takeLogin } from "./api/login";
import { App } from "./app/App";
import { Gate } from "./app/Gate";
import "./looks/looks.css"; // Last: a theme goes over what the components say.
import { keptLooks, wear } from "./settings/looks";

wear(keptLooks()); // Before anything is drawn.
takeKey(); // Before anything is asked.
takeLogin();

const root = document.getElementById("root");
if (root !== null) {
  createRoot(root).render(
    <StrictMode>
      <Gate>
        <App />
      </Gate>
    </StrictMode>,
  );
}
