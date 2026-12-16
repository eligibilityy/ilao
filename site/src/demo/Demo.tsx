import { useEffect } from "react";
import App from "../../../app/src/App";
import { typeQuery } from "./fakeCore";

function hasIconFont(): boolean {
  const context = document.createElement("canvas").getContext("2d");
  if (!context) return false;
  const width = (font: string) => {
    context.font = `32px ${font}`;
    return context.measureText("\uE73E").width;
  };
  return ["monospace", "serif"].some(
    (fallback) => width(`"Segoe Fluent Icons", "Segoe MDL2 Assets", ${fallback}`) !== width(fallback),
  );
}

document.documentElement.classList.toggle("no-icon-font", !hasIconFont());

Element.prototype.scrollIntoView = function () {
  for (let box = this.parentElement; box && box !== document.documentElement; box = box.parentElement) {
    const style = getComputedStyle(box);
    if (!/auto|scroll/.test(style.overflowY) || box.scrollHeight <= box.clientHeight) continue;
    const row = this.getBoundingClientRect();
    const view = box.getBoundingClientRect();
    const top = view.top + box.clientTop + (parseFloat(style.scrollPaddingTop) || 0);
    const bottom = view.top + box.clientTop + box.clientHeight - (parseFloat(style.scrollPaddingBottom) || 0);
    if (row.top < top) box.scrollTop -= top - row.top;
    else if (row.bottom > bottom) box.scrollTop += Math.min(row.bottom - bottom, row.top - top);
  }
};

let engaged = false;
const focus = HTMLElement.prototype.focus;
HTMLElement.prototype.focus = function (options?: FocusOptions) {
  if (engaged) focus.call(this, { ...options, preventScroll: true });
};

function engage() {
  if (engaged) return;
  engaged = true;
  document.querySelector<HTMLInputElement>(".search")?.focus();
}

window.addEventListener("pointerdown", engage, { capture: true });
window.addEventListener("focus", engage);

export default function Demo() {
  useEffect(() => {
    const typed = (e: MessageEvent) => {
      if (e.origin !== location.origin || e.data?.type !== "ilao-demo-type") return;
      engaged = true;
      typeQuery(String(e.data.query));
    };
    window.addEventListener("message", typed);
    return () => window.removeEventListener("message", typed);
  }, []);
  return <App />;
}
