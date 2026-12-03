import type { ResultSpec } from "./bindings/ResultSpec";

export type { ActionSpec } from "./bindings/ActionSpec";
export type { Ranking } from "./bindings/Ranking";
export type { Manifest } from "./bindings/Manifest";
export type { CommandSpec } from "./bindings/CommandSpec";
export type { FallbackSpec } from "./bindings/FallbackSpec";
export type { Permission } from "./bindings/Permission";
export type { ResultSpec };

declare const __spotlight: {
  open(target: string): void;
  copy(text: string): void;
  setQuery(text: string): void;
};

export interface Signal {
  readonly aborted: boolean;
}

export interface PluginDefinition {
  commands?: Record<string, (query: string) => void | Promise<void>>;
  rootSearch?: (query: string, options: { signal: Signal }) => ResultSpec[] | Promise<ResultSpec[]>;
  runAction?: (resultId: string, actionId: string) => void | Promise<void>;
}

export function definePlugin(plugin: PluginDefinition): PluginDefinition {
  return plugin;
}

/** Needs the `open` Permission. Opens a URL with any scheme Windows handles, or a file. */
export function open(target: string): void {
  __spotlight.open(target);
}

/** Needs the `clipboard-write` Permission. */
export function copy(text: string): void {
  __spotlight.copy(text);
}

export function setQuery(text: string): void {
  __spotlight.setQuery(text);
}
