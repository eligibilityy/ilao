import { Fragment, type Ref } from "react";
import type { Accessory } from "./bindings/Accessory";
import type { ResultRow } from "./bindings/ResultRow";
import type { Input } from "./bindings/Input";
import type { ListView } from "./bindings/ListView";
import { Keys } from "./ActionPanel";
import { Countdown } from "./Countdown";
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
              list={list}
              {...mouseTarget({ type: "result", index: i }, send)}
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

function Row({
  row,
  selected,
  list,
  ...mouse
}: { row: ResultRow; selected: boolean; list: ListView } & ReturnType<typeof mouseTarget>) {
  if (row.answer) {
    return (
      <div className={selected ? "answer selected" : "answer"} {...mouse}>
        {row.subtitle && <span className="answer-question">{row.subtitle}</span>}
        {selected && list.primaryAction && (
          <span className="answer-action">
            {list.primaryAction} <Keys shortcut={list.primaryShortcut} />
          </span>
        )}
        <span className="answer-value">{row.title}</span>
      </div>
    );
  }
  return (
    <div className={selected ? "result selected" : "result"} {...mouse}>
      <IconView icon={row.icon} tile />
      <span className="title">{row.title}</span>
      {row.subtitle && <span className="subtitle">{row.subtitle}</span>}
      {(row.accessories.length > 0 || row.keyword || row.source) && (
        <span className="accessories">
          {row.accessories.map((a, i) => (
            <AccessoryView key={i} accessory={a} />
          ))}
          {row.keyword && <kbd className="keyword">{row.keyword}</kbd>}
          {row.source && <span className="source">{row.source}</span>}
        </span>
      )}
    </div>
  );
}

function AccessoryView({ accessory }: { accessory: Accessory }) {
  switch (accessory.type) {
    case "text":
      return <span className="accessory-text">{accessory.text}</span>;
    case "tag":
      return (
        <span className="tag" style={accessory.color ? { color: accessory.color } : undefined}>
          {accessory.text}
        </span>
      );
    case "keys":
      return (
        <span className="keys">
          {accessory.keys.map((key, i) => (
            <kbd key={i}>{key}</kbd>
          ))}
        </span>
      );
    case "state":
      return (
        <span className={accessory.on ? "state on" : "state"} role="img" aria-label={accessory.on ? "On" : "Off"} />
      );
    case "countdown":
      return <Countdown until={accessory.until} />;
  }
}
