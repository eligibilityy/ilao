// The screen model, as the Launcher Core sends it (crates/spotlight-core/src/lib.rs).
// Keep these types in step with the Rust ones.

export type Screen = {
  visible: boolean;
  view: View;
};

export type View = { type: "rootSearch" } & RootSearch;

export type RootSearch = {
  query: string;
  results: ResultRow[];
  /** Index into `results` of the Result that Enter runs. */
  selected: number | null;
};

export type ResultRow = {
  id: string;
  title: string;
  subtitle: string;
};

/** What the page reports to the core. Mirrors the Rust `Input` enum. */
export type Input =
  | { type: "queryChanged"; value: string }
  | { type: "key"; value: "enter" | "escape" };
