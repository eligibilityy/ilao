import type { Input } from "../../../app/src/bindings/Input";
import { handle, screen } from "./fakeCore";

export async function invoke<T>(
  command: string,
  args?: Record<string, unknown>,
): Promise<T> {
  if (command === "screen") return screen() as T;
  if (command === "input") handle(args?.input as Input);
  return null as T;
}

export function convertFileSrc(path: string) {
  return path;
}
