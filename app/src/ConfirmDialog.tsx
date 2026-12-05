import type { Input } from "./bindings/Input";
import type { ScreenModel } from "./bindings/ScreenModel";
import { Keys } from "./ActionPanel";
import { mouseTarget } from "./mouse";

const ENTER = { ctrl: false, shift: false, alt: false, key: "Enter" };
const ESCAPE = { ctrl: false, shift: false, alt: false, key: "Esc" };

// Enter and Escape reach the core from the search box, which keeps the focus.
export function ConfirmDialog({
  confirmation,
  send,
}: {
  confirmation: NonNullable<ScreenModel["confirmation"]>;
  send: (input: Input) => void;
}) {
  return (
    <div className="dialog-backdrop" {...mouseTarget({ type: "cancel" }, send)}>
      <div className="dialog" role="alertdialog" aria-label={confirmation.title} onClick={(e) => e.stopPropagation()}>
        <h3 className="dialog-title">{confirmation.title}</h3>
        {confirmation.message && <p className="dialog-message">{confirmation.message}</p>}
        <div className="dialog-buttons">
          <button className="dialog-button" {...mouseTarget({ type: "cancel" }, send)}>
            Cancel <Keys shortcut={ESCAPE} />
          </button>
          <button className="dialog-button destructive" {...mouseTarget({ type: "confirm" }, send)}>
            {confirmation.confirmTitle} <Keys shortcut={ENTER} />
          </button>
        </div>
      </div>
    </div>
  );
}
