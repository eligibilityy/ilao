/// <reference path="./host.d.ts" />
import type { SystemAction } from "./bindings/SystemAction";
import type { ResultSpec } from "./bindings/ResultSpec";
import type { SettingValue } from "./bindings/SettingValue";
import type { Node } from "./jsx-runtime";
import { fetched, send } from "./requests";
import { viewHost } from "./views";

export { showToast } from "./toasts";
export type { Toast, ToastStyle } from "./toasts";

export type { ActionSpec } from "./bindings/ActionSpec";
export type { ActionStyle } from "./bindings/ActionStyle";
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
export {
  Action,
  ActionPanel,
  Detail,
  Form,
  Grid,
  List,
  pop,
  push,
  useEffect,
  useState,
} from "./views";
export type {
  ActionPanelSectionProps,
  ActionProps,
  CheckboxProps,
  DetailProps,
  DropdownProps,
  FilePickerProps,
  FilterDropdownItemProps,
  FilterDropdownProps,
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

/** What the user typed or chose, by the Argument's `id`. An optional one left empty is undefined. */
export type ArgumentValues = Record<string, string | undefined>;

export interface PluginDefinition {
  /** A Command whose Manifest mode is "view" is a component that renders its View. */
  commands?: Record<
    string,
    (query: string, typed: ArgumentValues) => void | Promise<void> | Node
  >;
  rootSearch?: (
    query: string,
    options: { signal: Signal },
  ) => ResultSpec[] | Promise<ResultSpec[]>;
  runAction?: (resultId: string, actionId: string) => void | Promise<void>;
}

export function definePlugin(plugin: PluginDefinition): PluginDefinition {
  return { ...plugin, __view: { ...viewHost, fetched } } as PluginDefinition;
}

/** Needs the `open` Permission. Opens a URL with any scheme Windows handles, or a file. */
export function open(target: string): void {
  __ilao.open(target);
}

/** Needs the `open` Permission. Opens the folder holding a file or folder in Explorer, with it selected. */
export function showInExplorer(path: string): void {
  __ilao.showInExplorer(path);
}

/** Needs the `clipboard-write` Permission. */
export function copy(text: string): void {
  __ilao.copy(text);
}

/**
 * Needs the `clipboard-read` Permission. The text on the clipboard now, or `undefined` if it holds none
 * or an app asked for it to be kept out of clipboard history, as password managers do. Throws when
 * another app keeps the clipboard busy.
 */
export function readClipboard(): string | undefined {
  return __ilao.readClipboard();
}

/**
 * Needs the `selected-text` Permission, and `"selectedText": true` on the Command. The text that was selected in
 * the app the user was in when the Command started, or `undefined` if there was none or the user typed text for the
 * Command instead.
 */
export function selectedText(): string | undefined {
  return __ilao.selectedText();
}

export function setQuery(text: string): void {
  __ilao.setQuery(text);
}

/** Needs the `paste` Permission. Pastes into the app the user was in before opening the launcher. */
export function paste(text: string): void {
  __ilao.paste(text);
}

/**
 * Hides the launcher, then shows a small message near the bottom of the screen for a moment,
 * such as "Copied to Clipboard". Copying shows that one on its own; calling this replaces it.
 */
export function hud(message: string): void {
  __ilao.hud(message);
}

/** Needs the `system` Permission. Hides the launcher, then locks, sleeps, restarts and so on. */
export function system(action: SystemAction): void {
  __ilao.system(action);
}

/** Needs the `system` Permission. Hides the launcher, then sets the PC's volume, from 0 to 100, and unmutes it unless it's 0. Any other number throws an error. */
export function setVolume(level: number): void {
  __ilao.setVolume(level);
}

/**
 * This Plugin's settings, as declared in its Manifest: what the user set in Settings, or each
 * one's default. Read them when they're needed, since the user may change them at any time.
 */
export function settings<T extends object = Record<string, SettingValue>>(): T {
  return JSON.parse(__ilao.settings()) as T;
}

/**
 * Opens this Plugin's page in Settings, such as when a service refuses the user's token. It asks first
 * if a Form has something entered, and does nothing once the launcher shows something else.
 */
export function openSettings(): void {
  __ilao.openSettings();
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
      if (json === undefined)
        throw new TypeError(
          `"${key}" can only be stored as a value JSON can hold`,
        );
      set(key, json);
    },
    remove,
  };
}

/** This Plugin's own data, kept across restarts. Other Plugins can't read it. */
export const storage: KeyValueStore = store(
  (key) => __ilao.storageGet(key),
  (key, json) => __ilao.storageSet(key, json),
  (key) => __ilao.storageRemove(key),
);

/** Like `storage`, but for data the Plugin can rebuild: it lives in a cache folder that may be cleared. */
export const cache: KeyValueStore = store(
  (key) => __ilao.cacheGet(key),
  (key, json) => __ilao.cacheSet(key, json),
  (key) => __ilao.cacheRemove(key),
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
 * is an answer. The Plugin goes on working while it waits, and its open View is drawn again when the
 * answer changes its state. Waiting doesn't count against the Plugin's time limit. It can't be used
 * while the Plugin is loading, only once something of it runs.
 */
export async function fetch(
  url: string,
  options: FetchOptions = {},
): Promise<FetchResponse> {
  const headers = Object.entries(options.headers ?? {});
  const answer = JSON.parse(
    await send(JSON.stringify({ url, ...options, headers })),
  ) as {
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
