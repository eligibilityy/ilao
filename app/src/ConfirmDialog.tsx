import { useEffect, useRef } from "react";
import type { Input } from "./bindings/Input";
import type { ScreenModel } from "./bindings/ScreenModel";
import { Keys } from "./ActionPanel";
import { keyInput } from "./keys";
import { mouseTarget } from "./mouse";

const ENTER = { ctrl: false, shift: false, alt: false, key: "Enter" };
const ESCAPE = { ctrl: false, shift: false, alt: false, key: "Esc" };

export function ConfirmDialog({
  confirmation,
  style,
  alone = false,
  focused = alone,
  send,
}: {
  confirmation: NonNullable<ScreenModel["confirmation"]>;
  style: ScreenModel["confirmationStyle"];
  alone?: boolean;
  focused?: boolean;
  send: (input: Input) => void;
}) {
  const dialog = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (focused) dialog.current?.focus();
  }, [focused]);

  const card = (
    <div
      ref={dialog}
      className={alone ? "dialog alone" : "dialog"}
      role="alertdialog"
      aria-label={confirmation.title}
      tabIndex={focused ? -1 : undefined}
      onKeyDown={
        focused
          ? (e) => {
              const input = keyInput(e.nativeEvent, "list");
              if (!input) return;
              send(input);
              e.preventDefault();
            }
          : undefined
      }
      onClick={(e) => e.stopPropagation()}
    >
      <h3 className="dialog-title">{confirmation.title}</h3>
      {confirmation.message && <p className="dialog-message">{confirmation.message}</p>}
      <div className="dialog-buttons">
        <button className="dialog-button" tabIndex={-1} {...mouseTarget({ type: "cancel" }, send)}>
          Cancel <Keys shortcut={ESCAPE} />
        </button>
        <button
          className={style === "destructive" ? "dialog-button primary destructive" : "dialog-button primary"}
          tabIndex={-1}
          {...mouseTarget({ type: "confirm" }, send)}
        >
          {confirmation.confirmTitle} <Keys shortcut={ENTER} />
        </button>
      </div>
    </div>
  );
  if (alone) return card;
  return (
    <div className="dialog-backdrop" {...mouseTarget({ type: "cancel" }, send)}>
      {card}
    </div>
  );
}
