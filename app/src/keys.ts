import type { Input } from "./bindings/Input";
import type { Key } from "./bindings/Key";
import type { Shortcut } from "./bindings/Shortcut";

const KEYS: Record<string, Key> = { Enter: "enter", Escape: "escape", ArrowUp: "up", ArrowDown: "down", Tab: "tab" };

const GRID_KEYS: Record<string, Key> = { ArrowLeft: "left", ArrowRight: "right" };

const MODIFIERS = new Set(["Control", "Shift", "Alt", "Meta", "AltGraph"]);

// Left and Right are Keys only in a Grid. Elsewhere they move the cursor in the search box.
export function keyInput(e: KeyboardEvent, grid: boolean): Input | null {
  if (e.isComposing || MODIFIERS.has(e.key)) return null;
  // AltGr is Ctrl+Alt to the browser, and types characters such as @ and €.
  const chord = (e.ctrlKey || e.altKey) && !e.getModifierState("AltGraph");
  if (chord) {
    const key = keyName(e);
    if (isTextEditing(e, key)) return null;
    return { type: "shortcut", value: { ctrl: e.ctrlKey, shift: e.shiftKey, alt: e.altKey, key } };
  }
  const key = KEYS[e.key] ?? (grid ? GRID_KEYS[e.key] : undefined);
  return key ? { type: "key", value: key } : null;
}

// The letter printed on the key, so Ctrl+K works on QWERTY, AZERTY and Dvorak alike.
// Other characters fall back to the key's place on a US keyboard.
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

// In a Form, Enter and the arrows belong to the fields (a new line, a dropdown's options).
// Tab and Shift+Tab move between fields through the core.
export function formKeyInput(e: KeyboardEvent): Input | null {
  if (e.isComposing || MODIFIERS.has(e.key)) return null;
  if (e.key === "Tab" && !e.ctrlKey && !e.altKey) {
    return e.shiftKey
      ? { type: "shortcut", value: { ctrl: false, shift: true, alt: false, key: "Tab" } }
      : { type: "key", value: "tab" };
  }
  if (e.key === "Escape") return { type: "key", value: "escape" };
  // Ctrl+Up and Ctrl+Down move by paragraph in a text area.
  if (e.ctrlKey && (e.key === "ArrowUp" || e.key === "ArrowDown")) return null;
  const chord = (e.ctrlKey || e.altKey) && !e.getModifierState("AltGraph");
  return chord ? keyInput(e, false) : null;
}
