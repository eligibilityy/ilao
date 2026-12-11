import { useState, type KeyboardEvent, type MouseEvent, type ReactNode, type Ref } from "react";
import { heldKeys, hotkeyChord, isModifier } from "./keys";

export function Keys({ chord }: { chord: string }) {
  return (
    <span className="keys">
      {chord.split("+").map((key) => (
        <kbd key={key}>{key}</kbd>
      ))}
    </span>
  );
}

export function HotkeyRecorder({
  id,
  className,
  ref,
  value,
  resting,
  onRecord,
  onOtherKey,
  ...mouse
}: {
  id?: string;
  className: string;
  ref: Ref<HTMLDivElement>;
  value: string;
  resting: ReactNode;
  onRecord: (chord: string) => void;
  onOtherKey: (e: KeyboardEvent) => void;
  onMouseDown?: (e: MouseEvent) => void;
  onClick?: (e: MouseEvent) => void;
}) {
  const [held, setHeld] = useState<string[]>([]);
  const [complete, setComplete] = useState(false);
  const [shown, setShown] = useState(value);
  if (value !== shown) {
    setShown(value);
    setHeld([]);
    setComplete(true);
  }

  const down = (e: KeyboardEvent) => {
    const chord = hotkeyChord(e.nativeEvent);
    if (chord === undefined) {
      setHeld([]);
      onOtherKey(e);
      return;
    }
    e.preventDefault();
    if (e.repeat) return;
    setHeld(heldKeys(e.nativeEvent));
    setComplete(!isModifier(e.nativeEvent));
    if (chord !== null) onRecord(chord);
  };
  const up = (e: KeyboardEvent) => {
    e.preventDefault();
    const modifiers = heldKeys(e.nativeEvent, false);
    if (!complete || modifiers.length === 0) setHeld(modifiers);
  };

  return (
    <div
      id={id}
      ref={ref}
      className={className}
      tabIndex={0}
      onKeyDown={down}
      onKeyUp={up}
      onBlur={() => setHeld([])}
      {...mouse}
    >
      {held.length > 0 ? (
        <span className="keys held">
          {held.map((key) => (
            <kbd key={key}>{key}</kbd>
          ))}
          {!complete && <kbd className="awaited" />}
        </span>
      ) : (
        resting
      )}
    </div>
  );
}
