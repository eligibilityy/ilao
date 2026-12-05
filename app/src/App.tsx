import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Input } from "./bindings/Input";
import type { ScreenModel } from "./bindings/ScreenModel";
import { ActionPanel, Keys } from "./ActionPanel";
import { ConfirmDialog } from "./ConfirmDialog";
import { DetailView } from "./DetailView";
import { FormView } from "./FormView";
import { GridView } from "./GridView";
import { IconView } from "./IconView";
import { ResultList } from "./ResultList";
import { keyInput } from "./keys";
import { mouseTarget } from "./mouse";
import { applyTheme } from "./theme";
import "./theme.css";

function send(input: Input) {
  invoke("input", { input });
}

function currentTitle(screen: ScreenModel): string {
  const view = screen.view;
  return view.selected != null ? (view.results[view.selected]?.title ?? "") : "";
}

// Keeps the last value on screen after it goes, until its closing animation ends, so a
// closing panel never delays the key that closed it. A value that comes back mid-close
// opens afresh.
function useLeaving<T>(value: T | null) {
  const [last, setLast] = useState<T | null>(value);
  const [previous, setPrevious] = useState<T | null>(value);
  const [opened, setOpened] = useState(0);
  if (value !== previous) {
    if (previous === null) setOpened(opened + 1);
    setPrevious(value);
  }
  if (value !== null && last !== value) setLast(value);
  const closing = value === null && last !== null;
  return { shown: value ?? last, closing, opened, closed: () => setLast(null) };
}

export default function App() {
  const [screen, setScreen] = useState<ScreenModel | null>(null);
  // The text box keeps its own text, so typing never waits on the core. It takes the
  // core's query only when queryRevision changes.
  const [text, setText] = useState("");
  const search = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);
  // Counts the launcher showing, so a Form puts focus back in its field.
  const [shown, setShown] = useState(0);

  useEffect(() => {
    invoke<ScreenModel>("screen").then(setScreen);
    const unlisten = [
      listen<ScreenModel>("screen", (e) => setScreen(e.payload)),
      // Two frames, so the reset Screen Model is painted before the page is suspended.
      listen("prepare-suspend", () =>
        requestAnimationFrame(() => requestAnimationFrame(() => invoke("ready_to_suspend"))),
      ),
      listen("focus-search", () => {
        search.current?.focus();
        search.current?.select();
        setShown((n) => n + 1);
      }),
    ];
    return () => unlisten.forEach((u) => u.then((f) => f()));
  }, []);

  // Two frames, one for React's commit and one for the paint, before the Shell parks the
  // window. See prewarm in the Shell.
  const ready = screen !== null;
  useEffect(() => {
    if (ready) requestAnimationFrame(() => requestAnimationFrame(() => invoke("painted")));
  }, [ready]);

  // A layout effect, so a new Theme never shows a frame of the old one.
  const theme = screen ? JSON.stringify(screen.theme) : null;
  useLayoutEffect(() => {
    if (screen) applyTheme(screen.theme);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [theme]);

  const revision = screen?.view.queryRevision;
  useEffect(() => {
    if (screen) setText(screen.view.query);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [revision]);

  const selected = screen?.view.selected;
  useEffect(() => {
    list.current?.querySelector(".selected")?.scrollIntoView({ block: "nearest" });
  }, [selected, screen]);

  const panelOpen = screen?.actionPanel != null;
  useEffect(() => {
    if (!panelOpen) search.current?.focus();
  }, [panelOpen]);

  const openPanel = useMemo(
    () => (screen?.actionPanel ? { panel: screen.actionPanel, title: currentTitle(screen) } : null),
    [screen],
  );
  const panel = useLeaving(openPanel);

  if (!screen) return null;
  const root = screen.view;
  const title = root.type === "command" ? root.title : null;

  const current = root.selected != null ? root.results[root.selected] : undefined;
  // A Form submits with Ctrl+Enter, since Enter belongs to its fields.
  const enter = { ctrl: root.layout.type === "form", shift: false, alt: false, key: "Enter" };

  return (
    <main
      className="launcher"
      onClick={() => send({ type: "clicked", value: { type: "elsewhere" } })}
      onContextMenu={(e) => {
        if (!(e.target instanceof HTMLInputElement)) e.preventDefault();
      }}
    >
      <header className="search-bar">
        <span className="search-glyph">{""}</span>
        {title && <span className="view-title">{title}</span>}
        {root.form ? (
          <span className="search-spacer" />
        ) : (
          <input
            ref={search}
            className="search"
            placeholder={title ? "Search..." : "Search apps, commands and more..."}
            spellCheck={false}
            autoFocus
            value={text}
            onChange={(e) => {
              setText(e.target.value);
              send({ type: "queryChanged", value: e.target.value });
            }}
            onKeyDown={(e) => {
              const input = keyInput(e.nativeEvent, root.layout.type === "grid");
              if (!input) return;
              send(input);
              e.preventDefault();
            }}
          />
        )}
        <div className={screen.busy ? "loading-bar busy" : "loading-bar"} role="progressbar" aria-label="Working" />
      </header>
      {root.form ? (
        <FormView key={`${shown}`} form={root.form} active={!screen.actionPanel && !screen.confirmation} send={send} />
      ) : root.layout.type === "detail" ? (
        <DetailView detail={root.detail} wide />
      ) : root.layout.type === "grid" ? (
        <GridView ref={list} list={root} columns={root.layout.columns} send={send} />
      ) : root.layout.type === "list" && root.layout.detailPane ? (
        <div className="split">
          <ResultList ref={list} list={root} heading={title} send={send} />
          <DetailView detail={root.detail} />
        </div>
      ) : (
        <ResultList ref={list} list={root} heading={title} send={send} />
      )}
      <footer className="footer">
        <span className="footer-result">
          {screen.toast && (
            <span className="toast" role="alert">
              <span className="toast-icon" aria-hidden="true">
                {""}
              </span>
              <span className="toast-title">{screen.toast.title}</span>
              <span className="toast-message">{screen.toast.message}</span>
            </span>
          )}
          {!screen.toast && current && !current.answer && !root.form && (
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
      {panel.shown && (
        <ActionPanel
          key={panel.opened}
          panel={panel.shown.panel}
          title={panel.shown.title}
          closing={panel.closing}
          onClosed={panel.closed}
          send={send}
        />
      )}
      {screen.confirmation && <ConfirmDialog confirmation={screen.confirmation} send={send} />}
    </main>
  );
}
