const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const FENCED = /^((`{3,}|~{3,})[^\n]*\n[\s\S]*?^\2[`~]*[ \t]*$)/m;
const COMMENT = /<!--[\s\S]*?-->/g;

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

function proseAsMarkdown(text: string): string {
  return text.replace(COMMENT, "").replace(/(\S)[ \t]*\n/g, "$1  \n");
}

export function asMarkdown(text: string): string {
  const parts = text.replace(/\r\n/g, "\n").split(FENCED);
  return parts
    .map((part, i) => (i % 3 === 0 ? proseAsMarkdown(part) : i % 3 === 1 ? part : ""))
    .join("")
    .trim();
}
