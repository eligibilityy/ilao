import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
// Generated from the Rust types by `cargo test -p spotlight-core` (ts-rs); don't edit.
import type { Input } from "./bindings/Input";
import type { ScreenModel } from "./bindings/ScreenModel";
import "./theme.css";

function send(input: Input) {
  invoke("input", { input });
}

/**
 * Draws whatever screen the Launcher Core sends. No launcher behavior lives here:
 * typing and keys go to the core, and the next screen comes back as an event.
 */
export default function App() {
  const [screen, setScreen] = useState<ScreenModel | null>(null);
  // The text box keeps its own text, so fast typing never waits on a round trip
  // to the core. The core only ever changes the query in response to this box.
  const [text, setText] = useState("");
  const search = useRef<HTMLInputElement>(null);

  useEffect(() => {
    invoke<ScreenModel>("screen").then(setScreen);
    const unlisten = [
      listen<ScreenModel>("screen", (e) => setScreen(e.payload)),
      listen("focus-search", () => {
        search.current?.focus();
        search.current?.select();
      }),
    ];
    return () => unlisten.forEach((u) => u.then((f) => f()));
  }, []);

  // Tell the Shell once the first screen is on a frame, so it can park the window
  // (see prewarm in the Shell). Two animation frames: React commit, then paint.
  const ready = screen !== null;
  useEffect(() => {
    if (ready) requestAnimationFrame(() => requestAnimationFrame(() => invoke("painted")));
  }, [ready]);

  if (!screen) return null;
  const root = screen.view;

  return (
    <main className="launcher">
      <input
        ref={search}
        className="search"
        placeholder="Search for apps and commands..."
        spellCheck={false}
        autoFocus
        value={text}
        onChange={(e) => {
          setText(e.target.value);
          send({ type: "queryChanged", value: e.target.value });
        }}
        onKeyDown={(e) => {
          if (e.key === "Enter") send({ type: "key", value: "enter" });
          else if (e.key === "Escape") send({ type: "key", value: "escape" });
          else return;
          e.preventDefault();
        }}
      />
      <ul className="results">
        {root.results.map((r, i) => (
          <li key={r.id} className={i === root.selected ? "result selected" : "result"}>
            <span className="icon" />
            <span className="title">{r.title}</span>
            <span className="subtitle">{r.subtitle}</span>
          </li>
        ))}
      </ul>
      <footer className="footer">Spotlight</footer>
    </main>
  );
}
