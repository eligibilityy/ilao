import type { ReactNode } from "react";
import type { Quantity } from "../../packages/api/src/bindings/Quantity";
import type { ResultRow } from "./bindings/ResultRow";
import type { mouseTarget } from "./mouse";
import { SYMBOLS } from "./symbols";

export function AnswerCard({
  row,
  selected,
  hints,
  ...mouse
}: { row: ResultRow; selected: boolean; hints?: ReactNode } & ReturnType<typeof mouseTarget>) {
  const asked = row.conversion?.asked;
  const answer = row.conversion?.answer;
  const note = row.accessories.find((a) => a.type === "text");
  return (
    <div className={selected ? "answer selected" : "answer"} {...mouse}>
      <Side text={asked ? written(asked) : row.subtitle} label={asked && named(asked)} />
      <span className="answer-divider" aria-hidden="true">
        <span className="answer-arrow" dangerouslySetInnerHTML={{ __html: SYMBOLS.arrowRight }} />
      </span>
      <Side text={answer ? written(answer) : row.title} label={answer && named(answer)} />
      {note && <span className="answer-note">{note.text}</span>}
      {hints !== undefined && <span className="row-hints">{hints}</span>}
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

function written(quantity: Quantity): string {
  return quantity.type === "money" ? money(quantity.amount, quantity.currency) : quantity.text;
}

function named(quantity: Quantity): string {
  return quantity.type === "money" ? currencyName(quantity.currency) : quantity.unit;
}

const formats = new Map<string, Intl.NumberFormat>();

function money(amount: number, currency: string): string {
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
