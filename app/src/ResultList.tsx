import { Fragment, type Ref } from "react";
import type { ResultRow } from "./bindings/ResultRow";
import type { Input } from "./bindings/Input";
import type { ListView } from "./bindings/ListView";
import { IconView } from "./IconView";
import { mouseTarget } from "./mouse";

export function ResultList({
  list,
  inView,
  ref,
  send,
}: {
  list: ListView;
  inView: boolean;
  ref: Ref<HTMLDivElement>;
  send: (input: Input) => void;
}) {
  const empty = list.results.length === 0;
  return (
    <div ref={ref} className="results">
      {list.results.map((r, i) => {
        const section = list.sections.find((s) => s.start === i);
        return (
          <Fragment key={r.id}>
            {section && <h2 className="section">{section.title}</h2>}
            <Row
              row={r}
              selected={i === list.selected}
              {...mouseTarget({ type: "result", index: i }, send, i === list.selected)}
            />
          </Fragment>
        );
      })}
      {empty && (
        <p className="empty">
          {list.query ? `No results for "${list.query}"` : inView ? "" : "Type to search apps and commands"}
        </p>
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
      {row.icon ? <IconView icon={row.icon} tile /> : <span className="icon placeholder" />}
      <span className="title">{row.title}</span>
      <span className="subtitle">{row.subtitle}</span>
      {row.keyword && <kbd className="keyword">{row.keyword}</kbd>}
    </div>
  );
}
