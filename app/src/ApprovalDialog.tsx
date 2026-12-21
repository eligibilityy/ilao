import { useEffect, useRef } from "react";
import type { Input } from "./bindings/Input";
import type { ScreenModel } from "./bindings/ScreenModel";
import { Keys } from "./ActionPanel";
import { IconView } from "./IconView";
import { keyInput } from "./keys";
import { mouseTarget } from "./mouse";

const CTRL_ENTER = { ctrl: true, shift: false, alt: false, key: "Enter" };
const ESCAPE = { ctrl: false, shift: false, alt: false, key: "Esc" };

export function ApprovalDialog({
  approval,
  send,
}: {
  approval: NonNullable<ScreenModel["approval"]>;
  send: (input: Input) => void;
}) {
  const dialog = useRef<HTMLDivElement>(null);
  useEffect(() => dialog.current?.focus(), [approval.title]);
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      const input = e.repeat ? null : keyInput(e, "list");
      if (input) send(input);
    };
    window.addEventListener("keydown", onKeyDown, { capture: true });
    return () => window.removeEventListener("keydown", onKeyDown, { capture: true });
  }, [send]);

  return (
    <div className="dialog-backdrop" {...mouseTarget({ type: "elsewhere" }, send)}>
      <div
        ref={dialog}
        className="dialog approval"
        role="alertdialog"
        aria-labelledby="approval-title"
        aria-describedby="approval-body"
        tabIndex={-1}
        onClick={(e) => e.stopPropagation()}
      >
        {approval.of > 1 && (
          <span className="approval-count">
            {approval.at} of {approval.of}
          </span>
        )}
        <IconView icon={approval.icon} tile />
        <h3 className="dialog-title" id="approval-title">
          {approval.title}
        </h3>
        <div id="approval-body">
          {approval.description && <p className="dialog-message">{approval.description}</p>}
          {approval.permissions.length > 0 && (
            <>
              <p className="approval-intro">{approval.intro}</p>
              <ul className="approval-permissions">
                {approval.permissions.map((permission) => (
                  <li key={permission}>{permission}</li>
                ))}
              </ul>
            </>
          )}
          {approval.replaces && <p className="dialog-message">Replaces ilao's built-in {approval.replaces}</p>}
        </div>
        <div className="dialog-buttons">
          <button className="dialog-button" tabIndex={-1} {...mouseTarget({ type: "cancel" }, send)}>
            {approval.cancel} <Keys shortcut={ESCAPE} />
          </button>
          <button className="dialog-button primary" tabIndex={-1} {...mouseTarget({ type: "confirm" }, send)}>
            {approval.confirm} <Keys shortcut={CTRL_ENTER} />
          </button>
        </div>
      </div>
    </div>
  );
}
