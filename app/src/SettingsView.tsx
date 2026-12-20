import { Fragment, useLayoutEffect, useRef, useState, type ReactNode, type Ref } from "react";
import type { Control } from "./bindings/Control";
import type { Field } from "./bindings/Field";
import type { Input } from "./bindings/Input";
import type { ListView } from "./bindings/ListView";
import type { SettingsScreen } from "./bindings/SettingsScreen";
import type { SidebarItem } from "./bindings/SidebarItem";
import type { HotkeyRecording } from "./bindings/HotkeyRecording";
import { Keys, RecorderPanel } from "./HotkeyRecorder";
import { IconView } from "./IconView";
import { escapeInput } from "./keys";
import { mouseTarget } from "./mouse";
import { ThemePreview } from "./ThemePreview";
import logo from "../src-tauri/icons/ilao.svg";

type Send = (input: Input) => void;

const ABOUT = "about";
const LAUNCHER_HOTKEY = "hotkey";

function classes(...names: (string | false)[]) {
  return names.filter(Boolean).join(" ");
}

export function SettingsView({
  list,
  settings,
  hints,
  ref,
  send,
}: {
  list: ListView;
  settings: SettingsScreen;
  hints: ReactNode;
  ref: Ref<HTMLDivElement>;
  send: Send;
}) {
  const plugins = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    plugins.current?.querySelector(".current")?.scrollIntoView({ block: "nearest" });
  }, [settings.category]);
  const category = settings.sidebar[settings.category];
  const editor = settings.editing ? list.form?.fields[0] : undefined;
  const groups = cards(list);
  const own =
    groups.length > 1 && !groups[0].title && groups[0].rows.length === 1 ? groups.shift()!.rows[0] : undefined;
  const grid = settings.columns > 1;

  const rowParts = (i: number) => {
    const selected = settings.inPage && i === list.selected;
    const controls = settings.controls[i] ?? [];
    const error = (selected && !settings.recording && editor?.error) || controls.find((c) => c.error)?.error;
    return {
      row: list.results[i],
      controls: controls.map((control, j) => {
        const focused = selected && j === settings.control;
        return (
          <ControlView
            key={control.id}
            control={control}
            focused={focused}
            editor={focused ? editor : undefined}
            recording={focused ? settings.recording : null}
            rowTitle={list.results[i]?.title ?? ""}
            send={send}
            {...mouseTarget({ type: "control", index: [i, j] }, send)}
          />
        );
      }),
      error: error && (
        <span className="settings-error" role="alert">
          {error}
        </span>
      ),
      selected: selected && "selected",
      mouse: mouseTarget({ type: "result", index: i }, send),
    };
  };

  const header = () => {
    const parts = own !== undefined ? rowParts(own) : undefined;
    if (category?.id === ABOUT) {
      return (
        <header className={classes("settings-about", parts?.selected ?? false)} {...parts?.mouse}>
          <img src={logo} alt="" />
          <h1>{parts?.row.title}</h1>
          <p>{parts?.row.subtitle}</p>
        </header>
      );
    }
    return (
      <header className={classes("settings-header", parts?.selected ?? false)} {...parts?.mouse}>
        <IconView icon={category?.icon ?? null} tile />
        <div className="settings-text">
          <h1>{category?.title}</h1>
          {parts?.row.subtitle && <p>{parts.row.subtitle}</p>}
          {parts?.error}
        </div>
        {parts?.controls}
      </header>
    );
  };

  const rowView = (i: number) => {
    const { row, controls, error, selected, mouse } = rowParts(i);
    return (
      <div key={row.id} className={classes("settings-row", selected)} {...mouse}>
        <div className="settings-text">
          <span className="title">{row.title}</span>
          {row.subtitle && <span className="settings-subtitle">{row.subtitle}</span>}
          {error}
        </div>
        <div className="settings-controls">{controls}</div>
      </div>
    );
  };

  const themeView = (i: number) => {
    const { row, controls, selected, mouse } = rowParts(i);
    const theme = settings.controls[i]?.map((c) => c.kind).find((k) => k.type === "theme");
    return (
      <div key={row.id} className={classes("theme-card", selected, !!theme?.current && "kept")} {...mouse}>
        <ThemePreview preview={theme?.preview ?? []} />
        <div className="theme-name">
          <span className="title">{row.title}</span>
          {controls}
        </div>
      </div>
    );
  };

  const sidebarItem = (item: SidebarItem, i: number) => {
    const current = i === settings.category;
    return (
      <div
        key={item.id}
        className={classes(
          "settings-item",
          current && "current",
          current && !settings.inPage && "focused",
          item.dimmed && "dimmed",
        )}
        aria-current={current ? "page" : undefined}
        {...mouseTarget({ type: "sidebar", index: i }, send)}
      >
        {item.id === ABOUT ? <img className="icon" src={logo} alt="" /> : <IconView icon={item.icon} tile />}
        <span className="title">{item.title}</span>
        {item.dimmed && <span className="settings-off">Off</span>}
      </div>
    );
  };
  const items = settings.sidebar.map((item, i) => ({ grouped: item.group !== null, view: sidebarItem(item, i) }));
  const first = items.findIndex((item) => item.grouped);

  const shownHints = !settings.recording && settings.inPage && hints;

  return (
    <div className="settings">
      <nav className="settings-sidebar" aria-label="Settings">
        <div>{items.filter((item, i) => !item.grouped && i < first).map((item) => item.view)}</div>
        <div ref={plugins} className="settings-plugins">
          <h2>{settings.sidebar[first]?.group}</h2>
          {items.filter((item) => item.grouped).map((item) => item.view)}
        </div>
        <div>{items.filter((item, i) => !item.grouped && i > first).map((item) => item.view)}</div>
      </nav>
      <div key={category?.id} ref={ref} className={classes("settings-page", settings.dimmed && "dimmed")}>
        {header()}
        {groups.map((group) => (
          <section key={group.rows[0]} className="settings-section">
            {group.title && <h2>{group.title}</h2>}
            {grid ? (
              <div className="theme-grid" style={{ gridTemplateColumns: `repeat(${settings.columns}, 1fr)` }}>
                {group.rows.map(themeView)}
              </div>
            ) : (
              <div className="settings-card">{group.rows.map(rowView)}</div>
            )}
          </section>
        ))}
        {settings.notes.length > 0 && (
          <dl className="settings-notes">
            {settings.notes.map((note) => (
              <Fragment key={note.label}>
                <dt>{note.label}</dt>
                <dd>{note.text}</dd>
              </Fragment>
            ))}
          </dl>
        )}
      </div>
      {shownHints && <div className="floating-hints row-hints">{shownHints}</div>}
    </div>
  );
}

function cards(list: ListView): { title: string; rows: number[] }[] {
  const starts = list.sections.length > 0 ? list.sections : [{ title: "", start: 0 }];
  return starts
    .map((section, k) => {
      const end = starts[k + 1]?.start ?? list.results.length;
      return { title: section.title, rows: list.results.slice(section.start, end).map((_, j) => section.start + j) };
    })
    .filter((group) => group.rows.length > 0);
}

function ControlView({
  control,
  focused,
  editor,
  recording,
  rowTitle,
  send,
  ...mouse
}: {
  control: Control;
  focused: boolean;
  editor: Field | undefined;
  recording: HotkeyRecording | null;
  rowTitle: string;
  send: Send;
} & ReturnType<typeof mouseTarget>) {
  const kind = control.kind;
  const choosing = editor?.kind.type === "dropdown";
  const ring = focused && (!editor || choosing) ? "focused" : false;
  if (recording) return <SettingsRecorder field={editor} recording={recording} send={send} />;
  if (editor && !choosing) return <Editor field={editor} send={send} />;
  switch (kind.type) {
    case "switch":
      return (
        <span
          className={classes("switch", kind.on && "on", kind.disabled && "disabled", ring)}
          role="switch"
          aria-checked={kind.on}
          {...mouse}
        />
      );
    case "text":
      return (
        <span className={classes("chip", "text", !kind.value && "unset", ring)} title={kind.title} {...mouse}>
          {kind.value || kind.placeholder || kind.title}
        </span>
      );
    case "password":
      return (
        <span className={classes("chip", "text", !kind.set && "unset", ring)} title={kind.title} {...mouse}>
          {kind.set ? "••••••••" : kind.placeholder || kind.title}
        </span>
      );
    case "hotkey":
      return (
        <span className={classes("chip", "hotkey", !kind.value && "unset", kind.dimmed && "dimmed", ring)} {...mouse}>
          {kind.value ? <Keys chord={kind.value} /> : "Record Hotkey"}
        </span>
      );
    case "dropdown":
      return (
        <span
          id={choosing ? `field-${control.id}` : undefined}
          className={classes("chip", ring)}
          title={kind.title}
          {...mouse}
        >
          {kind.options.find((o) => o.value === kind.value)?.title ?? kind.value}
        </span>
      );
    case "button":
      return (
        <span
          className={classes("chip", "button", ring)}
          role="button"
          aria-label={`${rowTitle}, ${kind.title}`}
          {...mouse}
        >
          {kind.title}
        </span>
      );
    case "theme":
      return kind.current ? (
        <span className={classes("tag", "current", ring)} {...mouse}>
          Current
        </span>
      ) : (
        <span className={classes("chip", "button", ring)} {...mouse}>
          Use
        </span>
      );
  }
}

function SettingsRecorder({
  field,
  recording,
  send,
}: {
  field: Field | undefined;
  recording: HotkeyRecording;
  send: Send;
}) {
  const verdict = recording.verdict;
  const tone = !verdict
    ? ""
    : verdict.type === "refused"
      ? "danger"
      : verdict.type === "saved" && !verdict.warning
        ? ""
        : "warn";
  return (
    <span className="recorder-anchor">
      <span className={classes("chip", "recording", tone && `tone-${tone}`)}>
        {verdict?.type === "saved" ? (
          <Keys chord={verdict.hotkey} />
        ) : (
          <span className="recorder-word">Recording…</span>
        )}
      </span>
      <RecorderPanel
        className="recorder-popover"
        recording={recording}
        removable={Boolean(recording.hotkey) && field?.id !== LAUNCHER_HOTKEY}
        send={send}
      />
    </span>
  );
}

function Editor({ field, send }: { field: Field; send: Send }) {
  const [text, setText] = useState(String(field.value));
  const change = (value: string) => send({ type: "fieldChanged", value: { field: field.id, value } });
  const stop = (e: React.KeyboardEvent) => {
    e.stopPropagation();
    if (e.key === "Enter" || e.key === "Escape") {
      e.preventDefault();
      send(e.key === "Enter" ? { type: "key", value: "enter" } : escapeInput(e));
    } else if (e.key === "Tab") {
      e.preventDefault();
    }
  };
  const keep = {
    onMouseDown: (e: React.MouseEvent) => e.stopPropagation(),
    onClick: (e: React.MouseEvent) => e.stopPropagation(),
  };
  switch (field.kind.type) {
    default:
      return (
        <input
          className="chip-input"
          type={field.kind.type === "password" ? "password" : "text"}
          autoComplete="off"
          autoFocus
          spellCheck={false}
          placeholder={field.placeholder ?? undefined}
          value={text}
          onChange={(e) => {
            setText(e.target.value);
            change(e.target.value);
          }}
          onKeyDown={stop}
          {...keep}
        />
      );
  }
}
