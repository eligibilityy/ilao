import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { PageFailure, reportFailure } from "./PageFailure";

window.addEventListener("error", (e) => reportFailure(e.error ?? e.message));
window.addEventListener("unhandledrejection", (e) => reportFailure(e.reason));

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <PageFailure>
      <App />
    </PageFailure>
  </React.StrictMode>,
);
