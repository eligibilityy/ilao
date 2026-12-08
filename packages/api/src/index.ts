/// <reference path="./host.d.ts" />
import type { SystemAction } from "./bindings/SystemAction";
import type { ResultSpec } from "./bindings/ResultSpec";
import type { SettingValue } from "./bindings/SettingValue";
import type { Node } from "./jsx-runtime";
import { viewHost } from "./views";

export type { ActionSpec } from "./bindings/ActionSpec";
export type { Ranking } from "./bindings/Ranking";
export type { Manifest } from "./bindings/Manifest";
export type { CommandSpec } from "./bindings/CommandSpec";
export type { FallbackSpec } from "./bindings/FallbackSpec";
export type { Permission } from "./bindings/Permission";
export type { ResultSpec };
export type { Accessory } from "../../../app/src/bindings/Accessory";
export type { Icon } from "../../../app/src/bindings/Icon";
export type { Symbol } from "../../../app/src/bindings/Symbol";
export type { Color } from "../../../app/src/bindings/Color";
export type { Component, Element, Node } from "./jsx-runtime";
export { Action, ActionPanel, Detail, Form, Grid, List, pop, push, useEffect, useState } from "./views";
export type {
  ActionProps,
  CheckboxProps,
  DetailProps,
  DropdownProps,
  FilePickerProps,
  FormProps,
  FormValues,
  GridItemProps,
  GridProps,
  ListItemProps,
  ListProps,
  TextFieldProps,
} from "./views";
export type { FieldValue } from "./bindings/FieldValue";
export type { SettingKind } from "./bindings/SettingKind";
export type { SettingSpec } from "./bindings/SettingSpec";
export type { SettingValue } from "./bindings/SettingValue";

export interface Signal {
  readonly aborted: boolean;
}

export interface PluginDefinition {
  /** A Command whose Manifest mode is "view" is a component that renders its View. */
  commands?: Record<string, (query: string) => void | Promise<void> | Node>;
  rootSearch?: (query: string, options: { signal: Signal }) => ResultSpec[] | Promise<ResultSpec[]>;
  runAction?: (resultId: string, actionId: string) => void | Promise<void>;
}

export function definePlugin(plugin: PluginDefinition): PluginDefinition {
  return { ...plugin, __view: viewHost } as PluginDefinition;
}

/** Needs the `open` Permission. Opens a URL with any scheme Windows handles, or a file. */
export function open(target: string): void {
  __spotlight.open(target);
}

/** Needs the `open` Permission. Opens the folder holding a file or folder in Explorer, with it selected. */
export function showInExplorer(path: string): void {
  __spotlight.showInExplorer(path);
}

/** Needs the `clipboard-write` Permission. */
export function copy(text: string): void {
  __spotlight.copy(text);
}

export function setQuery(text: string): void {
  __spotlight.setQuery(text);
}

/** Needs the `paste` Permission. Pastes into the app the user was in before opening the launcher. */
export function paste(text: string): void {
  __spotlight.paste(text);
}

/**
 * Hides the launcher, then shows a small message near the bottom of the screen for a moment,
 * such as "Copied to Clipboard". Copying shows that one on its own; calling this replaces it.
 */
export function hud(message: string): void {
  __spotlight.hud(message);
}

/** Needs the `system` Permission. Hides the launcher, then locks, sleeps, restarts and so on. */
export function system(action: SystemAction): void {
  __spotlight.system(action);
}

/**
 * This Plugin's settings, as declared in its Manifest: what the user set in Settings, or each
 * one's default. Read them when they're needed, since the user may change them at any time.
 */
export function settings<T extends object = Record<string, SettingValue>>(): T {
  return JSON.parse(__spotlight.settings()) as T;
}

export interface KeyValueStore {
  get<T>(key: string): T | undefined;
  set(key: string, value: unknown): void;
  remove(key: string): void;
}

function store(
  get: (key: string) => string | undefined,
  set: (key: string, json: string) => void,
  remove: (key: string) => void,
): KeyValueStore {
  return {
    get<T>(key: string): T | undefined {
      const json = get(key);
      return json === undefined ? undefined : (JSON.parse(json) as T);
    },
    set(key: string, value: unknown) {
      const json = JSON.stringify(value);
      if (json === undefined) throw new TypeError(`"${key}" can only be stored as a value JSON can hold`);
      set(key, json);
    },
    remove,
  };
}

/** This Plugin's own data, kept across restarts. Other Plugins can't read it. */
export const storage: KeyValueStore = store(
  (key) => __spotlight.storageGet(key),
  (key, json) => __spotlight.storageSet(key, json),
  (key) => __spotlight.storageRemove(key),
);

/** Like `storage`, but for data the Plugin can rebuild: it lives in a cache folder that may be cleared. */
export const cache: KeyValueStore = store(
  (key) => __spotlight.cacheGet(key),
  (key, json) => __spotlight.cacheSet(key, json),
  (key) => __spotlight.cacheRemove(key),
);

export interface FetchOptions {
  /** `GET` unless given. */
  method?: string;
  headers?: Record<string, string>;
  body?: string;
}

export interface FetchResponse {
  readonly status: number;
  /** Whether the status is 200–299. */
  readonly ok: boolean;
  text(): Promise<string>;
  json<T = unknown>(): Promise<T>;
}

/**
 * Needs the `network` Permission. Rejects when no answer came, such as after 10 s; any status
 * is an answer. The time spent waiting doesn't count against the Plugin's time limit.
 */
export async function fetch(url: string, options: FetchOptions = {}): Promise<FetchResponse> {
  const headers = Object.entries(options.headers ?? {});
  const answer = JSON.parse(__spotlight.fetch(JSON.stringify({ url, ...options, headers }))) as {
    status: number;
    body: string;
  };
  return {
    status: answer.status,
    ok: answer.status >= 200 && answer.status < 300,
    text: async () => answer.body,
    json: async <T>() => JSON.parse(answer.body) as T,
  };
}
