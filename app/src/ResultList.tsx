import type { Ref } from "react";
// Generated from the Rust types by `cargo test -p spotlight-core` (ts-rs); don't edit.
import type { ResultRow } from "./bindings/ResultRow";
import type { Input } from "./bindings/Input";
import type { RootSearch } from "./bindings/RootSearch";
import { IconView } from "./IconView";
import { mouseTarget } from "./mouse";

/**
 * Root Search's Results under a label: "Recent" for an empty query, "Results" once
 * something is typed. An answer worked out from the query (a calculation) is drawn
 * as a large card rather than a row.
 */
export function ResultList({
  root,
  ref,
  send,
}: {
  root: RootSearch;
  ref: Ref<HTMLDivElement>;
  send: (input: Input) => void;
}) {
  const empty = root.results.length === 0;
  return (
    <div ref={ref} className="results">
      {!empty && <h2 className="section">{root.query ? "Results" : "Recent"}</h2>}
      {root.results.map((r, i) => (
        <Row
          key={r.id}
          row={r}
          selected={i === root.selected}
          {...mouseTarget({ type: "result", index: i }, send, i === root.selected)}
        />
      ))}
      {empty && (
        <p className="empty">{root.query ? `No results for "${root.query}"` : "Type to search apps and commands"}</p>
      )}
    </div>
  );
}

function Row({ row, selected, ...mouse }: { row: ResultRow; selected: boolean } & ReturnType<typeof mouseTarget>) {
  if (row.answer) {
    return (
      <div className={selected ? "answer selected" : "answer"} {...mouse}>
        <span className="answer-equals">=</span>
        <span className="answer-value">{row.title}</span>
        <span className="answer-source">{row.subtitle}</span>
      </div>
    );
  }
  return (
    <div className={selected ? "result selected" : "result"} {...mouse}>
      {row.icon ? <IconView icon={row.icon} /> : <span className="icon placeholder" />}
      <span className="title">{row.title}</span>
      <span className="subtitle">{row.subtitle}</span>
    </div>
  );
}
