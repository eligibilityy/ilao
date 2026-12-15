const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

function daysAgo(days: number): string {
  const at = new Date();
  at.setHours(12);
  at.setDate(at.getDate() - days);
  return at.toDateString();
}

export function whenTitle(time: number): string {
  const at = new Date(time);
  if (at.toDateString() === daysAgo(0)) return "Today";
  if (at.toDateString() === daysAgo(1)) return "Yesterday";
  const thisYear = at.getFullYear() === new Date().getFullYear();
  return `${at.getDate()} ${MONTHS[at.getMonth()]}${thisYear ? "" : ` ${at.getFullYear()}`}`;
}
