import { useLayoutEffect, useRef } from "react";
import type { ActionPanel as Panel } from "./bindings/ActionPanel";
import type { Input } from "./bindings/Input";
import type { Shortcut } from "./bindings/Shortcut";
import { FilterInput } from "./FilterInput";
import { IconView } from "./IconView";
import { shortcutKeys } from "./keys";
import { mouseTarget } from "./mouse";

export function ActionPanel({
  panel,
  title,
  closing,
  onClosed,
  send,
}: {
  panel: Panel;
  title: string;
  closing: boolean;
  onClosed: () => void;
  send: (input: Input) => void;
}) {
  const list = useRef<HTMLUListElement>(null);

  useLayoutEffect(() => {
    if (panel.selected != null) list.current?.children[panel.selected]?.scrollIntoView({ block: "nearest" });
  }, [panel.selected, panel.actions]);

  return (
    <div
      className={closing ? "action-panel closing" : "action-panel"}
      inert={closing}
      onClick={(e) => e.stopPropagation()}
      onAnimationEnd={() => closing && onClosed()}
    >
      <h3 className="action-panel-title">{title}</h3>
      <ul ref={list} className="actions">
        {panel.actions.map((a, i) => (
          <li
            key={a.id}
            className={i === panel.selected ? "action selected" : "action"}
            {...mouseTarget({ type: "action", index: i }, send)}
          >
            <IconView icon={a.icon} />
            <span className="title">{a.title}</span>
            {a.shortcut && <Keys shortcut={a.shortcut} />}
          </li>
        ))}
        {panel.actions.length === 0 && <li className="action none">No matching actions</li>}
      </ul>
      <FilterInput className="action-filter" placeholder="Search actions..." type="actionFilterChanged" send={send} />
    </div>
  );
}

export function Keys({ shortcut }: { shortcut: Shortcut }) {
  return (
    <span className="keys">
      {shortcutKeys(shortcut).map((k) => (
        <kbd key={k}>{k}</kbd>
      ))}
    </span>
  );
}
