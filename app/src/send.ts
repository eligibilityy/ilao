import { invoke } from "@tauri-apps/api/core";
import type { Input } from "./bindings/Input";

export function send(input: Input) {
  invoke("input", { input });
}
