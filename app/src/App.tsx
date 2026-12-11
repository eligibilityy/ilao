import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { ScreenModel } from "./bindings/ScreenModel";
import { ActionPanel, Keys } from "./ActionPanel";
import { ConfirmDialog } from "./ConfirmDialog";
import { DetailView } from "./DetailView";
import { FormView } from "./FormView";
import { GridView } from "./GridView";
import { IconView } from "./IconView";
import { Logo } from "./Logo";
import { ResultList } from "./ResultList";
import { SettingsView } from "./SettingsView";
import { keyInput } from "./keys";
import { mouseTarget } from "./mouse";
import { send } from "./send";
import { applyTheme } from "./theme";
import backSvg from "lucide-static/icons/arrow-left.svg?raw";
import "./theme.css";

function currentTitle(screen: ScreenModel): string {
  const view = screen.view;
  return view.selected != null ? (view.results[view.selected]?.title ?? "") : "";
}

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
  const [text, setText] = useState("");
  const search = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const [timesShown, setTimesShown] = useState(0);

  useEffect(() => {
    const changes = listen<ScreenModel>("screen", (e) => setScreen(e.payload));
    changes.then(() => invoke<ScreenModel>("screen")).then((first) => setScreen((newer) => newer ?? first));
    const unlisten = [
      changes,
      listen("prepare-suspend", () =>
        requestAnimationFrame(() => requestAnimationFrame(() => invoke("ready_to_suspend"))),
      ),
      listen("focus-search", () => {
        search.current?.focus();
        search.current?.select();
        setTimesShown((n) => n + 1);
      }),
    ];
    return () => unlisten.forEach((u) => u.then((f) => f()));
  }, []);

  const ready = screen !== null;
  useEffect(() => {
    if (ready) requestAnimationFrame(() => requestAnimationFrame(() => invoke("painted")));
  }, [ready]);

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
  useLayoutEffect(() => {
    const row = list.current?.querySelector(".selected");
    row?.scrollIntoView({ block: "nearest" });
    const heading = row?.previousElementSibling;
    if (heading?.classList.contains("section")) heading.scrollIntoView({ block: "nearest" });
    if (row && row.parentElement?.firstElementChild === row) {
      row.closest(".settings-section")?.scrollIntoView({ block: "nearest" });
    }
  }, [selected, screen]);

  const inSettings = screen?.view.settings != null;
  const wasInSettings = useRef(inSettings);
  const [fromSettings, setFromSettings] = useState(false);
  useLayoutEffect(() => {
    if (wasInSettings.current && !inSettings) setFromSettings(true);
    wasInSettings.current = inSettings;
  }, [inSettings]);

  const panelOpen = screen?.actionPanel != null;
  const editing = screen?.view.settings?.editing ?? false;
  useEffect(() => {
    if (!panelOpen && !editing) search.current?.focus();
  }, [panelOpen, editing]);

  const openPanel = useMemo(
    () => (screen?.actionPanel ? { panel: screen.actionPanel, title: currentTitle(screen) } : null),
    [screen],
  );
  const panel = useLeaving(openPanel);

  if (!screen) return null;
  if (screen.onlyConfirmation && screen.confirmation) {
    return (
      <main className="launcher alone">
        <ConfirmDialog confirmation={screen.confirmation} alone send={send} />
      </main>
    );
  }
  const root = screen.view;
  const title = root.type === "command" ? root.title : null;
  const settings = root.settings;
  const form = settings ? null : root.form;

  const current = root.selected != null ? root.results[root.selected] : undefined;
  const hintsInRow = !settings && !form && root.layout.type === "list" && !root.layout.detailPane;
  const toast = screen.toast && (
    <span className={`toast ${screen.toast.kind}`} role={screen.toast.kind === "problem" ? "alert" : "status"}>
      <span className="toast-icon" aria-hidden="true">
        {screen.toast.kind === "problem" ? "\uE7BA" : "\uE73E"}
      </span>
      <span className="toast-title">{screen.toast.title}</span>
      <span className="toast-message">{screen.toast.message}</span>
    </span>
  );
  const footer = !settings && !hintsInRow;
  const primary = root.primaryAction && (
    <span className="hint-primary" {...mouseTarget({ type: "primaryAction" }, send)}>
      {root.primaryAction} <Keys shortcut={root.primaryShortcut} />
    </span>
  );
  const actions = root.hasActions && (
    <span
      className={screen.actionPanel ? "hint-actions open" : "hint-actions"}
      {...mouseTarget({ type: "actionsButton" }, send)}
    >
      Actions <Keys shortcut={screen.actionPanelShortcut} />
    </span>
  );

  const hints = (
    <>
      {primary}
      {actions}
    </>
  );

  return (
    <main
      className={["launcher", fromSettings && "from-settings", !footer && "no-footer"].filter(Boolean).join(" ")}
      onAnimationEnd={(e) => {
        if (e.animationName === "launcher-in") setFromSettings(false);
      }}
      onClick={() => send({ type: "clicked", value: { type: "elsewhere" } })}
      onContextMenu={(e) => {
        if (!(e.target instanceof HTMLInputElement)) e.preventDefault();
      }}
    >
      <header className="search-bar">
        {title ? (
          <button
            className="back"
            aria-label="Back"
            tabIndex={-1}
            {...mouseTarget({ type: "back" }, send)}
            dangerouslySetInnerHTML={{ __html: backSvg }}
          />
        ) : (
          <Logo className="search-logo" />
        )}
        {form ? (
          <span className="view-title">{title}</span>
        ) : (
          <input
            ref={search}
            className="search"
            placeholder={settings ? "Search settings…" : (title ?? "What do you need?")}
            spellCheck={false}
            autoFocus
            value={text}
            onChange={(e) => {
              setText(e.target.value);
              send({ type: "queryChanged", value: e.target.value });
            }}
            onKeyDown={(e) => {
              const mode = settings ? "settings" : root.layout.type === "grid" ? "grid" : "list";
              const input = keyInput(e.nativeEvent, mode);
              if (!input) return;
              send(input);
              e.preventDefault();
            }}
          />
        )}
        <div className={screen.busy ? "loading-bar busy" : "loading-bar"} role="progressbar" aria-label="Working" />
      </header>
      {settings ? (
        <SettingsView
          ref={list}
          list={root}
          settings={settings}
          hints={(root.primaryAction || root.hasActions) && hints}
          send={send}
        />
      ) : form ? (
        <FormView key={timesShown} form={form} active={!screen.actionPanel && !screen.confirmation} send={send} />
      ) : root.layout.type === "detail" ? (
        <DetailView detail={root.detail} wide />
      ) : root.layout.type === "grid" ? (
        <GridView ref={list} list={root} columns={root.layout.columns} send={send} />
      ) : root.layout.type === "list" && root.layout.detailPane ? (
        <div className="split">
          <ResultList ref={list} list={root} inView={title !== null} send={send} />
          <DetailView detail={root.detail} />
        </div>
      ) : (
        <ResultList ref={list} list={root} inView={title !== null} hints={hintsInRow && hints} send={send} />
      )}
      {!footer ? (
        toast && <div className="toast-float">{toast}</div>
      ) : (
        <footer className="footer">
          <span className="footer-result">
            {toast}
            {!screen.toast && current && !current.answer && !form && (
              <>
                <IconView icon={current.icon} tile />
                {current.title}
              </>
            )}
          </span>
          {primary}
          {primary && actions && <span className="footer-divider" />}
          {actions}
        </footer>
      )}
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
