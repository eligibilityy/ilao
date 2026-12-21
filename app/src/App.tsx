import { useEffect, useLayoutEffect, useMemo, useRef, useState, type KeyboardEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { DropdownList } from "./bindings/DropdownList";
import type { ScreenModel } from "./bindings/ScreenModel";
import type { ToastKind } from "./bindings/ToastKind";
import { ActionPanel, Keys } from "./ActionPanel";
import { ArgumentBoxes } from "./ArgumentBoxes";
import { ApprovalDialog } from "./ApprovalDialog";
import { ConfirmDialog } from "./ConfirmDialog";
import { FullDetailView, DetailView } from "./DetailView";
import { DropdownButton, DropdownPanel } from "./FilterDropdown";
import { FormView } from "./FormView";
import { GridView } from "./GridView";
import { Logo } from "./Logo";
import { ResultList } from "./ResultList";
import { SettingsView } from "./SettingsView";
import { StoreView } from "./StoreView";
import { Practice, SetupPages } from "./Setup";
import { keyInput, type KeyMode } from "./keys";
import { mouseTarget } from "./mouse";
import { send } from "./send";
import { applyTheme } from "./theme";
import backSvg from "@coolicons/svg/fill/round/arrow-left.svg?raw";
import "./theme.css";

const TOAST_ICONS: Record<ToastKind, string> = { working: "", done: "\uE73E", problem: "\uE7BA" };

function currentTitle(screen: ScreenModel): string {
  const view = screen.view;
  return view.selected != null ? (view.results[view.selected]?.title ?? "") : (view.empty?.title ?? "");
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
  const keyboard = useRef<HTMLElement | null>(null);
  const list = useRef<HTMLDivElement>(null);
  const [timesShown, setTimesShown] = useState(0);
  const [link, setLink] = useState<string | null>(null);

  useEffect(() => {
    const changes = listen<ScreenModel>("screen", (e) => setScreen(e.payload));
    changes.then(() => invoke<ScreenModel | null>("screen")).then((first) => setScreen((newer) => newer ?? first));
    const unlisten = [
      changes,
      listen("prepare-suspend", () =>
        requestAnimationFrame(() => requestAnimationFrame(() => invoke("ready_to_suspend"))),
      ),
      listen("focus-search", () => {
        keyboard.current?.focus();
        if (keyboard.current instanceof HTMLInputElement) keyboard.current.select();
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
    const row = list.current?.querySelector<HTMLElement>(".selected");
    row?.scrollIntoView({ block: "nearest" });
    let heading = row?.previousElementSibling;
    while (heading instanceof HTMLElement && heading.offsetTop === row?.offsetTop)
      heading = heading.previousElementSibling;
    if (heading?.classList.contains("section")) heading.scrollIntoView({ block: "nearest" });
    if (row && row.parentElement?.firstElementChild === row) {
      row.closest(".settings-section")?.scrollIntoView({ block: "nearest" });
    }
  }, [selected, screen]);

  const inSettings = screen?.wide ?? false;
  const wasInSettings = useRef(inSettings);
  const [fromSettings, setFromSettings] = useState(false);
  useLayoutEffect(() => {
    if (wasInSettings.current && !inSettings) setFromSettings(true);
    wasInSettings.current = inSettings;
  }, [inSettings]);

  const panelOpen = screen?.actionPanel != null;
  const editing = screen?.view.settings?.editing ?? false;
  const dropdownOpen =
    screen?.view.dropdown?.list != null ||
    screen?.view.form?.choosing != null ||
    screen?.view.arguments?.choosing != null;
  const approving = screen?.approval != null;
  const focusedArgument = screen?.view.arguments?.focused ?? null;
  useEffect(() => {
    if (!panelOpen && !dropdownOpen && !editing && !approving) keyboard.current?.focus();
  }, [panelOpen, dropdownOpen, editing, approving, focusedArgument, revision]);
  useEffect(() => {
    const keep = () =>
      requestAnimationFrame(() => {
        const input = keyboard.current;
        if (input?.isConnected && document.hasFocus() && document.activeElement === document.body) {
          input.focus({ preventScroll: true });
        }
      });
    document.addEventListener("focusout", keep);
    return () => document.removeEventListener("focusout", keep);
  }, []);

  const openPanel = useMemo(
    () => (screen?.actionPanel ? { panel: screen.actionPanel, title: currentTitle(screen) } : null),
    [screen],
  );
  const panel = useLeaving(openPanel);
  const openOptions = useMemo(() => {
    const { dropdown, form, arguments: typed } = screen?.view ?? {};
    if (form?.choosing) return { list: form.choosing, field: form.fields[form.focused].id };
    if (typed?.choosing && typed.focused !== null) {
      return { list: typed.choosing, field: typed.fields[typed.focused].id };
    }
    return dropdown?.list ? { list: dropdown.list } : null;
  }, [screen]);
  const options = useLeaving<{ list: DropdownList; field?: string }>(openOptions);

  if (!screen) return null;
  if (screen.onlyConfirmation && screen.confirmation) {
    return (
      <main className="launcher alone">
        <ConfirmDialog confirmation={screen.confirmation} style={screen.confirmationStyle} alone send={send} />
      </main>
    );
  }
  const root = screen.view;
  const title = root.type === "command" ? root.title : null;
  const settings = root.settings;
  const form = settings ? null : root.form;
  const reading = !settings && !form && root.layout.type === "detail";

  const hintsInRow = !settings && !form && root.layout.type === "list" && !root.layout.detailPane && !root.empty;
  const toast = screen.toast && (
    <span className={`toast ${screen.toast.kind}`} role={screen.toast.kind === "problem" ? "alert" : "status"}>
      <span className="toast-icon" aria-hidden="true">
        {TOAST_ICONS[screen.toast.kind]}
      </span>
      <span className="toast-title">{screen.toast.title}</span>
      <span className="toast-message">{screen.toast.message}</span>
    </span>
  );
  const typed = root.arguments;
  const mode: KeyMode = settings ? "settings" : typed ? "arguments" : root.layout.type === "grid" ? "grid" : "list";
  const onKeyDown = (e: KeyboardEvent<HTMLElement>) => {
    const input = keyInput(e.nativeEvent, mode, settings ? null : list.current);
    if (!input) return;
    send(e.repeat && input.type === "key" ? { type: "keyRepeated", value: input.value } : input);
    e.preventDefault();
  };
  const { setup } = screen;
  if (setup && ["welcome", "hotkey", "preferences"].includes(setup.step)) {
    return <SetupPages setup={setup} toast={toast} />;
  }
  const primary = link ? (
    <span
      className="hint-primary"
      onMouseDown={(e) => e.preventDefault()}
      onClick={(e) => {
        e.stopPropagation();
        send({ type: "linkClicked", value: link });
      }}
    >
      Open Link <Keys shortcut={{ ctrl: false, shift: false, alt: false, key: "Enter" }} />
    </span>
  ) : (
    root.primaryAction && (
      <span className="hint-primary" {...mouseTarget({ type: "primaryAction" }, send)}>
        {root.primaryAction} <Keys shortcut={root.primaryShortcut} />
      </span>
    )
  );
  const actions = root.hasActions && (
    <span
      className={screen.actionPanel ? "hint-actions open" : "hint-actions"}
      {...mouseTarget({ type: "actionsButton" }, send)}
    >
      Actions <Keys shortcut={screen.actionPanelShortcut} />
    </span>
  );

  const hints = (primary || actions) && (
    <>
      {primary}
      {actions}
    </>
  );

  return (
    <main
      className={["launcher", fromSettings && "from-settings"].filter(Boolean).join(" ")}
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
        {form || reading ? (
          <span className="view-title" onMouseDown={(e) => e.preventDefault()}>
            {title}
          </span>
        ) : (
          <input
            ref={(input) => {
              if (input && focusedArgument === null) keyboard.current = input;
            }}
            className={typed ? "search beside-arguments" : "search"}
            placeholder={settings ? "Search settings…" : (root.placeholder ?? title ?? "What do you need?")}
            spellCheck={false}
            autoFocus
            value={text}
            onChange={(e) => {
              setText(e.target.value);
              send({ type: "queryChanged", value: e.target.value });
            }}
            onClick={(e) => {
              if (focusedArgument === null) return;
              e.stopPropagation();
              send({ type: "clicked", value: { type: "searchBox" } });
            }}
            onKeyDown={onKeyDown}
          />
        )}
        {typed && (
          <ArgumentBoxes
            key={`${root.selected === null ? "" : root.results[root.selected]?.id}/${root.queryRevision}`}
            fields={typed.fields}
            focused={typed.focused}
            keyboard={keyboard}
            onKeyDown={onKeyDown}
            send={send}
          />
        )}
        {root.dropdown && <DropdownButton dropdown={root.dropdown} send={send} />}
        <div className={screen.busy ? "loading-bar busy" : "loading-bar"} role="progressbar" aria-label="Working" />
      </header>
      {settings ? (
        <SettingsView ref={list} list={root} settings={settings} hints={hints} send={send} />
      ) : form ? (
        <FormView
          key={`${timesShown}/${root.queryRevision}`}
          form={form}
          active={!screen.actionPanel && !screen.confirmation && !screen.approval && !form.choosing}
          send={send}
        />
      ) : reading ? (
        <FullDetailView
          key={root.queryRevision}
          detail={root.detail}
          focusable={keyboard}
          onLink={setLink}
          send={send}
        />
      ) : root.shelves ? (
        <StoreView ref={list} list={root} shelves={root.shelves} send={send} />
      ) : root.layout.type === "grid" ? (
        <GridView ref={list} list={root} columns={root.layout.columns} send={send} />
      ) : root.layout.type === "list" && root.layout.detailPane && !root.empty ? (
        <div className="split">
          <ResultList ref={list} list={root} inView={title !== null} send={send} />
          <DetailView detail={root.detail} send={send} />
        </div>
      ) : (
        <ResultList ref={list} list={root} inView={title !== null} hints={hintsInRow && hints} send={send} />
      )}
      {!settings && !hintsInRow && hints && (
        <div className="floating-hints row-hints">
          {root.layout.type === "grid" && !root.shelves && !root.empty && (
            <span className="floating-title">{currentTitle(screen)}</span>
          )}
          {hints}
        </div>
      )}
      {toast && <div className="toast-float">{toast}</div>}
      {setup && <Practice setup={setup} />}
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
      {options.shown && (
        <DropdownPanel
          key={options.opened}
          list={options.shown.list}
          field={options.shown.field}
          closing={options.closing}
          onClosed={options.closed}
          send={send}
        />
      )}
      {screen.approval && <ApprovalDialog approval={screen.approval} send={send} />}
      {screen.confirmation && (
        <ConfirmDialog
          confirmation={screen.confirmation}
          style={screen.confirmationStyle}
          focused={form != null}
          send={send}
        />
      )}
    </main>
  );
}
