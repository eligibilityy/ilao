// Generated from the Rust types by `cargo test -p spotlight-core` (ts-rs); don't edit.
import type { Input } from "./bindings/Input";
import type { Key } from "./bindings/Key";
import type { Shortcut } from "./bindings/Shortcut";

/** Keys the core handles on their own; everything else is typing. */
const KEYS: Record<string, Key> = { Enter: "enter", Escape: "escape", ArrowUp: "up", ArrowDown: "down" };

const MODIFIERS = new Set(["Control", "Shift", "Alt", "Meta", "AltGraph"]);

/**
 * What a key press means to the core: a key it handles, a shortcut, or nothing
 * (typing and text editing, which the text box keeps).
 */
export function keyInput(e: KeyboardEvent): Input | null {
  if (e.isComposing || MODIFIERS.has(e.key)) return null;
  // AltGr is Ctrl+Alt to the browser, and types characters such as @ and € on many
  // keyboards.
  const chord = (e.ctrlKey || e.altKey) && !e.getModifierState("AltGraph");
  if (chord) {
    const key = keyName(e);
    if (isTextEditing(e, key)) return null;
    return { type: "shortcut", value: { ctrl: e.ctrlKey, shift: e.shiftKey, alt: e.altKey, key } };
  }
  const key = KEYS[e.key];
  return key ? { type: "key", value: key } : null;
}

/**
 * The key's name for a Shortcut: the letter or digit printed on it, so Ctrl+K is the
 * K key on QWERTY, AZERTY and Dvorak alike. Only when the key types something else
 * (a Cyrillic letter, or ! for Shift+1) does its place on a US keyboard name it.
 */
function keyName(e: KeyboardEvent): string {
  if (/^[a-z0-9]$/i.test(e.key)) return e.key.toUpperCase();
  const letterOrDigit = /^(?:Key|Digit)(.)$/.exec(e.code);
  if (letterOrDigit) return letterOrDigit[1];
  return e.key.length === 1 ? e.key.toUpperCase() : e.key;
}

/** Chords that edit the text in a search box, such as Ctrl+C and Ctrl+Backspace. */
function isTextEditing(e: KeyboardEvent, key: string): boolean {
  if (!e.ctrlKey || e.altKey) return false;
  if (["Backspace", "Delete", "ArrowLeft", "ArrowRight", "Home", "End", "Insert"].includes(key)) return true;
  return e.shiftKey ? key === "Z" : ["A", "C", "V", "X", "Y", "Z"].includes(key);
}

/** How a Shortcut is written on screen, one key per item: ["Ctrl", "Shift", "C"]. */
export function shortcutKeys(s: Shortcut): string[] {
  const keys = [];
  if (s.ctrl) keys.push("Ctrl");
  if (s.alt) keys.push("Alt");
  if (s.shift) keys.push("Shift");
  keys.push(s.key === "Enter" ? "↵" : s.key);
  return keys;
}
