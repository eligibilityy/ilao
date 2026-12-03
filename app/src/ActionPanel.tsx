import { useEffect, useRef, useState } from "react";
// Generated from the Rust types by `cargo test -p spotlight-core` (ts-rs); don't edit.
import type { ActionPanel as Panel } from "./bindings/ActionPanel";
import type { Input } from "./bindings/Input";
import type { Shortcut } from "./bindings/Shortcut";
import { IconView } from "./IconView";
import { keyInput, shortcutKeys } from "./keys";
import { mouseTarget } from "./mouse";

/**
 * The Action Panel (Ctrl+K): the selected Result's Actions, with their shortcuts, and
 * a box to search them. A popover above the footer's Actions hint, titled with the
 * Result it acts on. Mounted fresh each time it opens, so the box starts empty.
 */
export function ActionPanel({ panel, title, send }: { panel: Panel; title: string; send: (input: Input) => void }) {
  // Like the main search box, it keeps its own text so typing never waits on the core.
  const [text, setText] = useState("");
  const list = useRef<HTMLUListElement>(null);

  useEffect(() => {
    if (panel.selected != null) list.current?.children[panel.selected]?.scrollIntoView({ block: "nearest" });
  }, [panel.selected, panel.actions]);

  return (
    // A click inside the panel isn't a click elsewhere.
    <div className="action-panel" onClick={(e) => e.stopPropagation()}>
      <h3 className="action-panel-title">{title}</h3>
      <ul ref={list} className="actions">
        {panel.actions.map((a, i) => (
          <li
            key={a.id}
            className={i === panel.selected ? "action selected" : "action"}
            {...mouseTarget({ type: "action", index: i }, send, i === panel.selected)}
          >
            <IconView icon={a.icon} />
            <span className="title">{a.title}</span>
            {a.shortcut && <Keys shortcut={a.shortcut} />}
          </li>
        ))}
        {panel.actions.length === 0 && <li className="action none">No matching actions</li>}
      </ul>
      <input
        className="action-filter"
        placeholder="Search actions..."
        spellCheck={false}
        autoFocus
        value={text}
        onChange={(e) => {
          setText(e.target.value);
          send({ type: "actionFilterChanged", value: e.target.value });
        }}
        onKeyDown={(e) => {
          const input = keyInput(e.nativeEvent);
          if (!input) return;
          send(input);
          e.preventDefault();
        }}
      />
    </div>
  );
}

/** A Shortcut as key caps: [Ctrl] [Shift] [C]. */
export function Keys({ shortcut }: { shortcut: Shortcut }) {
  return (
    <span className="keys">
      {shortcutKeys(shortcut).map((k) => (
        <kbd key={k}>{k}</kbd>
      ))}
    </span>
  );
}
