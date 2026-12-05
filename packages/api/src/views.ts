import type { ActionSpec } from "./bindings/ActionSpec";
import type { ListSpec } from "./bindings/ListSpec";
import type { ResultSpec } from "./bindings/ResultSpec";
import type { Icon } from "../../../app/src/bindings/Icon";
import type { Shortcut } from "../../../app/src/bindings/Shortcut";
import { jsx, type Component, type Element, type Node } from "./jsx-runtime";

declare const __spotlight: {
  paste(text: string): void;
  copy(text: string): void;
};

// The launcher draws these. Rendering stops at them and reads their props.
const HOST = Symbol("host");
type Host = "list" | "list-item" | "action-panel" | "action";

function host<P>(name: Host): Component<P> {
  const component = (() => null) as Component<P>;
  return Object.assign(component, { [HOST]: name });
}

export interface ListProps {
  children?: Node;
  /** Called with the search text as it changes. Without it, the launcher filters Items by title. */
  onSearchTextChange?: (text: string) => void;
}

export interface ListItemProps {
  id?: string;
  title: string;
  subtitle?: string;
  icon?: Icon;
  actions?: Node;
}

export const List: Component<ListProps> & { Item: Component<ListItemProps> } = Object.assign(host<ListProps>("list"), {
  Item: host<ListItemProps>("list-item"),
});

export const ActionPanel: Component<{ children?: Node }> = host("action-panel");

export interface ActionProps {
  title: string;
  icon?: Icon;
  shortcut?: Shortcut;
  onAction: () => void;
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
} = Object.assign(host<ActionProps>("action"), {
  /** Needs the `paste` Permission. Pastes into the app the user was in before opening the launcher. */
  Paste: ({ content, title = "Paste", ...rest }: ContentActionProps) =>
    jsx(Action as Component<never>, { title, ...rest, onAction: () => __spotlight.paste(content) }),
  /** Needs the `clipboard-write` Permission. */
  CopyToClipboard: ({ content, title = "Copy to Clipboard", ...rest }: ContentActionProps) =>
    jsx(Action as Component<never>, { title, ...rest, onAction: () => __spotlight.copy(content) }),
});

interface Rendered {
  host: Host;
  props: Record<string, unknown>;
  children: Rendered[];
  actions: Rendered[];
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
  const name = (element.type as unknown as { [HOST]?: Host })[HOST];
  if (name) {
    return [
      {
        host: name,
        props: element.props,
        children: render(element.props.children as Node, `${path}/${name}`),
        actions: render(element.props.actions as Node, `${path}/${name}.actions`),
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

const EMPTY: ListSpec = { results: [], filtering: true };

// One open View per Plugin: the launcher shows a single Command View at a time.
let root: Component<never> | undefined;
let searchHandler: ((text: string) => void) | undefined;
let handlers = new Map<string, () => void>();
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

function read(tree: Rendered[]): ListSpec {
  const list = tree.find((node) => node.host === "list");
  handlers = new Map();
  searchHandler = list?.props.onSearchTextChange as ((text: string) => void) | undefined;
  if (!list) return EMPTY;
  const items = list.children.filter((node) => node.host === "list-item");
  const results = items.map((item, i): ResultSpec => {
    const props = item.props as unknown as ListItemProps;
    const id = props.id ?? String(i);
    const panel = item.actions.find((node) => node.host === "action-panel");
    const actions = (panel?.children ?? [])
      .filter((node) => node.host === "action")
      .map((action, a): ActionSpec => {
        const { title, icon, shortcut, onAction } = action.props as unknown as ActionProps;
        handlers.set(`${id}\n${a}`, onAction);
        return { id: String(a), title, icon, shortcut };
      });
    return { id, title: props.title, subtitle: props.subtitle, icon: props.icon, actions };
  });
  return { results, filtering: !searchHandler };
}

function close() {
  for (const instance of instances.values()) cleanUp(instance);
  instances = new Map();
  root = undefined;
  searchHandler = undefined;
  handlers = new Map();
  shown = "";
}

// What the Plugin Host calls. Every call answers with the View as JSON, or null when an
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
  act(resultId: string, actionId: string): string | null {
    const before = shown;
    const handler = handlers.get(`${resultId}\n${actionId}`);
    if (handler) handler();
    const after = flush();
    return after === before ? null : after;
  },
  close,
};
