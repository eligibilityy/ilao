const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const FENCED =
  /^[ \t>]*(?:(?:[-*+]|\d+[.)])[ \t]+)?(?<fence>`{3,}|~{3,})[^`\n]*\n(?:[\s\S]*?^[ \t>]*\k<fence>[`~]*[ \t]*$|[\s\S]*)/;
const INLINE_CODE = /(?<!`)(?<ticks>`+)(?!`)(?:(?!\n[ \t]*\n)[\s\S])*?(?<!`)\k<ticks>(?!`)/;
const COMMENT = /<!--[\s\S]*?-->/;
const LINE_END = /(?<=\S)[ \t]*\n/;
const PARTS = new RegExp([FENCED, INLINE_CODE, COMMENT, LINE_END].map(({ source }) => source).join("|"), "gm");

function dayOf(time: number): number {
  return new Date(time).setHours(12, 0, 0, 0);
}

export function whenTitle(time: number): string {
  const days = Math.round((dayOf(Date.now()) - dayOf(time)) / 86_400_000);
  if (days <= 0) return "Today";
  if (days === 1) return "Yesterday";
  const at = new Date(time);
  const thisYear = at.getFullYear() === new Date().getFullYear();
  return `${at.getDate()} ${MONTHS[at.getMonth()]}${thisYear ? "" : ` ${at.getFullYear()}`}`;
}

export function wordsOf(search: string): string[] {
  return search.toLowerCase().split(/\s+/).filter(Boolean);
}

export function matches(text: string, words: string[]): boolean {
  const lower = text.toLowerCase();
  return words.every((word) => lower.includes(word));
}

export function escaped(text: string): string {
  return text.replace(/[\\`*_[\]<>~#&|]/g, "\\$&");
}

export function asMarkdown(text: string): string {
  const shown = text.replace(/\r\n/g, "\n").replace(PARTS, (part) => {
    if (part.startsWith("<!--")) return "";
    return part.trim() ? part : "  \n";
  });
  return shown.trim();
}
