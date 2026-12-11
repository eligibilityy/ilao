import { Component, useEffect, type ErrorInfo, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { send } from "./send";

export function reportFailure(problem: unknown, where = "") {
  const text = problem instanceof Error ? (problem.stack ?? String(problem)) : String(problem);
  invoke("page_failed", { problem: `${text}${where}`.slice(0, 4000) }).catch(() => {});
}

export class PageFailure extends Component<{ children: ReactNode }, { failed: boolean }> {
  state = { failed: false };

  static getDerivedStateFromError() {
    return { failed: true };
  }

  componentDidCatch(problem: unknown, { componentStack }: ErrorInfo) {
    reportFailure(problem, componentStack ?? "");
  }

  render() {
    if (!this.state.failed) return this.props.children;
    return <Failed retry={() => this.setState({ failed: false })} />;
  }
}

function Failed({ retry }: { retry: () => void }) {
  useEffect(() => {
    const changed = listen("screen", retry);
    const pressed = (e: KeyboardEvent) => {
      if (e.key === "Enter") retry();
      if (e.key === "Escape") send({ type: "key", value: "escape" });
    };
    window.addEventListener("keydown", pressed);
    return () => {
      changed.then((stop) => stop());
      window.removeEventListener("keydown", pressed);
    };
  });
  return (
    <main className="launcher failed" role="alert">
      <h1>ilao couldn't draw this</h1>
      <p>
        Press <kbd>↵</kbd> to try again or <kbd>Esc</kbd> to go back.
      </p>
    </main>
  );
}
