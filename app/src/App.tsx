import { useEffect, useRef, useState } from "react";
import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
// Generated from the Rust types by `cargo test -p spotlight-core` (ts-rs); don't edit.
import type { Icon } from "./bindings/Icon";
import type { Input } from "./bindings/Input";
import type { Key } from "./bindings/Key";
import type { ScreenModel } from "./bindings/ScreenModel";
import "./theme.css";

function send(input: Input) {
  invoke("input", { input });
}

/** Keys the core handles; everything else is typing. */
const KEYS: Record<string, Key> = { Enter: "enter", Escape: "escape", ArrowUp: "up", ArrowDown: "down" };

/** Where the Shell serves an icon's image. */
function iconSrc(icon: Icon): string {
  return convertFileSrc(icon.id, "icon");
}

/**
 * Draws whatever screen the Launcher Core sends. No launcher behavior lives here:
 * typing and keys go to the core, and the next screen comes back as an event.
 */
export default function App() {
  const [screen, setScreen] = useState<ScreenModel | null>(null);
  // The text box keeps its own text, so fast typing never waits on a round trip
  // to the core. It takes the core's query only when the core itself changed it
  // (a new queryRevision), such as clearing it after a Result runs.
  const [text, setText] = useState("");
  const search = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLUListElement>(null);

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

  const revision = screen?.view.queryRevision;
  useEffect(() => {
    if (screen) setText(screen.view.query);
    // Only when the revision changes, never on an echo of typing.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [revision]);

  const selected = screen?.view.selected;
  useEffect(() => {
    if (selected != null) list.current?.children[selected]?.scrollIntoView({ block: "nearest" });
  }, [selected, screen]);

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
          const key = KEYS[e.key];
          if (!key) return;
          send({ type: "key", value: key });
          e.preventDefault();
        }}
      />
      <ul ref={list} className="results">
        {root.results.map((r, i) => (
          <li key={r.id} className={i === root.selected ? "result selected" : "result"}>
            {r.icon ? (
              <img className="icon" src={iconSrc(r.icon)} alt="" loading="lazy" />
            ) : (
              <span className="icon placeholder" />
            )}
            <span className="title">{r.title}</span>
            <span className="subtitle">{r.subtitle}</span>
          </li>
        ))}
      </ul>
      <footer className="footer">Spotlight</footer>
    </main>
  );
}
