import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Hud } from "./bindings/Hud";
import { applyTheme } from "./theme";
import "./hud.css";

const SHOWN_FOR_MS = 1500;

const pill = document.getElementById("hud") as HTMLElement;
const message = pill.querySelector(".hud-message") as HTMLElement;
let hiding: number | undefined;

function show(hud: Hud) {
  applyTheme(hud.theme);
  message.textContent = hud.message;
  pill.classList.toggle("problem", hud.kind === "problem");
  window.clearTimeout(hiding);
  pill.classList.remove("shown");
  void pill.offsetWidth;
  pill.classList.add("shown");
  hiding = window.setTimeout(() => {
    pill.classList.remove("shown");
    pill.addEventListener("transitionend", () => invoke("hud_done", { id: hud.id }), { once: true });
  }, SHOWN_FOR_MS);
}

listen<Hud>("hud", (e) => show(e.payload));
requestAnimationFrame(() => requestAnimationFrame(() => invoke("hud_painted")));
