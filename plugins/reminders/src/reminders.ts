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

export function loadUnexpired(): Reminder[] {
  const saved = storage.get<Reminder[]>(KEY) ?? [];
  const oldest = Date.now() - KEPT_WHEN_DONE;
  return saved.filter(({ doneAt }) => doneAt === undefined || doneAt > oldest);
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

export function isDone(reminder: Reminder): boolean {
  return reminder.doneAt !== undefined;
}

function bySoonest(a: Reminder, b: Reminder): number {
  if (a.due !== b.due) return (a.due ?? "") < (b.due ?? "") ? -1 : 1;
  const urgency = (reminder: Reminder) => (reminder.priority ? URGENCY[reminder.priority] : 0);
  return urgency(b) - urgency(a) || a.created - b.created;
}

export interface Section {
  title: string;
  reminders: Reminder[];
}

export function inSections(reminders: Reminder[]): { open: Section[]; done: Section } {
  const today = dayFromToday(0);
  const open = reminders.filter((r) => !isDone(r)).sort(bySoonest);
  const done = reminders.filter(isDone).sort((a, b) => b.doneAt! - a.doneAt!);
  return {
    open: [
      { title: "Overdue", reminders: open.filter((r) => r.due && r.due < today) },
      { title: "Today", reminders: open.filter((r) => r.due === today) },
      { title: "Upcoming", reminders: open.filter((r) => r.due && r.due > today) },
      { title: "No Date", reminders: open.filter((r) => !r.due) },
    ],
    done: { title: "Done", reminders: done },
  };
}
