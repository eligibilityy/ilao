import { listen } from "@tauri-apps/api/event";

export function followAltSpace() {
  listen<[ctrl: boolean, shift: boolean, win: boolean]>("alt-space", ({ payload: [ctrlKey, shiftKey, metaKey] }) => {
    const key = { key: " ", code: "Space", altKey: true, ctrlKey, shiftKey, metaKey, bubbles: true, cancelable: true };
    document.activeElement?.dispatchEvent(new KeyboardEvent("keydown", key));
  });
}
