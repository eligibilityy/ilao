import type { Input } from "./bindings/Input";
import type { Key } from "./bindings/Key";
import type { Shortcut } from "./bindings/Shortcut";

const KEYS: Record<string, Key> = { Enter: "enter", Escape: "escape", ArrowUp: "up", ArrowDown: "down", Tab: "tab" };

const GRID_KEYS: Record<string, Key> = { ArrowLeft: "left", ArrowRight: "right" };

const MODIFIERS = new Set(["Control", "Shift", "Alt", "Meta", "AltGraph"]);

export function keyInput(e: KeyboardEvent, grid: boolean): Input | null {
  if (e.isComposing || MODIFIERS.has(e.key)) return null;
  const chord = (e.ctrlKey || e.altKey) && !e.getModifierState("AltGraph");
  if (chord) {
    const key = keyName(e);
    if (isTextEditing(e, key)) return null;
    return { type: "shortcut", value: { ctrl: e.ctrlKey, shift: e.shiftKey, alt: e.altKey, key } };
  }
  const key = KEYS[e.key] ?? (grid ? GRID_KEYS[e.key] : undefined);
  return key ? { type: "key", value: key } : null;
}

function keyName(e: KeyboardEvent): string {
  if (/^[a-z0-9]$/i.test(e.key)) return e.key.toUpperCase();
  const letterOrDigit = /^(?:Key|Digit)(.)$/.exec(e.code);
  if (letterOrDigit) return letterOrDigit[1];
  return e.key.length === 1 ? e.key.toUpperCase() : e.key;
}

function isTextEditing(e: KeyboardEvent, key: string): boolean {
  if (!e.ctrlKey || e.altKey) return false;
  if (["Backspace", "Delete", "ArrowLeft", "ArrowRight", "Home", "End", "Insert"].includes(key)) return true;
  return e.shiftKey ? key === "Z" : ["A", "C", "V", "X", "Y", "Z"].includes(key);
}

export function shortcutKeys(s: Shortcut): string[] {
  const keys = [];
  if (s.ctrl) keys.push("Ctrl");
  if (s.alt) keys.push("Alt");
  if (s.shift) keys.push("Shift");
  keys.push(s.key === "Enter" ? "↵" : s.key);
  return keys;
}

export function formKeyInput(e: KeyboardEvent): Input | null {
  if (e.isComposing || MODIFIERS.has(e.key)) return null;
  if (e.key === "Tab" && !e.ctrlKey && !e.altKey) {
    return e.shiftKey
      ? { type: "shortcut", value: { ctrl: false, shift: true, alt: false, key: "Tab" } }
      : { type: "key", value: "tab" };
  }
  if (e.key === "Escape") return { type: "key", value: "escape" };
  if (e.ctrlKey && (e.key === "ArrowUp" || e.key === "ArrowDown")) return null;
  const chord = (e.ctrlKey || e.altKey) && !e.getModifierState("AltGraph");
  return chord ? keyInput(e, false) : null;
}

const HOTKEY_KEYS: Record<string, string> = {
  " ": "Space",
  ArrowUp: "Up",
  ArrowDown: "Down",
  ArrowLeft: "Left",
  ArrowRight: "Right",
};

/** The chord a hotkey field records: "" to clear it, null to ignore the key, undefined to leave it to the Form. */
export function hotkeyChord(e: KeyboardEvent): string | null | undefined {
  if (e.isComposing) return null;
  const bare = !e.ctrlKey && !e.altKey && !e.shiftKey && !e.metaKey;
  if ((e.key === "Tab" && !e.ctrlKey && !e.altKey) || (e.key === "Escape" && bare)) return undefined;
  if (e.key === "Enter" && e.ctrlKey && !e.altKey && !e.shiftKey && !e.metaKey) return undefined;
  if (MODIFIERS.has(e.key)) return null;
  if (bare && (e.key === "Backspace" || e.key === "Delete")) return "";
  const parts = [];
  if (e.ctrlKey) parts.push("Ctrl");
  if (e.altKey) parts.push("Alt");
  if (e.shiftKey) parts.push("Shift");
  if (e.metaKey) parts.push("Win");
  parts.push(HOTKEY_KEYS[e.key] ?? keyName(e));
  return parts.join("+");
}
