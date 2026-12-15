const WEEKDAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

export type Day = string;

export function dayFromToday(days: number): Day {
  const at = new Date();
  at.setHours(12);
  at.setDate(at.getDate() + days);
  const two = (n: number) => String(n).padStart(2, "0");
  return `${at.getFullYear()}-${two(at.getMonth() + 1)}-${two(at.getDate())}`;
}

export function dayTitle(day: Day): string {
  if (day === dayFromToday(1)) return "Tomorrow";
  if (day === dayFromToday(-1)) return "Yesterday";
  const [year, month, date] = day.split("-").map(Number);
  const weekday = WEEKDAYS[new Date(year, month - 1, date).getDay()];
  const thisYear = year === new Date().getFullYear();
  return `${weekday} ${date} ${MONTHS[month - 1]}${thisYear ? "" : ` ${year}`}`;
}
