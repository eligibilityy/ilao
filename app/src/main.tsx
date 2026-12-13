import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import "./areal-mono/areal-mono.css";
import { PageFailure, reportFailure } from "./PageFailure";
import { followAltSpace } from "./altSpace";
import { followFrame } from "./frame";

window.addEventListener("error", (e) => reportFailure(e.error ?? e.message));
window.addEventListener("unhandledrejection", (e) => reportFailure(e.reason));

followFrame();
followAltSpace();

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <PageFailure>
      <App />
    </PageFailure>
  </React.StrictMode>,
);
