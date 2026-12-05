/// <reference path="./host.d.ts" />
import type { ActionSpec } from "./bindings/ActionSpec";
import type { Confirmation } from "./bindings/Confirmation";
import type { ViewSpec } from "./bindings/ViewSpec";
import type { ResultSpec } from "./bindings/ResultSpec";
import type { Detail as DetailSpec } from "../../../app/src/bindings/Detail";
import type { Icon } from "../../../app/src/bindings/Icon";
import type { MetadataEntry } from "../../../app/src/bindings/MetadataEntry";
import type { Shortcut } from "../../../app/src/bindings/Shortcut";
import { jsx, type Component, type Element, type Node } from "./jsx-runtime";

// The launcher draws these. Rendering stops at them and reads their props.
const DRAWN = Symbol("drawn");
type Drawn = "list" | "list-item" | "item-detail" | "detail" | "grid" | "grid-item" | "action-panel" | "action";

function drawn<P>(name: Drawn): Component<P> {
  const component = (() => null) as Component<P>;
  return Object.assign(component, { [DRAWN]: name });
}

export interface ListProps {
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
} = Object.assign(drawn<ListProps>("list"), {
  Item: Object.assign(drawn<ListItemProps>("list-item"), { Detail: drawn<DetailProps>("item-detail") }),
});

/** A whole View of markdown, with Actions for the Action Panel. */
export const Detail: Component<DetailProps & { title?: string; actions?: Node }> = drawn("detail");

export interface GridProps {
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

export const Grid: Component<GridProps> & { Item: Component<GridItemProps> } = Object.assign(drawn<GridProps>("grid"), {
  Item: drawn<GridItemProps>("grid-item"),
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

export const Action: Component<ActionProps> & {
  Paste: Component<ContentActionProps>;
  CopyToClipboard: Component<ContentActionProps>;
} = Object.assign(drawn<ActionProps>("action"), {
  /** Needs the `paste` Permission. Pastes into the app the user was in before opening the launcher. */
  Paste: ({ content, title = "Paste", ...rest }: ContentActionProps) =>
    jsx(Action as Component<never>, { title, ...rest, onAction: () => __spotlight.paste(content) }),
  /** Needs the `clipboard-write` Permission. */
  CopyToClipboard: ({ content, title = "Copy to Clipboard", ...rest }: ContentActionProps) =>
    jsx(Action as Component<never>, { title, ...rest, onAction: () => __spotlight.copy(content) }),
});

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

export function useState<T>(initial: T | (() => T)): [T, (next: T | ((previous: T) => T)) => void] {
  const slot = hook<StateSlot<T>>(() => ({
    value: typeof initial === "function" ? (initial as () => T)() : initial,
  }));
  const set = (next: T | ((previous: T) => T)) => {
    const value = typeof next === "function" ? (next as (previous: T) => T)(slot.value) : next;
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

// One open View per Plugin: the launcher shows a single Command View at a time.
let root: Component<never> | undefined;
let searchHandler: ((text: string) => void) | undefined;
let handlers = new Map<string, () => void | Promise<void>>();
let shown = "";

function flush(): string {
  let list = EMPTY;
  for (let round = 0; ; round++) {
    if (round === 50) throw new Error("The View kept changing its state while rendering");
    dirty = false;
    visited = new Set();
    effects = [];
    const tree = root ? render(jsx(root, null), "") : [];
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
  const view = tree.find((node) => node.drawn === "list" || node.drawn === "grid" || node.drawn === "detail");
  handlers = new Map();
  searchHandler = view?.props.onSearchTextChange as ((text: string) => void) | undefined;
  if (!view) return EMPTY;
  if (view.drawn === "detail") {
    const props = view.props as unknown as DetailProps & { title?: string };
    const detail = detailOf(props);
    const result = { id: "detail", title: props.title ?? "", actions: actionsOf("detail", view), detail };
    return { results: [result], filtering: false, layout: { type: "detail" } };
  }
  const grid = view.drawn === "grid";
  const items = view.children.filter((node) => node.drawn === (grid ? "grid-item" : "list-item"));
  const seen = new Set<string>();
  const results = items.map((item, i): ResultSpec => {
    const props = item.props as unknown as ListItemProps & Partial<GridItemProps>;
    const id = props.id ?? item.key ?? String(i);
    if (seen.has(id))
      throw new Error(`Two List.Items or Grid.Items have the id "${id}". Give each one its own id or key.`);
    seen.add(id);
    const icon = props.content ? iconOf(props.content) : props.icon;
    const detailProps = item.detail.find((node) => node.drawn === "item-detail")?.props as DetailProps | undefined;
    const detail = detailProps && detailOf(detailProps);
    return { id, title: props.title, subtitle: props.subtitle, icon, actions: actionsOf(id, item), detail };
  });
  const layout: ViewSpec["layout"] = grid
    ? { type: "grid", columns: Math.min(12, Math.max(1, Math.round((view.props as GridProps).columns ?? 5))) }
    : { type: "list", detailPane: Boolean((view.props as ListProps).isShowingDetail) };
  return { results, filtering: !searchHandler, layout };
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

function close() {
  for (const instance of instances.values()) cleanUp(instance);
  instances = new Map();
  root = undefined;
  searchHandler = undefined;
  handlers = new Map();
  shown = "";
}

// What the Plugin Drawn calls. Every call answers with the View as JSON, or null when an
// Action left it as it was.
export const viewHost = {
  open(component: Component<never>, text: string): string {
    close();
    root = component;
    flush();
    if (text && searchHandler) searchHandler(text);
    return flush();
  },
  search(text: string): string {
    if (searchHandler) searchHandler(text);
    return flush();
  },
  async act(resultId: string, actionId: string): Promise<string | null> {
    const before = shown;
    const handler = handlers.get(`${resultId}\n${actionId}`);
    if (handler) await handler();
    const after = flush();
    return after === before ? null : after;
  },
  // Called once the Plugin's pending promises have run, for state they set since.
  rendered(): string | null {
    return dirty && root ? flush() : null;
  },
  close,
};
