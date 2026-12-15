const FENCE = /^\s*(`{3,}(?=[^`]*$)|~{3,})/;
const INLINE_CODE = /(`+)[^`]+\1/g;
const MARKER = /^\s*(?:#{1,6}\s+|>\s*|[-*+]\s+(?:\[[ xX]\]\s+)?|\d+[.)]\s+)/;
const TAG = /(?<![\p{L}\p{M}\p{N}_/&#]|\]\()#([\p{L}\p{M}\p{N}_-]*\p{L}[\p{L}\p{M}\p{N}_-]*)/gu;

interface Line {
  text: string;
  code: boolean;
}

function linesOf(text: string): Line[] {
  let fence: string | undefined;
  return text.split(/\r?\n/).map((line) => {
    const marks = FENCE.exec(line)?.[1];
    const wasOpen = fence !== undefined;
    if (!fence) fence = marks;
    else if (marks?.startsWith(fence) && line.trim() === marks) fence = undefined;
    return { text: line, code: wasOpen || fence !== undefined };
  });
}

function* readable(text: string): Generator<string> {
  for (const line of text.split("\n")) {
    const shown = FENCE.test(line) ? "" : line.replace(MARKER, "").trim();
    if (shown) yield shown;
  }
}

function firstOf(lines: Iterable<string>): string | undefined {
  for (const line of lines) return line;
}

export function titleOf(text: string): string {
  return firstOf(readable(text)) ?? "Untitled";
}

export function previewOf(text: string, words: string[]): string {
  const lines = readable(text);
  const title = (lines.next().value ?? "").toLowerCase();
  const next: string = lines.next().value ?? "";
  const missing = words.filter((word) => !title.includes(word));
  const has = (line: string) => missing.some((word) => line.toLowerCase().includes(word));
  if (missing.length === 0 || has(next)) return next;
  for (const line of lines) if (has(line)) return line;
  return next;
}

export function tagsOf(text: string): string[] {
  if (!text.includes("#")) return [];
  const prose = linesOf(text).filter((line) => !line.code && line.text.includes("#"));
  const tags = prose.flatMap((line) => [...line.text.replace(INLINE_CODE, " ").matchAll(TAG)].map((match) => match[1].toLowerCase()));
  return [...new Set(tags)];
}

export function wordsOf(search: string): string[] {
  return search.toLowerCase().split(/\s+/).filter(Boolean);
}

export function matches(text: string, words: string[]): boolean {
  const lower = text.toLowerCase();
  return words.every((word) => lower.includes(word));
}

export function asMarkdown(text: string): string {
  const lines = linesOf(text);
  const first = lines.findIndex((line) => line.text.trim());
  return lines
    .map(({ text: line, code }, i) => {
      if (code || !line.trim()) return line;
      const plain = !MARKER.test(line) && !line.includes("|") && !/^\s{4}/.test(line);
      return `${i === first && plain ? "# " : ""}${line}  `;
    })
    .join("\n");
}
