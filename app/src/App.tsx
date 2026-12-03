import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
// Generated from the Rust types by `cargo test -p spotlight-core` (ts-rs); don't edit.
import type { Input } from "./bindings/Input";
import type { ScreenModel } from "./bindings/ScreenModel";
import { ActionPanel, Keys } from "./ActionPanel";
import { IconView } from "./IconView";
import { ResultList } from "./ResultList";
import { keyInput } from "./keys";
import { mouseTarget } from "./mouse";
import { applyTheme } from "./theme";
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
  // to the core. It takes the core's query only when the core itself changed it
  // (a new queryRevision), such as clearing it after a Result runs.
  const [text, setText] = useState("");
  const search = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);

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

  // Before the browser paints, so a new Theme never shows a frame of the old one. Keyed
  // on its contents: every screen carries the Theme, but it rarely changes.
  const theme = screen ? JSON.stringify(screen.theme) : null;
  useLayoutEffect(() => {
    if (screen) applyTheme(screen.theme);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [theme]);

  const revision = screen?.view.queryRevision;
  useEffect(() => {
    if (screen) setText(screen.view.query);
    // Only when the revision changes, never on an echo of typing.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [revision]);

  const selected = screen?.view.selected;
  useEffect(() => {
    list.current?.querySelector(".selected")?.scrollIntoView({ block: "nearest" });
  }, [selected, screen]);

  // The Action Panel's search box has focus while it's open; give it back after.
  const panelOpen = screen?.actionPanel != null;
  useEffect(() => {
    if (!panelOpen) search.current?.focus();
  }, [panelOpen]);

  if (!screen) return null;
  const root = screen.view;

  const current = root.selected != null ? root.results[root.selected] : undefined;
  const enter = { ctrl: false, shift: false, alt: false, key: "Enter" };

  return (
    <main
      className="launcher"
      onClick={() => send({ type: "clicked", value: { type: "elsewhere" } })}
      // The WebView's own menu (Reload, Inspect...) has no place here; text boxes keep theirs.
      onContextMenu={(e) => {
        if (!(e.target instanceof HTMLInputElement)) e.preventDefault();
      }}
    >
      <header className="search-bar">
        <span className="search-glyph">{""}</span>
        <input
          ref={search}
          className="search"
          placeholder="Search apps, commands and more..."
          spellCheck={false}
          autoFocus
          value={text}
          onChange={(e) => {
            setText(e.target.value);
            send({ type: "queryChanged", value: e.target.value });
          }}
          onKeyDown={(e) => {
            const input = keyInput(e.nativeEvent);
            if (!input) return;
            send(input);
            e.preventDefault();
          }}
        />
      </header>
      <ResultList ref={list} root={root} send={send} />
      <footer className="footer">
        <span className="footer-result">
          {current && !current.answer && (
            <>
              <IconView icon={current.icon} />
              {current.title}
            </>
          )}
        </span>
        {root.primaryAction && (
          <span className="footer-primary" {...mouseTarget({ type: "primaryAction" }, send)}>
            {root.primaryAction} <Keys shortcut={enter} />
          </span>
        )}
        <span className="footer-divider" />
        <span
          className={screen.actionPanel ? "footer-actions open" : "footer-actions"}
          {...mouseTarget({ type: "actionsButton" }, send)}
        >
          Actions <Keys shortcut={screen.actionPanelShortcut} />
        </span>
      </footer>
      {screen.actionPanel && <ActionPanel panel={screen.actionPanel} title={current?.title ?? ""} send={send} />}
    </main>
  );
}
