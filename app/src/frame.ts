import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Frame } from "./bindings/Frame";

function place(frame: Frame | null) {
  const root = document.documentElement;
  root.toggleAttribute("data-frame", frame !== null);
  if (!frame) return;
  for (const side of ["x", "y", "width", "height"] as const) {
    root.style.setProperty(`--frame-${side}`, `${frame[side]}px`);
  }
  root.style.setProperty("--frame-time", `${frame.time}ms`);
}

function afterDrawing(then: () => void) {
  requestAnimationFrame(() => requestAnimationFrame(then));
}

export async function followFrame() {
  let newest: Frame | null | undefined;
  await listen<Frame | null>("frame", (e) => {
    const frame = e.payload;
    newest = frame;
    if (!frame?.time) return place(frame);
    afterDrawing(() => {
      if (newest === frame) place(frame);
    });
  });
  const first = await invoke<Frame | null>("frame");
  if (newest === undefined) place(first);
}
