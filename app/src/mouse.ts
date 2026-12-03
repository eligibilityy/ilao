import type { MouseEvent } from "react";
import type { Input } from "./bindings/Input";
import type { Target } from "./bindings/Target";

export function mouseTarget(target: Target, send: (input: Input) => void, selected = false) {
  return {
    onMouseMove: () => {
      const row = target.type === "result" || target.type === "action";
      if (row && !selected) send({ type: "pointedAt", value: target });
    },
    onMouseDown: (e: MouseEvent) => e.preventDefault(),
    onClick: (e: MouseEvent) => {
      e.stopPropagation();
      send({ type: "clicked", value: target });
    },
    onContextMenu: (e: MouseEvent) => {
      e.preventDefault();
      e.stopPropagation();
      send({ type: "rightClicked", value: target });
    },
  };
}
