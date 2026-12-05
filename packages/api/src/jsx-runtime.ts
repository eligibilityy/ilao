export type Node = Element | Node[] | string | number | boolean | null | undefined;

export interface Element {
  type: Component<never>;
  props: Record<string, unknown>;
  key: string | undefined;
}

export type Component<P> = (props: P) => Node;

export function jsx(type: Component<never>, props: Record<string, unknown> | null, key?: string | number): Element {
  return { type, props: props ?? {}, key: key === undefined ? undefined : String(key) };
}

export const jsxs = jsx;
export const jsxDEV = jsx;

export function Fragment({ children }: { children?: Node }): Node {
  return children;
}

export declare namespace JSX {
  type Element = import("./jsx-runtime").Element;
  type ElementType = (props: any) => Node;
  interface ElementChildrenAttribute {
    children: unknown;
  }
  interface IntrinsicAttributes {
    key?: string | number;
  }
  type IntrinsicElements = Record<never, never>;
}
