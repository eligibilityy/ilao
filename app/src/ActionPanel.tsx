import { Fragment, useLayoutEffect, useRef } from "react";
import type { ActionPanel as Panel } from "./bindings/ActionPanel";
import type { Input } from "./bindings/Input";
import type { Shortcut } from "./bindings/Shortcut";
import type { HotkeyRecording } from "./bindings/HotkeyRecording";
import { FilterInput } from "./FilterInput";
import { HotkeyRecorder, Keys as HotkeyKeys } from "./HotkeyRecorder";
import { IconView } from "./IconView";
import { escapeInput, shortcutKeys } from "./keys";
import { mouseTarget } from "./mouse";
import { SectionHeading } from "./SectionHeading";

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
    const row = list.current?.querySelector(".selected");
    row?.scrollIntoView({ block: "nearest" });
    const heading = row?.previousElementSibling;
    if (heading?.classList.contains("section")) heading.scrollIntoView({ block: "nearest" });
  }, [panel.selected, panel.actions]);

  const { recording } = panel;
  return (
    <div
      className={closing ? "action-panel closing" : "action-panel"}
      inert={closing}
      onClick={(e) => e.stopPropagation()}
      onAnimationEnd={() => closing && onClosed()}
    >
      <h3 className="action-panel-title">{title}</h3>
      {recording ? (
        <Recorder recording={recording} send={send} />
      ) : (
        <>
          <ul ref={list} className="actions">
            {panel.actions.map((a, i) => (
              <Fragment key={a.id}>
                <SectionHeading sections={panel.sections} at={i} />
                <li
                  className={`action${i === panel.selected ? " selected" : ""}${a.style === "destructive" ? " destructive" : ""}`}
                  {...mouseTarget({ type: "action", index: i }, send)}
                >
                  <IconView icon={a.icon} />
                  <span className="title">{a.title}</span>
                  {a.shortcut && <Keys shortcut={a.shortcut} />}
                </li>
              </Fragment>
            ))}
            {panel.actions.length === 0 && <li className="action none">No matching actions</li>}
          </ul>
          <FilterInput
            className="action-filter"
            placeholder="Search actions..."
            type="actionFilterChanged"
            list={list}
            send={send}
          />
        </>
      )}
    </div>
  );
}

function Recorder({ recording, send }: { recording: HotkeyRecording; send: (input: Input) => void }) {
  return (
    <div className="action-recorder" onMouseDown={(e) => e.preventDefault()}>
      <HotkeyRecorder
        ref={(e) => e?.focus()}
        className="action-recorder-keys"
        value={recording.hotkey ?? ""}
        resting={recording.hotkey ? <HotkeyKeys chord={recording.hotkey} /> : "Press keys…"}
        onRecord={(chord) => send({ type: "fieldChanged", value: { field: "hotkey", value: chord } })}
        onOtherKey={(e) => {
          e.preventDefault();
          if (e.key === "Escape") send(escapeInput(e));
        }}
      />
      <p className={recording.error ? "action-recorder-note problem" : "action-recorder-note"} role="status">
        {recording.error ?? "Press the keys that should run this anywhere in Windows"}
      </p>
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
