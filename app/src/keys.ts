import type { Input } from "./bindings/Input";
import type { Key } from "./bindings/Key";
import type { Shortcut } from "./bindings/Shortcut";

const KEYS: Record<string, Key> = { Enter: "enter", Escape: "escape", ArrowUp: "up", ArrowDown: "down", Tab: "tab" };

const GRID_KEYS: Record<string, Key> = { ArrowLeft: "left", ArrowRight: "right" };

export type KeyMode = "list" | "grid" | "settings" | "arguments";

const MODE_KEYS: Record<KeyMode, Record<string, Key>> = {
  list: {},
  grid: GRID_KEYS,
  settings: { ...GRID_KEYS, " ": "space" },
  arguments: {},
};

const MODIFIERS = new Set(["Control", "Shift", "Alt", "Meta", "AltGraph"]);

const ROOT_SEARCH: Input = { type: "shortcut", value: { ctrl: false, shift: true, alt: false, key: "Escape" } };

export function escapeInput(e: { shiftKey: boolean }): Input {
  return e.shiftKey ? ROOT_SEARCH : { type: "key", value: "escape" };
}

const PAGE_KEYS: Record<string, boolean> = { PageUp: false, PageDown: true };
const ALT_PAGE_KEYS: Record<string, boolean> = { ArrowUp: false, ArrowDown: true };

function pageInput(e: KeyboardEvent, list: HTMLElement): Input | null {
  if (e.ctrlKey || e.shiftKey || e.metaKey) return null;
  const down = (e.altKey ? ALT_PAGE_KEYS : PAGE_KEYS)[e.key];
  return down === undefined ? null : { type: "page", value: { down, rows: rowsThatFit(list) } };
}

function rowsThatFit(list: HTMLElement): number {
  const row =
    list.querySelector<HTMLElement>(":is(.result, .cell, .action).selected") ??
    list.querySelector<HTMLElement>(".result, .cell, .action");
  if (!row) return 1;
  const { paddingTop, paddingBottom, rowGap } = getComputedStyle(list);
  const gap = parseFloat(rowGap) || 0;
  const room = list.clientHeight - parseFloat(paddingTop) - parseFloat(paddingBottom);
  return Math.max(1, Math.floor((room + gap) / (row.offsetHeight + gap)));
}

export function keyInput(e: KeyboardEvent, mode: KeyMode, list?: HTMLElement | null): Input | null {
  if (e.isComposing || MODIFIERS.has(e.key)) return null;
  const page = list && pageInput(e, list);
  if (page) return page;
  const chord = (e.ctrlKey || e.altKey) && !e.getModifierState("AltGraph");
  if (chord) {
    const key = keyName(e);
    if (isTextEditing(e, key)) return null;
    return { type: "shortcut", value: { ctrl: e.ctrlKey, shift: e.shiftKey, alt: e.altKey, key } };
  }
  if (e.key === "Escape" && e.shiftKey) return ROOT_SEARCH;
  if ((mode === "settings" || mode === "arguments") && e.key === "Tab" && e.shiftKey) {
    return { type: "shortcut", value: { ctrl: false, shift: true, alt: false, key: "Tab" } };
  }
  const key = KEYS[e.key] ?? MODE_KEYS[mode][e.key];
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

const KEY_CAPS: Record<string, string> = { Enter: "↵", ArrowUp: "↑", ArrowDown: "↓", ArrowLeft: "←", ArrowRight: "→" };

export function shortcutKeys(s: Shortcut): string[] {
  const keys = [];
  if (s.ctrl) keys.push("Ctrl");
  if (s.alt) keys.push("Alt");
  if (s.shift) keys.push("Shift");
  keys.push(KEY_CAPS[s.key] ?? s.key);
  return keys;
}

export function formKeyInput(e: KeyboardEvent): Input | null {
  if (e.isComposing || MODIFIERS.has(e.key)) return null;
  if (e.key === "Tab" && !e.ctrlKey && !e.altKey) {
    return e.shiftKey
      ? { type: "shortcut", value: { ctrl: false, shift: true, alt: false, key: "Tab" } }
      : { type: "key", value: "tab" };
  }
  if (e.key === "Escape" && !e.ctrlKey && !e.altKey) {
    return escapeInput(e);
  }
  if (e.ctrlKey && (e.key === "ArrowUp" || e.key === "ArrowDown")) return null;
  const chord = (e.ctrlKey || e.altKey) && !e.getModifierState("AltGraph");
  return chord ? keyInput(e, "list") : null;
}

const HOTKEY_KEYS: Record<string, string> = {
  " ": "Space",
  ArrowUp: "Up",
  ArrowDown: "Down",
  ArrowLeft: "Left",
  ArrowRight: "Right",
};

export function isModifier(e: KeyboardEvent): boolean {
  return MODIFIERS.has(e.key);
}

export function heldKeys(e: KeyboardEvent, withKey = !isModifier(e)): string[] {
  const keys = [];
  if (e.ctrlKey) keys.push("Ctrl");
  if (e.altKey) keys.push("Alt");
  if (e.shiftKey) keys.push("Shift");
  if (e.metaKey) keys.push("Win");
  if (withKey) keys.push(HOTKEY_KEYS[e.key] ?? keyName(e));
  return keys;
}

export function hotkeyChord(e: KeyboardEvent): string | null | undefined {
  if (e.isComposing) return null;
  if (e.key === "Escape" && !e.ctrlKey && !e.altKey && !e.metaKey) return undefined;
  const bare = !e.ctrlKey && !e.altKey && !e.shiftKey && !e.metaKey;
  if (e.key === "Tab" && !e.ctrlKey && !e.altKey) return undefined;
  if (e.key === "Enter" && e.ctrlKey && !e.altKey && !e.shiftKey && !e.metaKey) return undefined;
  if (isModifier(e)) return null;
  if (bare && (e.key === "Backspace" || e.key === "Delete")) return "";
  return heldKeys(e).join("+");
}
