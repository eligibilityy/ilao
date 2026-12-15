import { storage } from "@ilao/api";
import { tagsOf } from "./text.ts";

export interface Note {
  id: string;
  text: string;
  changed: number;
  pinned?: boolean;
  archived?: boolean;
}

const KEY = "notes";

export function load(): Note[] {
  return storage.get<Note[]>(KEY) ?? [];
}

export function save(notes: Note[]): Note[] {
  storage.set(KEY, notes);
  return notes;
}

export function added(notes: Note[], text: string): Note[] {
  const id = `note-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}`;
  return [...notes, { id, text, changed: Date.now() }];
}

export function without(notes: Note[], id: string): Note[] {
  return notes.filter((note) => note.id !== id);
}

export function changed(notes: Note[], id: string, change: Partial<Note>): Note[] {
  return notes.map((note) => (note.id === id ? { ...note, ...change } : note));
}

export function rewritten(notes: Note[], id: string, text: string): Note[] {
  const same = notes.some((note) => note.id === id && note.text === text);
  return same ? notes : changed(notes, id, { text, changed: Date.now() });
}

export const ALL = "all";
export const ARCHIVE = "archive";

export function tagFilter(tag: string): string {
  return `#${tag}`;
}

export function filtered(notes: Note[], filter: string): Note[] {
  const kept = notes.filter((note) => Boolean(note.archived) === (filter === ARCHIVE));
  const tagged = filter.startsWith("#") ? kept.filter((note) => tagsOf(note.text).includes(filter.slice(1))) : kept;
  return tagged.sort((a, b) => b.changed - a.changed);
}

export function allTags(notes: Note[]): string[] {
  const tags = notes.filter((note) => !note.archived).flatMap((note) => tagsOf(note.text));
  return [...new Set(tags)].sort();
}
