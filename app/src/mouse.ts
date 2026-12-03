import type { MouseEvent } from "react";
// Generated from the Rust types by `cargo test -p spotlight-core` (ts-rs); don't edit.
import type { Input } from "./bindings/Input";
import type { Target } from "./bindings/Target";

/**
 * Mouse handlers for something the core knows as `target`: moving onto it, clicking
 * and right-clicking it all become Inputs. Pressing the button doesn't move focus, so
 * typing carries on in the search box. Only real mouse movement points at a row; a
 * row scrolling under a still pointer doesn't. Pointing at the row already selected
 * isn't sent again, so moving within a row costs nothing.
 */
export function mouseTarget(target: Target, send: (input: Input) => void, selected = false) {
  return {
    onMouseMove: () => {
      const row = target.type === "result" || target.type === "action";
      if (row && !selected) send({ type: "pointedAt", value: target });
    },
    onMouseDown: (e: MouseEvent) => e.preventDefault(),
    onClick: (e: MouseEvent) => {
      e.stopPropagation(); // not a click "elsewhere"
      send({ type: "clicked", value: target });
    },
    onContextMenu: (e: MouseEvent) => {
      e.preventDefault();
      e.stopPropagation();
      send({ type: "rightClicked", value: target });
    },
  };
}
