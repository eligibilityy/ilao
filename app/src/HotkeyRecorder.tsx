import { useState, type KeyboardEvent, type MouseEvent, type ReactNode, type Ref } from "react";
import type { HotkeyRecording } from "./bindings/HotkeyRecording";
import type { Input } from "./bindings/Input";
import type { RecordingVerdict } from "./bindings/RecordingVerdict";
import { escapeInput, heldKeys, hotkeyChord, isModifier } from "./keys";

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
  onHeld,
  onOtherKey,
  ...mouse
}: {
  id?: string;
  className: string;
  ref: Ref<HTMLDivElement>;
  value: string;
  resting: ReactNode;
  onRecord: (chord: string) => void;
  onHeld?: (holding: boolean) => void;
  onOtherKey: (e: KeyboardEvent) => void;
  onMouseDown?: (e: MouseEvent) => void;
  onClick?: (e: MouseEvent) => void;
}) {
  const [held, setHeldKeys] = useState<string[]>([]);
  const [complete, setComplete] = useState(false);
  const setHeld = (keys: string[], whole = complete) => {
    setHeldKeys(keys);
    onHeld?.(keys.length > 0 && !whole);
  };
  const [shown, setShown] = useState(value);
  if (value !== shown) {
    setShown(value);
    setHeldKeys([]);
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
    const whole = !isModifier(e.nativeEvent);
    setHeld(heldKeys(e.nativeEvent), whole);
    setComplete(whole);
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
      onBlur={() => setHeld([], true)}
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

type Tone = "listen" | "ok" | "warn" | "danger";

function toneOf(verdict: RecordingVerdict | null): Tone {
  if (!verdict) return "listen";
  if (verdict.type === "refused") return "danger";
  if (verdict.type === "clash" || verdict.warning) return "warn";
  return "ok";
}

function statusOf(verdict: RecordingVerdict | null, holding: boolean): ReactNode {
  if (!verdict) return holding ? "Now press another key" : "Hold Ctrl, Alt or Win, then press a key";
  switch (verdict.type) {
    case "refused":
      return verdict.problem;
    case "clash":
      return (
        <>
          Already the Hotkey for <b>{verdict.command}</b> ({verdict.plugin})
        </>
      );
    case "saved":
      if (verdict.takenFrom)
        return (
          <>
            Saved, and removed from <b>{verdict.takenFrom}</b>
          </>
        );
      return `Saved. ${verdict.warning ?? ""}`;
  }
}

function chordOf(verdict: RecordingVerdict | null): string | undefined {
  return verdict && verdict.type !== "refused" ? verdict.hotkey : undefined;
}

export function RecorderPanel({
  recording,
  removable,
  className,
  send,
}: {
  recording: HotkeyRecording;
  removable: boolean;
  className?: string;
  send: (input: Input) => void;
}) {
  const [holding, setHolding] = useState(false);
  const { verdict } = recording;
  const tone = toneOf(verdict);
  const shown = chordOf(verdict);
  const hint = (label: string, key: string, input: Input) => (
    <span
      onMouseDown={(e) => e.preventDefault()}
      onClick={(e) => {
        e.stopPropagation();
        send(input);
      }}
    >
      {label} <Keys chord={key} />
    </span>
  );
  return (
    <div
      className={["recorder", `tone-${tone}`, className].filter(Boolean).join(" ")}
      onMouseDown={(e) => {
        e.preventDefault();
        e.stopPropagation();
      }}
      onClick={(e) => e.stopPropagation()}
      onKeyDownCapture={(e) => {
        const bare = !e.ctrlKey && !e.altKey && !e.shiftKey && !e.metaKey;
        if (e.key === "Enter" && bare && verdict?.type === "clash") {
          e.preventDefault();
          e.stopPropagation();
          send({ type: "key", value: "enter" });
        }
      }}
    >
      <HotkeyRecorder
        ref={(e) => e?.focus()}
        className="recorder-keys"
        value={shown ?? ""}
        resting={shown ? <Keys chord={shown} /> : <span className="recorder-waiting">Recording…</span>}
        onRecord={(chord) => send({ type: "fieldChanged", value: { field: "hotkey", value: chord } })}
        onHeld={setHolding}
        onOtherKey={(e) => {
          e.preventDefault();
          if (e.key === "Escape") send(escapeInput(e));
        }}
      />
      <p className="recorder-status" role="status">
        <span>{statusOf(verdict, holding)}</span>
      </p>
      {verdict?.type === "clash" && (
        <div className="recorder-actions">
          <button
            className="recorder-take"
            tabIndex={-1}
            onClick={() => send({ type: "clicked", value: { type: "takeHotkey" } })}
          >
            Move It Here <Keys chord="Enter" />
          </button>
        </div>
      )}
      <div className="recorder-hints">
        {hint(verdict?.type === "saved" ? "Close" : "Cancel", "Esc", { type: "key", value: "escape" })}
        {removable &&
          verdict?.type !== "saved" &&
          hint("Remove", "Backspace", { type: "fieldChanged", value: { field: "hotkey", value: "" } })}
      </div>
    </div>
  );
}
