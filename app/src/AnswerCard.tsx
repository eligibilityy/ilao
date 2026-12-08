import type { Amount } from "../../packages/api/src/bindings/Amount";
import type { ListView } from "./bindings/ListView";
import type { ResultRow } from "./bindings/ResultRow";
import { Keys } from "./ActionPanel";
import type { mouseTarget } from "./mouse";
import { SYMBOLS } from "./symbols";

export function AnswerCard({
  row,
  selected,
  list,
  ...mouse
}: { row: ResultRow; selected: boolean; list: ListView } & ReturnType<typeof mouseTarget>) {
  const asked = row.money?.asked;
  const answer = row.money?.answer;
  const note = row.accessories.find((a) => a.type === "text");
  return (
    <div className={selected ? "answer selected" : "answer"} {...mouse}>
      <Side text={asked ? written(asked) : row.subtitle} label={asked && currencyName(asked.currency)} />
      <span className="answer-arrow" aria-hidden="true" dangerouslySetInnerHTML={{ __html: SYMBOLS.arrowRight }} />
      <Side text={answer ? written(answer) : row.title} label={answer && currencyName(answer.currency)} />
      <div className="answer-footer">
        <span className="answer-note">{note?.text}</span>
        {selected && list.primaryAction && (
          <span className="answer-action">
            {list.primaryAction} <Keys shortcut={list.primaryShortcut} />
          </span>
        )}
      </div>
    </div>
  );
}

function Side({ text, label }: { text: string; label?: string }) {
  return (
    <div className="answer-side">
      <span className="answer-text" title={text}>
        {text}
      </span>
      {label && <span className="answer-label">{label}</span>}
    </div>
  );
}

const formats = new Map<string, Intl.NumberFormat>();

function written({ amount, currency }: Amount): string {
  try {
    let format = formats.get(currency);
    if (!format) {
      format = new Intl.NumberFormat(undefined, { style: "currency", currency });
      formats.set(currency, format);
    }
    return format.format(amount);
  } catch {
    return `${amount} ${currency}`;
  }
}

const currencyNames = new Intl.DisplayNames(undefined, { type: "currency" });

function currencyName(currency: string): string {
  try {
    return currencyNames.of(currency) ?? currency;
  } catch {
    return currency;
  }
}
