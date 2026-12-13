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
  return ["monospace", "serif"].some((fallback) => width(`"Segoe Fluent Icons", "Segoe MDL2 Assets", ${fallback}`) !== width(fallback));
}

document.documentElement.classList.toggle("no-icon-font", !hasIconFont());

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
