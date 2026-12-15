import type { Ref } from "react";
import type { Input } from "./bindings/Input";
import type { ListView } from "./bindings/ListView";
import { IconView } from "./IconView";
import { mouseTarget } from "./mouse";

export function GridView({
  list,
  columns,
  ref,
  send,
}: {
  list: ListView;
  columns: number;
  ref: Ref<HTMLDivElement>;
  send: (input: Input) => void;
}) {
  return (
    <div ref={ref} className="grid" style={{ gridTemplateColumns: `repeat(${Math.max(1, columns)}, minmax(0, 1fr))` }}>
      {list.results.map((r, i) => (
        <div
          key={r.id}
          className={i === list.selected ? "cell selected" : "cell"}
          aria-label={r.title}
          {...mouseTarget({ type: "result", index: i }, send)}
        >
          <div className="cell-content">
            <IconView icon={r.icon} />
          </div>
          {r.icon?.type !== "emoji" && <span className="cell-title">{r.title}</span>}
          {r.subtitle && <span className="cell-subtitle">{r.subtitle}</span>}
        </div>
      ))}
      {list.results.length === 0 && <p className="empty">{list.noResults ? `No results for "${list.query}"` : ""}</p>}
    </div>
  );
}
