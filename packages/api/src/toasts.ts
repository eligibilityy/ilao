/// <reference path="./host.d.ts" />
import type { ToastKind } from "../../../app/src/bindings/ToastKind";

/** `working` while something is under way, then `done` or `problem`. */
export type ToastStyle = ToastKind;

export interface Toast {
  style: ToastStyle;
  title: string;
  message?: string;
}

function described({ style, title, message }: Toast): string {
  return JSON.stringify({ kind: style, title, message });
}

/**
 * Shows a small message in the launcher. A `working` one stays until it's changed: set the returned
 * toast's `style`, `title` or `message` to turn it into its outcome, which is a HUD if the launcher
 * has closed by then. It goes away by itself if what it belongs to fails, or if the Plugin has nothing
 * left running that could change it. The other styles go away with the user's next key or click.
 */
export function showToast({ style, title, message }: Toast): Toast {
  const shown: Toast = { style, title, message };
  const id = __ilao.showToast(described(shown));
  return new Proxy(shown, {
    set(toast, property, value) {
      const wasWorking = toast.style === "working";
      const set = Reflect.set(toast, property, value);
      __ilao.changeToast(id, described(toast), wasWorking);
      return set;
    },
  });
}
