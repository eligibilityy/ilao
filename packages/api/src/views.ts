/// <reference path="./host.d.ts" />
import type { ActionSpec } from "./bindings/ActionSpec";
import type { Confirmation } from "./bindings/Confirmation";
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
  | "list-section"
  | "item-detail"
  | "detail"
  | "grid"
  | "grid-item"
  | "grid-section"
  | "empty-view"
  | "form"
  | "field"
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
  /** Shown when the List has no Items and isn't loading. Put it inside the List, beside its Items. */
  EmptyView: Component<EmptyViewProps>;
} = Object.assign(drawn<ListProps>("list"), {
  Item: Object.assign(drawn<ListItemProps>("list-item"), { Detail: drawn<DetailProps>("item-detail") }),
  Section: drawn<SectionProps>("list-section"),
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
  /** Shown when the Grid has no Items and isn't loading. Put it inside the Grid, beside its Items. */
  EmptyView: Component<EmptyViewProps>;
} = Object.assign(drawn<GridProps>("grid"), {
  Item: drawn<GridItemProps>("grid-item"),
  Section: drawn<SectionProps>("grid-section"),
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

export const ActionPanel: Component<{ children?: Node }> = drawn("action-panel");

export interface ActionProps {
  title: string;
  icon?: Icon;
  shortcut?: Shortcut;
  /** Asks this in the launcher first, for an Action that can't be undone. */
  confirm?: Confirmation;
  onAction: () => void | Promise<void>;
}

interface ContentActionProps {
  content: string;
  title?: string;
  icon?: Icon;
  shortcut?: Shortcut;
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
});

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
}

let levels: Level[] = [];
const offered = new Map<number, Node>();
let nextLevel = 0;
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
let handlers = new Map<string, (values?: FormValues) => void | Promise<void>>();
let shown = "";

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
  searchHandler = view?.props.onSearchTextChange as ((text: string) => void) | undefined;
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
  const items = view.children.flatMap((node) => {
    const inSection = node.drawn === (grid ? "grid-section" : "list-section");
    const section = inSection ? (node.props as SectionProps).title : undefined;
    const nodes = inSection ? node.children : [node];
    return nodes.filter((n) => n.drawn === (grid ? "grid-item" : "list-item")).map((item) => ({ item, section }));
  });
  const seen = new Set<string>();
  const results = items.map(({ item, section }, i): ResultSpec => {
    const props = item.props as unknown as ListItemProps & Partial<GridItemProps>;
    const id = props.id ?? item.key ?? String(i);
    if (seen.has(id))
      throw new Error(`Two List.Items or Grid.Items have the id "${id}". Give each one its own id or key.`);
    seen.add(id);
    const icon = props.content ? iconOf(props.content) : props.icon;
    const detailProps = item.detail.find((node) => node.drawn === "item-detail")?.props as DetailProps | undefined;
    const detail = detailProps && detailOf(detailProps);
    const { title, subtitle, accessories } = props;
    return { id, title, subtitle, icon, accessories, actions: actionsOf(id, item), detail, section };
  });
  const emptyView = view.children.find((node) => node.drawn === "empty-view");
  const empty = emptyView && emptyOf(emptyView);
  const placeholder = (view.props as SearchProps).searchBarPlaceholder;
  const layout: ViewSpec["layout"] = grid
    ? { type: "grid", columns: Math.min(12, Math.max(1, Math.round((view.props as GridProps).columns ?? 5))) }
    : { type: "list", detailPane: Boolean((view.props as ListProps).isShowingDetail) };
  return { results, filtering: !searchHandler, layout, loading, empty, placeholder };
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
  return (panel?.children ?? [])
    .filter((child) => child.drawn === "action")
    .map((action, a): ActionSpec => {
      const { title, icon, shortcut, confirm, onAction } = action.props as unknown as ActionProps;
      handlers.set(`${id}\n${a}`, onAction);
      return { id: String(a), title, icon, shortcut, confirm };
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
  handlers = new Map();
  shown = "";
}

export const viewHost = {
  open(component: Component<never>, text: string): string {
    close();
    addLevel(nextLevel++, jsx(component, null));
    flush();
    if (text) search(text);
    return flush();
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
