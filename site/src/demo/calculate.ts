import type { Conversion } from "../../../packages/api/src/bindings/Conversion";

export function format(value: number): string {
  return Number(value.toPrecision(12)).toLocaleString("en-US", { maximumFractionDigits: 10 });
}

export function calculate(text: string): string | null {
  const source = text.replace(/\s+/g, "").replace(/[x×]/g, "*").replace(/÷/g, "/");
  if (!/^[\d.+\-*/^%()]+$/.test(source) || !/.[+\-*/^%]/.test(source)) return null;
  let at = 0;
  const next = () => source[at];

  function sum(): number {
    let value = product();
    while (next() === "+" || next() === "-") {
      const op = source[at++];
      const right = product();
      value = op === "+" ? value + right : value - right;
    }
    return value;
  }

  function product(): number {
    let value = power();
    for (let op = next(); op === "*" || op === "/" || op === "%"; op = next()) {
      at++;
      const right = power();
      value = op === "*" ? value * right : op === "/" ? value / right : value % right;
    }
    return value;
  }

  function power(): number {
    const base = signed();
    if (next() !== "^") return base;
    at++;
    return base ** power();
  }

  function signed(): number {
    if (next() === "-") {
      at++;
      return -signed();
    }
    if (next() === "+") {
      at++;
      return signed();
    }
    return atom();
  }

  function atom(): number {
    if (next() === "(") {
      at++;
      const value = sum();
      if (next() !== ")") throw new Error("unclosed");
      at++;
      return value;
    }
    const digits = /^\d*\.?\d+/.exec(source.slice(at));
    if (!digits) throw new Error("not a number");
    at += digits[0].length;
    return Number(digits[0]);
  }

  try {
    const value = sum();
    return at === source.length && Number.isFinite(value) ? format(value) : null;
  } catch {
    return null;
  }
}

const UNITS: Record<string, { name: string; kind: string; factor: number }> = {
  km: { name: "Kilometers", kind: "length", factor: 1000 },
  m: { name: "Meters", kind: "length", factor: 1 },
  cm: { name: "Centimeters", kind: "length", factor: 0.01 },
  mi: { name: "Miles", kind: "length", factor: 1609.344 },
  ft: { name: "Feet", kind: "length", factor: 0.3048 },
  in: { name: "Inches", kind: "length", factor: 0.0254 },
  kg: { name: "Kilograms", kind: "mass", factor: 1 },
  g: { name: "Grams", kind: "mass", factor: 0.001 },
  lb: { name: "Pounds", kind: "mass", factor: 0.45359237 },
  oz: { name: "Ounces", kind: "mass", factor: 0.028349523125 },
  c: { name: "Celsius", kind: "temperature", factor: 1 },
  f: { name: "Fahrenheit", kind: "temperature", factor: 1 },
};

function written(value: number, unit: string): string {
  return unit === "c" || unit === "f" ? `${format(value)} °${unit.toUpperCase()}` : `${format(value)} ${unit}`;
}

export function convert(text: string): Conversion | null {
  const asked = /^(-?\d*\.?\d+)\s*([a-z]+)\s+(?:to|in)\s+([a-z]+)$/i.exec(text.trim());
  if (!asked) return null;
  const [amount, from, to] = [Number(asked[1]), asked[2].toLowerCase(), asked[3].toLowerCase()];
  const [source, target] = [UNITS[from], UNITS[to]];
  if (!source || !target || source.kind !== target.kind || from === to) return null;
  const answer =
    source.kind === "temperature"
      ? from === "c"
        ? (amount * 9) / 5 + 32
        : ((amount - 32) * 5) / 9
      : (amount * source.factor) / target.factor;
  return {
    asked: { type: "measure", text: written(amount, from), unit: source.name },
    answer: { type: "measure", text: written(answer, to), unit: target.name },
  };
}
