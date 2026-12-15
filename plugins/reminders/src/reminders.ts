import { storage } from "@ilao/api";
import { type Day, dayFromToday } from "./days.ts";

export type Priority = "low" | "medium" | "high";

export interface Reminder {
  id: string;
  title: string;
  created: number;
  due?: Day;
  priority?: Priority;
  doneAt?: number;
}

export type Details = Pick<Reminder, "title" | "due" | "priority">;

const KEY = "reminders";
const KEPT_WHEN_DONE = 30 * 24 * 60 * 60 * 1000;
const URGENCY: Record<Priority, number> = { high: 3, medium: 2, low: 1 };

export function load(): Reminder[] {
  const saved = storage.get<Reminder[]>(KEY) ?? [];
  const oldest = Date.now() - KEPT_WHEN_DONE;
  const kept = saved.filter(({ doneAt }) => doneAt === undefined || doneAt > oldest);
  return kept.length < saved.length ? save(kept) : saved;
}

export function save(reminders: Reminder[]): Reminder[] {
  storage.set(KEY, reminders);
  return reminders;
}

export function added(reminders: Reminder[], details: Details): Reminder[] {
  const id = `reminder-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}`;
  return [...reminders, { id, created: Date.now(), ...details }];
}

export function changed(reminders: Reminder[], id: string, change: Partial<Reminder>): Reminder[] {
  return reminders.map((reminder) => (reminder.id === id ? { ...reminder, ...change } : reminder));
}

function bySoonest(a: Reminder, b: Reminder): number {
  if (a.due !== b.due) return (a.due ?? "") < (b.due ?? "") ? -1 : 1;
  const urgency = (reminder: Reminder) => (reminder.priority ? URGENCY[reminder.priority] : 0);
  return urgency(b) - urgency(a) || a.created - b.created;
}

export function inSections(reminders: Reminder[]): { title: string; reminders: Reminder[] }[] {
  const today = dayFromToday(0);
  const open = reminders.filter((r) => r.doneAt === undefined).sort(bySoonest);
  const done = reminders.filter((r) => r.doneAt !== undefined).sort((a, b) => b.doneAt! - a.doneAt!);
  return [
    { title: "Overdue", reminders: open.filter((r) => r.due && r.due < today) },
    { title: "Today", reminders: open.filter((r) => r.due === today) },
    { title: "Upcoming", reminders: open.filter((r) => r.due && r.due > today) },
    { title: "No Date", reminders: open.filter((r) => !r.due) },
    { title: "Done", reminders: done },
  ];
}
