import { Fragment, useLayoutEffect, useRef, useState, type Ref } from "react";
import type { Control } from "./bindings/Control";
import type { Field } from "./bindings/Field";
import type { Input } from "./bindings/Input";
import type { ListView } from "./bindings/ListView";
import type { SettingsScreen } from "./bindings/SettingsScreen";
import { IconView } from "./IconView";
import { hotkeyChord } from "./keys";
import { mouseTarget } from "./mouse";

type Send = (input: Input) => void;

function classes(...names: (string | false)[]) {
  return names.filter(Boolean).join(" ");
}

export function SettingsView({
  list,
  settings,
  ref,
  send,
}: {
  list: ListView;
  settings: SettingsScreen;
  ref: Ref<HTMLDivElement>;
  send: Send;
}) {
  const sidebar = useRef<HTMLElement>(null);
  useLayoutEffect(() => {
    sidebar.current?.querySelector(".current")?.scrollIntoView({ block: "nearest" });
  }, [settings.category]);
  const page = settings.sidebar[settings.category];
  const editor = settings.editing ? list.form?.fields[0] : undefined;
  const groups = cards(list);
  const hero = groups.length > 1 && !groups[0].title && groups[0].rows.length === 1 ? groups.shift() : undefined;

  const rowView = (i: number) => {
    const row = list.results[i];
    const selected = settings.inPage && i === list.selected;
    const controls = settings.controls[i] ?? [];
    const error = (selected && editor?.error) || controls.find((c) => c.error)?.error;
    const controlViews = controls.map((control, j) => {
      const focused = selected && j === settings.control;
      return (
        <ControlView
          key={control.id}
          control={control}
          focused={focused}
          editor={focused ? editor : undefined}
          send={send}
          {...mouseTarget({ type: "control", index: [i, j] }, send)}
        />
      );
    });
    const errorView = error && (
      <span className="settings-error" role="alert">
        {error}
      </span>
    );
    if (hero && i === hero.rows[0]) {
      return (
        <header
          key={row.id}
          className={classes("settings-hero", selected && "selected")}
          {...mouseTarget({ type: "result", index: i }, send)}
        >
          <IconView icon={row.icon} tile />
          <h1>{row.title}</h1>
          {row.subtitle && <p>{row.subtitle}</p>}
          {errorView}
          {controlViews.length > 0 && <div className="settings-hero-controls">{controlViews}</div>}
        </header>
      );
    }
    return (
      <div
        key={row.id}
        className={classes("settings-row", selected && "selected")}
        {...mouseTarget({ type: "result", index: i }, send)}
      >
        <IconView icon={row.icon} />
        <div className="settings-text">
          <span className="title">{row.title}</span>
          {row.subtitle && <span className="settings-subtitle">{row.subtitle}</span>}
          {errorView}
        </div>
        <div className="settings-controls">{controlViews}</div>
      </div>
    );
  };

  return (
    <div className="settings">
      <nav ref={sidebar} className="settings-sidebar" aria-label="Settings">
        {settings.sidebar.map((item, i) => {
          const heading = item.group && item.group !== settings.sidebar[i - 1]?.group;
          return (
            <Fragment key={item.id}>
              {heading && <h2 className="settings-group">{item.group}</h2>}
              <div
                className={classes(
                  "settings-item",
                  i === settings.category && "current",
                  i === settings.category && !settings.inPage && "focused",
                  item.dimmed && "dimmed",
                )}
                aria-current={i === settings.category ? "page" : undefined}
                {...mouseTarget({ type: "sidebar", index: i }, send)}
              >
                <IconView icon={item.icon} tile />
                <span className="title">{item.title}</span>
              </div>
            </Fragment>
          );
        })}
      </nav>
      <div key={page?.id} ref={ref} className={classes("settings-page", settings.dimmed && "dimmed")}>
        {hero ? rowView(hero.rows[0]) : page && <h1 className="settings-heading">{page.title}</h1>}
        {groups.map((group) => (
          <section key={group.rows[0]} className="settings-section">
            {group.title && <h2 className="settings-section-title">{group.title}</h2>}
            <div className="settings-card">{group.rows.map(rowView)}</div>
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
  send,
  ...mouse
}: {
  control: Control;
  focused: boolean;
  editor: Field | undefined;
  send: Send;
} & ReturnType<typeof mouseTarget>) {
  const kind = control.kind;
  const ring = focused && !editor ? "focused" : false;
  if (editor) return <Editor field={editor} send={send} />;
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
    case "hotkey":
      return (
        <span className={classes("chip", "hotkey", !kind.value && "unset", kind.dimmed && "dimmed", ring)} {...mouse}>
          {kind.value ? <Keys chord={kind.value} /> : "Add Hotkey"}
        </span>
      );
    case "dropdown":
      return (
        <span className={classes("chip", ring)} title={kind.title} {...mouse}>
          {kind.options.find((o) => o.value === kind.value)?.title ?? kind.value}
        </span>
      );
    case "button":
      return (
        <span className={classes("chip", "button", ring)} {...mouse}>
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

export function Keys({ chord }: { chord: string }) {
  return (
    <span className="keys">
      {chord.split("+").map((key) => (
        <kbd key={key}>{key}</kbd>
      ))}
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
      send({ type: "key", value: e.key === "Enter" ? "enter" : "escape" });
    } else if (e.key === "Tab") {
      e.preventDefault();
    }
  };
  const keep = {
    onMouseDown: (e: React.MouseEvent) => e.stopPropagation(),
    onClick: (e: React.MouseEvent) => e.stopPropagation(),
  };
  switch (field.kind.type) {
    case "hotkey": {
      const record = (e: React.KeyboardEvent) => {
        e.stopPropagation();
        const recorded = hotkeyChord(e.nativeEvent);
        e.preventDefault();
        if (recorded === undefined) {
          if (e.key === "Escape") send({ type: "key", value: "escape" });
          return;
        }
        if (recorded !== null) change(recorded);
      };
      const chord = String(field.value);
      return (
        <span className="chip hotkey recording" tabIndex={0} ref={(e) => e?.focus()} onKeyDown={record} {...keep}>
          {chord ? <Keys chord={chord} /> : "Press keys…"}
        </span>
      );
    }
    case "dropdown":
      return (
        <select
          className="chip-input"
          autoFocus
          value={String(field.value)}
          onChange={(e) => change(e.target.value)}
          onKeyDown={stop}
          {...keep}
        >
          {field.kind.options.map((option) => (
            <option key={option.value} value={option.value}>
              {option.title}
            </option>
          ))}
        </select>
      );
    default:
      return (
        <input
          className="chip-input"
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
