/// <reference path="./host.d.ts" />
import type { ActionSpec } from "./bindings/ActionSpec";
import type { ActionStyle } from "./bindings/ActionStyle";
import type { Confirmation } from "./bindings/Confirmation";
import type { DropdownItemSpec } from "./bindings/DropdownItemSpec";
import type { DropdownSpec } from "./bindings/DropdownSpec";
import type { FieldKind } from "./bindings/FieldKind";
import type { FieldSpec } from "./bindings/FieldSpec";
import type { FieldValue } from "./bindings/FieldValue";
import type { ViewSpec } from "./bindings/ViewSpec";
import type { ResultSpec } from "./bindings/ResultSpec";
import type { Detail as DetailSpec } from "../../../app/src/bindings/Detail";
import type { Accessory } from "../../../app/src/bindings/Accessory";
import type { Icon } from "../../../app/src/bindings/Icon";
import type { MetadataEntry } from "../../../app/src/bindings/MetadataEntry";
import type { Shortcut } from "../../../app/src/bindings/Shortcut";
import type { Symbol as SymbolName } from "../../../app/src/bindings/Symbol";
import { jsx, type Component, type Element, type Node } from "./jsx-runtime";

const DRAWN = Symbol("drawn");
type Drawn =
  | "list"
  | "list-item"
  | "item-detail"
  | "detail"
  | "grid"
  | "grid-item"
  | "section"
  | "empty-view"
  | "form"
  | "field"
  | "dropdown"
  | "dropdown-item"
  | "action-panel"
  | "action";

function drawn<P>(name: Drawn): Component<P> {
  const component = (() => null) as Component<P>;
  return Object.assign(component, { [DRAWN]: name });
}

interface LoadingProps {
  /** Shows or hides the loading bar. Without it, the bar shows while the View has a request running. */
  isLoading?: boolean;
}

interface SearchProps {
  /** Shown in the search box until something is typed, such as "Search issues…". Without it, the Command's title is. */
  searchBarPlaceholder?: string;
  /** What the search box holds when the Command opens, unless the user already typed something for it. */
  defaultSearchText?: string;
  /** A `List.Dropdown` or `Grid.Dropdown`, drawn beside the search box. */
  searchBarAccessory?: Node;
}

export interface FilterDropdownProps {
  children?: Node;
  /** The value chosen at first. Without it, the first Item's. */
  defaultValue?: string;
  /** The value that shows as chosen, for a Plugin that keeps it in its own state. Set it from `onChange`. */
  value?: string;
  /**
   * Called with each value the user chooses, once as the View opens with the one it starts with, and with the one the
   * dropdown falls back to when the chosen Item goes away. The last two only when `value` isn't it already.
   */
  onChange?: (value: string) => void;
  /** Keeps the choice across restarts, one for each Command. It wins over `value` and `defaultValue` as the View opens. */
  storeValue?: boolean;
}

export interface FilterDropdownItemProps {
  value: string;
  title: string;
}

type FilterDropdown = Component<FilterDropdownProps> & {
  Item: Component<FilterDropdownItemProps>;
  Section: Component<SectionProps>;
};

function filterDropdown(): FilterDropdown {
  return Object.assign(drawn<FilterDropdownProps>("dropdown"), {
    Item: drawn<FilterDropdownItemProps>("dropdown-item"),
    Section: drawn<SectionProps>("section"),
  });
}

export interface SectionProps {
  /** The heading. A section with no Items, or none matching what was typed, isn't shown. */
  title?: string;
  children?: Node;
}

export interface EmptyViewProps {
  title: string;
  description?: string;
  /** Without one, the Plugin's icon. */
  icon?: Icon;
  actions?: Node;
}

export interface ListProps extends LoadingProps, SearchProps {
  children?: Node;
  /** Called with the search text as it changes. Without it, the launcher filters Items by title. */
  onSearchTextChange?: (text: string) => void;
  /** Shows the selected Item's `detail` beside the list. */
  isShowingDetail?: boolean;
}

export interface ListItemProps {
  id?: string;
  title: string;
  subtitle?: string;
  icon?: Icon;
  /** Drawn at the right of the row: text, a tag, key caps or an on/off state. */
  accessories?: Accessory[];
  /** Mutes the title and strikes it through. */
  done?: boolean;
  actions?: Node;
  /** A `List.Item.Detail`, shown when the List has `isShowingDetail`. */
  detail?: Node;
}

export interface DetailProps {
  /** Markdown. Raw HTML is not drawn. Images may be local file paths. */
  markdown: string;
  metadata?: MetadataEntry[];
}

export const List: Component<ListProps> & {
  Item: Component<ListItemProps> & { Detail: Component<DetailProps> };
  Section: Component<SectionProps>;
  /** Narrows the Items, as the List's `searchBarAccessory`. Ctrl+P opens it. */
  Dropdown: FilterDropdown;
  /** Shown when the List has no Items and isn't loading. Put it inside the List, beside its Items. */
  EmptyView: Component<EmptyViewProps>;
} = Object.assign(drawn<ListProps>("list"), {
  Item: Object.assign(drawn<ListItemProps>("list-item"), { Detail: drawn<DetailProps>("item-detail") }),
  Section: drawn<SectionProps>("section"),
  Dropdown: filterDropdown(),
  EmptyView: drawn<EmptyViewProps>("empty-view"),
});

/** A whole View of markdown, with Actions for the Action Panel. */
export const Detail: Component<DetailProps & LoadingProps & { title?: string; actions?: Node }> = drawn("detail");

export interface GridProps extends LoadingProps, SearchProps {
  children?: Node;
  columns?: number;
  onSearchTextChange?: (text: string) => void;
}

export interface GridItemProps {
  id?: string;
  title: string;
  subtitle?: string;
  /** An image file to show, or an icon. */
  content: { source: string } | Icon;
  actions?: Node;
}

export const Grid: Component<GridProps> & {
  Item: Component<GridItemProps>;
  Section: Component<SectionProps>;
  /** Narrows the Items, as the Grid's `searchBarAccessory`. Ctrl+P opens it. */
  Dropdown: FilterDropdown;
  /** Shown when the Grid has no Items and isn't loading. Put it inside the Grid, beside its Items. */
  EmptyView: Component<EmptyViewProps>;
} = Object.assign(drawn<GridProps>("grid"), {
  Item: drawn<GridItemProps>("grid-item"),
  Section: drawn<SectionProps>("section"),
  Dropdown: filterDropdown(),
  EmptyView: drawn<EmptyViewProps>("empty-view"),
});

export interface FormProps extends LoadingProps {
  children?: Node;
  /** Shown above the Form in place of the Command's title. */
  title?: string;
  /** The first Action submits the Form: give it an `Action.SubmitForm`. */
  actions?: Node;
}

interface FieldProps<T extends FieldValue> {
  id: string;
  title: string;
  /** The value the field starts with. The launcher keeps what the user enters from then on. */
  defaultValue?: T;
  /** Shown next to the field. Set it from `onSubmit` to ask for a fix before saving. */
  error?: string;
}

export interface TextFieldProps extends FieldProps<string> {
  placeholder?: string;
}

export interface DropdownProps extends FieldProps<string> {
  children?: Node;
}

export interface CheckboxProps extends FieldProps<boolean> {
  /** Text beside the box. */
  label?: string;
}

export interface FilePickerProps extends FieldProps<string[]> {
  multiple?: boolean;
  /** Chooses folders instead of files. */
  folders?: boolean;
}

/** What `Action.SubmitForm` receives: each field's value by its id. */
export type FormValues = Record<string, FieldValue>;

const Field = drawn<Record<string, unknown>>("field");

function field<P extends FieldProps<FieldValue>>(kind: (props: P) => FieldKind): Component<P> {
  return (props: P) => jsx(Field as Component<never>, { ...(props as object), kind: kind(props) });
}

export const Form: Component<FormProps> & {
  TextField: Component<TextFieldProps>;
  TextArea: Component<TextFieldProps>;
  Dropdown: Component<DropdownProps> & { Item: Component<{ value: string; title: string }> };
  Checkbox: Component<CheckboxProps>;
  /** A day, as `YYYY-MM-DD`. */
  DatePicker: Component<FieldProps<string>>;
  /** Paths of files chosen in the Windows file dialog. */
  FilePicker: Component<FilePickerProps>;
  /** A key combination, recorded by pressing it, such as `Ctrl+Shift+K`. Backspace clears it. Only a combination ilao could use as a Hotkey is kept. */
  HotkeyField: Component<FieldProps<string>>;
} = Object.assign(drawn<FormProps>("form"), {
  TextField: field<TextFieldProps>(() => ({ type: "text" })),
  TextArea: field<TextFieldProps>(() => ({ type: "textArea" })),
  Dropdown: Object.assign(
    field<DropdownProps>(() => ({ type: "dropdown", options: [] })),
    { Item: drawn<{ value: string; title: string }>("dropdown-item") },
  ),
  Checkbox: field<CheckboxProps>(({ label }) => ({ type: "checkbox", label })),
  DatePicker: field<FieldProps<string>>(() => ({ type: "date" })),
  FilePicker: field<FilePickerProps>(({ multiple, folders }) => ({ type: "filePicker", multiple, folders })),
  HotkeyField: field<FieldProps<string>>(() => ({ type: "hotkey" })),
});

export interface ActionPanelSectionProps {
  /** Shown above the group. Most groups are clear without one. */
  title?: string;
  children?: Node;
}

/** The first Action runs with Enter and the second with Ctrl+Enter, whichever sections they are in. */
export const ActionPanel: Component<{ children?: Node }> & {
  /** Actions kept together, with a line between them and the rest. */
  Section: Component<ActionPanelSectionProps>;
} = Object.assign(drawn<{ children?: Node }>("action-panel"), {
  Section: drawn<ActionPanelSectionProps>("section"),
});

export interface ActionProps {
  title: string;
  icon?: Icon;
  shortcut?: Shortcut;
  /** `destructive` draws the Action in red, for one that deletes or loses something. It doesn't ask first by itself. */
  style?: ActionStyle;
  /** Asks this in the launcher first, for an Action that can't be undone. */
  confirm?: Confirmation;
  onAction: () => void | Promise<void>;
}

/** Each has a default title and icon. */
interface PresetProps {
  title?: string;
  icon?: Icon;
  shortcut?: Shortcut;
}

interface ContentActionProps extends PresetProps {
  content: string;
}

interface OpenProps extends PresetProps {
  /** A file, a folder, or an address with any scheme Windows handles. */
  target: string;
}

interface OpenInBrowserProps extends PresetProps {
  /** An `http` or `https` address; with any other the Action fails. */
  url: string;
}

interface SubmitFormProps {
  title?: string;
  icon?: Icon;
  /** Runs with the Form's values. To keep the Form open, set an `error` on a field instead of saving. */
  onSubmit: (values: FormValues) => void | Promise<void>;
}

interface PushProps {
  title: string;
  icon?: Icon;
  shortcut?: Shortcut;
  /** The View to show above this one, such as a Form. Esc goes back. */
  target: Node;
}

export const Action: Component<ActionProps> & {
  Paste: Component<ContentActionProps>;
  CopyToClipboard: Component<ContentActionProps>;
  Open: Component<OpenProps>;
  OpenInBrowser: Component<OpenInBrowserProps>;
  SubmitForm: Component<SubmitFormProps>;
  Push: Component<PushProps>;
} = Object.assign(drawn<ActionProps>("action"), {
  SubmitForm: ({ title = "Submit", icon = symbol("check"), onSubmit, ...rest }: SubmitFormProps) =>
    jsx(Action as Component<never>, { title, icon, ...rest, onAction: onSubmit }),
  Push: ({ target, ...rest }: PushProps) => jsx(Action as Component<never>, { ...rest, onAction: () => push(target) }),
  /** Needs the `paste` Permission. Pastes into the app the user was in before opening the launcher. */
  Paste: ({ content, title = "Paste", icon = symbol("clipboardPaste"), ...rest }: ContentActionProps) =>
    jsx(Action as Component<never>, { title, icon, ...rest, onAction: () => __ilao.paste(content) }),
  /** Needs the `clipboard-write` Permission. */
  CopyToClipboard: ({ content, title = "Copy to Clipboard", icon = symbol("copy"), ...rest }: ContentActionProps) =>
    jsx(Action as Component<never>, { title, icon, ...rest, onAction: () => __ilao.copy(content) }),
  /** Needs the `open` Permission. */
  Open: ({ target, title = "Open", icon = symbol("externalLink"), ...rest }: OpenProps) =>
    jsx(Action as Component<never>, { title, icon, ...rest, onAction: () => __ilao.open(target) }),
  /** Needs the `open` Permission. */
  OpenInBrowser: ({ url, title = "Open in Browser", icon = symbol("globe"), ...rest }: OpenInBrowserProps) =>
    jsx(Action as Component<never>, { title, icon, ...rest, onAction: () => openInBrowser(url) }),
});

function openInBrowser(url: string) {
  if (!/^https?:\/\//i.test(url)) {
    throw new Error(`Action.OpenInBrowser only opens http and https addresses, not "${url}"`);
  }
  __ilao.open(url);
}

function symbol(name: SymbolName): Icon {
  return { type: "symbol", symbol: name };
}

interface Rendered {
  drawn: Drawn;
  key: string | undefined;
  props: Record<string, unknown>;
  children: Rendered[];
  actions: Rendered[];
  detail: Rendered[];
  dropdown: Rendered[];
}

interface Instance {
  hooks: unknown[];
}

interface StateSlot<T> {
  value: T;
}

interface EffectSlot {
  deps: unknown[] | undefined;
  cleanup: (() => void) | void;
}

interface Level {
  id: number;
  root: Node;
  instances: Map<string, Instance>;
  dropdown?: Dropdown;
}

interface Dropdown {
  picked: string | undefined;
  told: string | undefined;
}

let levels: Level[] = [];
const offered = new Map<number, Node>();
let nextLevel = 0;
let openCommand = "";
let instances = new Map<string, Instance>();
let visited = new Set<string>();
let current: Instance | undefined;
let hookIndex = 0;
let dirty = false;
let effects: (() => void)[] = [];

function hook<T>(make: () => T): T {
  if (!current) throw new Error("Hooks can only be called while a View renders");
  const index = hookIndex++;
  if (index >= current.hooks.length) current.hooks.push(make());
  return current.hooks[index] as T;
}

type SetState<T> = (next: T | ((previous: T) => T)) => void;

export function useState<T>(initial: T | (() => T)): [T, SetState<T>];
/** State that starts undefined, such as a field's error before the Form is submitted. */
export function useState<T = undefined>(): [T | undefined, SetState<T | undefined>];
export function useState<T>(initial?: T | (() => T)): [T | undefined, SetState<T | undefined>] {
  const slot = hook<StateSlot<T | undefined>>(() => ({
    value: typeof initial === "function" ? (initial as () => T)() : initial,
  }));
  const set = (next: T | undefined | ((previous: T | undefined) => T | undefined)) => {
    const value = typeof next === "function" ? (next as (previous: T | undefined) => T | undefined)(slot.value) : next;
    if (!Object.is(value, slot.value)) {
      slot.value = value;
      dirty = true;
    }
  };
  return [slot.value, set];
}

export function useEffect(effect: () => (() => void) | void, deps?: unknown[]): void {
  let fresh = false;
  const slot = hook<EffectSlot>(() => {
    fresh = true;
    return { deps, cleanup: undefined };
  });
  const changed = fresh || !deps || !slot.deps || deps.some((d, i) => !Object.is(d, slot.deps![i]));
  if (!changed) return;
  slot.deps = deps;
  effects.push(() => {
    if (slot.cleanup) slot.cleanup();
    slot.cleanup = effect();
  });
}

function render(node: Node, path: string): Rendered[] {
  if (node === null || node === undefined || typeof node === "boolean") return [];
  if (Array.isArray(node)) return node.flatMap((child, i) => render(child, `${path}[${keyOf(child) ?? i}]`));
  if (typeof node !== "object") return [];
  const element = node as Element;
  const name = (element.type as unknown as { [DRAWN]?: Drawn })[DRAWN];
  if (name) {
    return [
      {
        drawn: name,
        key: element.key,
        props: element.props,
        children: render(element.props.children as Node, `${path}/${name}`),
        actions: render(element.props.actions as Node, `${path}/${name}.actions`),
        detail: render(element.props.detail as Node, `${path}/${name}.detail`),
        dropdown: render(element.props.searchBarAccessory as Node, `${path}/${name}.dropdown`),
      },
    ];
  }
  const id = `${path}/${element.type.name || "component"}`;
  visited.add(id);
  let instance = instances.get(id);
  if (!instance) {
    instance = { hooks: [] };
    instances.set(id, instance);
  }
  const [outer, outerIndex] = [current, hookIndex];
  current = instance;
  hookIndex = 0;
  try {
    return render((element.type as Component<Record<string, unknown>>)(element.props), id);
  } finally {
    current = outer;
    hookIndex = outerIndex;
  }
}

function keyOf(node: Node): string | undefined {
  return node && typeof node === "object" && !Array.isArray(node) ? node.key : undefined;
}

const EMPTY: ViewSpec = { results: [], filtering: true };

let searchHandler: ((text: string) => void) | undefined;
let dropdownHandler: ((value: string) => void) | undefined;
let handlers = new Map<string, (values?: FormValues) => void | Promise<void>>();
let shown = "";
let defaultSearch: string | undefined;
let searchText: string | undefined;

/** Shows a View above the open one, such as a Form. Esc, or `pop()`, goes back to it. */
export function push(view: Node): void {
  if (nextLevel === 0) throw new Error("push() can only be called from a View");
  const id = nextLevel++;
  offered.set(id, view);
  __ilao.pushView(id);
}

/** Goes back from a View the Plugin pushed, such as after a Form is saved. */
export function pop(): void {
  __ilao.popView();
}

function addLevel(id: number, root: Node) {
  levels.push({ id, root, instances: new Map() });
}

function drawing<T>(work: () => T): T {
  __ilao.drawing(levels[levels.length - 1]?.id);
  try {
    return work();
  } finally {
    __ilao.drawing();
  }
}

function search(text: string) {
  drawing(() => searchHandler?.(text));
}

function flush(): string {
  return drawing(draw);
}

function redrawn(): string | null {
  if (levels.length === 0) return null;
  const before = shown;
  const after = flush();
  return after === before ? null : after;
}

function draw(): string {
  let list = EMPTY;
  for (let round = 0; ; round++) {
    if (round === 50) throw new Error("The View kept changing its state while rendering");
    dirty = false;
    visited = new Set();
    effects = [];
    const top = levels[levels.length - 1];
    instances = top?.instances ?? new Map();
    const tree = top ? render(top.root, "") : [];
    for (const [id, instance] of instances) {
      if (!visited.has(id)) {
        cleanUp(instance);
        instances.delete(id);
      }
    }
    list = read(tree);
    for (const effect of effects) effect();
    if (!dirty) break;
  }
  shown = JSON.stringify(list);
  return shown;
}

function cleanUp(instance: Instance) {
  for (const slot of instance.hooks) {
    const cleanup = (slot as Partial<EffectSlot>).cleanup;
    if (typeof cleanup === "function") cleanup();
  }
}

function read(tree: Rendered[]): ViewSpec {
  const views: Drawn[] = ["list", "grid", "detail", "form"];
  const view = tree.find((node) => views.includes(node.drawn));
  handlers = new Map();
  defaultSearch = (view?.props as SearchProps | undefined)?.defaultSearchText;
  searchHandler = view?.props.onSearchTextChange as ((text: string) => void) | undefined;
  dropdownHandler = undefined;
  if (!view) return EMPTY;
  const { isLoading: loading } = view.props as LoadingProps;
  if (view.drawn === "form") return { ...formOf(view), loading };
  if (view.drawn === "detail") {
    const props = view.props as unknown as DetailProps & { title?: string };
    const detail = detailOf(props);
    const result = { id: "detail", title: props.title ?? "", actions: actionsOf("detail", view), detail };
    return { results: [result], filtering: false, layout: { type: "detail" }, loading };
  }
  const grid = view.drawn === "grid";
  const items = inSections<ListItemProps & Partial<GridItemProps>>(view.children, grid ? "grid-item" : "list-item");
  const seen = new Set<string>();
  const results = items.map(({ node: item, props, section }, i): ResultSpec => {
    const id = props.id ?? item.key ?? String(i);
    if (seen.has(id))
      throw new Error(`Two List.Items or Grid.Items have the id "${id}". Give each one its own id or key.`);
    seen.add(id);
    const icon = props.content ? iconOf(props.content) : props.icon;
    const detailProps = item.detail.find((node) => node.drawn === "item-detail")?.props as DetailProps | undefined;
    const detail = detailProps && detailOf(detailProps);
    const { title, subtitle, accessories, done } = props;
    return { id, title, subtitle, icon, accessories, done, actions: actionsOf(id, item), detail, section };
  });
  const emptyView = view.children.find((node) => node.drawn === "empty-view");
  const empty = emptyView && emptyOf(emptyView);
  const placeholder = (view.props as SearchProps).searchBarPlaceholder;
  const layout: ViewSpec["layout"] = grid
    ? { type: "grid", columns: Math.min(12, Math.max(1, Math.round((view.props as GridProps).columns ?? 5))) }
    : { type: "list", detailPane: Boolean((view.props as ListProps).isShowingDetail) };
  const dropdown = dropdownOf(view.dropdown.find((node) => node.drawn === "dropdown"));
  return { results, filtering: !searchHandler, layout, loading, empty, placeholder, searchText, dropdown };
}

function inSections<P>(nodes: Rendered[], drawn: Drawn): { node: Rendered; props: P; section: string | undefined }[] {
  return nodes.flatMap((node) => {
    const inSection = node.drawn === "section";
    const section = inSection ? (node.props as SectionProps).title : undefined;
    const members = (inSection ? node.children : [node]).filter((member) => member.drawn === drawn);
    return members.map((member) => ({ node: member, props: member.props as P, section }));
  });
}

function dropdownOf(node: Rendered | undefined): DropdownSpec | undefined {
  const level = levels[levels.length - 1];
  if (!node) {
    level.dropdown = undefined;
    return undefined;
  }
  const { value, defaultValue, onChange, storeValue } = node.props as FilterDropdownProps;
  const items = inSections<FilterDropdownItemProps>(node.children, "dropdown-item").map(
    ({ props, section }): DropdownItemSpec => ({ value: props.value, title: props.title, section }),
  );
  if (items.length === 0) return undefined;
  const isOffered = (value: string | undefined) => items.some((item) => item.value === value);
  const key = `ilao:dropdown:${openCommand}`;
  const dropdown = (level.dropdown ??= { picked: storeValue ? stored(key) : undefined, told: undefined });
  if (dropdown.told === dropdown.picked && !isOffered(dropdown.picked)) dropdown.picked = undefined;
  const chosen = [dropdown.picked, value, defaultValue].find(isOffered) ?? items[0].value;
  if (chosen !== dropdown.told) {
    dropdown.told = chosen;
    if (chosen !== value) effects.push(() => onChange?.(chosen));
  }
  const shown = value !== undefined && isOffered(value) ? value : chosen;
  dropdownHandler = (picked) => {
    if (picked === shown) return;
    level.dropdown = { picked, told: picked };
    dirty = true;
    onChange?.(picked);
    if (storeValue) __ilao.storageSet(key, JSON.stringify(picked));
  };
  return { items, value: shown };
}

function stored(key: string): string | undefined {
  const json = __ilao.storageGet(key);
  return json === undefined ? undefined : (JSON.parse(json) as string);
}

const EMPTY_VIEW = "\nempty";

function emptyOf(node: Rendered): ResultSpec {
  const { title, description, icon } = node.props as unknown as EmptyViewProps;
  return { id: EMPTY_VIEW, title, subtitle: description, icon, actions: actionsOf(EMPTY_VIEW, node) };
}

function formOf(view: Rendered): ViewSpec {
  const { title } = view.props as FormProps;
  const fields = view.children
    .filter((node) => node.drawn === "field")
    .map((node): FieldSpec => {
      const props = node.props as unknown as TextFieldProps & { kind: FieldKind; defaultValue?: FieldValue };
      let kind = props.kind;
      if (kind.type === "dropdown") {
        const items = node.children.filter((child) => child.drawn === "dropdown-item");
        kind = { type: "dropdown", options: items.map((item) => item.props as { value: string; title: string }) };
      }
      const { id, title, placeholder, defaultValue: value, error } = props;
      return { id, title, kind, placeholder, value, error };
    });
  const result = { id: "form", title: title ?? "", actions: actionsOf("form", view) };
  return { results: [result], filtering: false, layout: { type: "form" }, title, form: fields };
}

function actionsOf(id: string, node: Rendered): ActionSpec[] {
  const panel = node.actions.find((child) => child.drawn === "action-panel");
  let group = 0;
  let last: Rendered | undefined;
  return (panel?.children ?? [])
    .flatMap((child) => {
      const section = child.drawn === "section" ? child : undefined;
      const members = (section ? section.children : [child]).filter((member) => member.drawn === "action");
      return members.map((action) => ({ action, section }));
    })
    .map(({ action, section }, a): ActionSpec => {
      if (a > 0 && section !== last) group++;
      last = section;
      const { title, icon, shortcut, confirm, style, onAction } = action.props as unknown as ActionProps;
      const groupTitle = (section?.props as ActionPanelSectionProps | undefined)?.title;
      handlers.set(`${id}\n${a}`, onAction);
      return { id: String(a), title, icon, shortcut, confirm, style, group, groupTitle };
    });
}

function detailOf({ markdown, metadata }: DetailProps): DetailSpec {
  return { markdown, metadata };
}

function iconOf(content: { source: string } | Icon): Icon {
  return "source" in content ? { type: "image", path: content.source } : content;
}

function close(stillOpen = 0): void {
  while (levels.length > stillOpen) {
    const top = levels.pop();
    for (const instance of top?.instances.values() ?? []) cleanUp(instance);
  }
  if (levels.length > 0) {
    flush();
    return;
  }
  offered.clear();
  instances = new Map();
  searchHandler = undefined;
  dropdownHandler = undefined;
  handlers = new Map();
  shown = "";
}

export const viewHost = {
  open(component: Component<never>, text: string, command: string): string {
    close();
    openCommand = command;
    addLevel(nextLevel++, jsx(component, null));
    flush();
    if (text) search(text);
    else if (defaultSearch) search((searchText = defaultSearch));
    const opened = flush();
    searchText = undefined;
    return opened;
  },
  search(text: string, pushed: number[]): string {
    const same = levels.slice(1).filter((level, i) => level.id === pushed[i]).length;
    if (levels.length > 1 + same) close(1 + same);
    for (const id of pushed.slice(same)) {
      if (offered.has(id)) addLevel(id, offered.get(id));
      offered.delete(id);
    }
    if (levels.length > 1 + same) flush();
    search(text);
    return flush();
  },
  dropdownChanged(value: string): void {
    drawing(() => dropdownHandler?.(value));
  },
  async act(resultId: string, actionId: string, values?: string): Promise<string | null> {
    const handler = handlers.get(`${resultId}\n${actionId}`);
    if (handler) await handler(values === undefined ? undefined : (JSON.parse(values) as FormValues));
    return redrawn();
  },
  rendered(): string | null | undefined {
    return dirty && levels.length > 0 ? redrawn() : undefined;
  },
  isOpen(level: number): boolean {
    return levels.some((open) => open.id === level);
  },
  close,
};
