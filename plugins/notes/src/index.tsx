import {
  type Accessory,
  Action,
  ActionPanel,
  Detail,
  Form,
  type Icon,
  List,
  type Node,
  type Symbol,
  definePlugin,
  hud,
  pop,
  selectedText,
  setQuery,
  showToast,
  useState,
} from "@ilao/api";
import {
  ALL,
  ARCHIVE,
  type Note,
  added,
  allTags,
  changed,
  filtered,
  load,
  rewritten,
  save,
  tagFilter,
  without,
} from "./notes.ts";
import { asMarkdown, matches, previewOf, tagsOf, titleOf, wordsOf } from "./text.ts";
import { whenTitle } from "./when.ts";

type Update = (change: (notes: Note[]) => Note[]) => Note[];

const symbol = (name: Symbol): Icon => ({ type: "symbol", symbol: name });
const ctrl = (key: string) => ({ ctrl: true, shift: false, alt: false, key });
const ctrlShift = (key: string) => ({ ctrl: true, shift: true, alt: false, key });

function NoteForm({ note, text, onSave }: { note?: Note; text?: string; onSave: (text: string) => void }) {
  const [error, setError] = useState<string>();
  return (
    <Form
      title={note ? "Edit Note" : "New Note"}
      actions={
        <ActionPanel>
          <Action.SubmitForm
            title="Save Note"
            onSubmit={(values) => {
              const text = String(values.text).trimEnd();
              setError(text.trim() ? undefined : "Write something first");
              if (text.trim()) onSave(text);
            }}
          />
        </ActionPanel>
      }
    >
      <Form.TextArea
        id="text"
        title="Note"
        placeholder="The first line is the title. Add a #tag anywhere."
        defaultValue={note?.text ?? text}
        error={error}
      />
    </Form>
  );
}

function NoteActions({
  note,
  update,
  onChange,
  onGone,
  open,
  create,
}: {
  note: Note;
  update: Update;
  onChange?: (note: Note) => void;
  onGone?: () => void;
  open?: Node;
  create?: Node;
}) {
  const change = (how: (notes: Note[]) => Note[]) => {
    const now = update(how).find(({ id }) => id === note.id);
    if (now) onChange?.(now);
  };
  return (
    <>
      <ActionPanel.Section>
        {open}
        <Action.Push
          title="Edit Note"
          icon={symbol("pencil")}
          shortcut={ctrl("E")}
          target={
            <NoteForm
              note={note}
              onSave={(text) => {
                pop();
                change((all) => rewritten(all, note.id, text));
              }}
            />
          }
        />
        {create}
      </ActionPanel.Section>
      <ActionPanel.Section>
        <Action.CopyToClipboard title="Copy Note" content={note.text} shortcut={ctrlShift("C")} />
      </ActionPanel.Section>
      <ActionPanel.Section>
        {!note.archived && (
          <Action
            title={note.pinned ? "Unpin Note" : "Pin Note"}
            icon={symbol(note.pinned ? "pinOff" : "pin")}
            shortcut={ctrlShift("P")}
            onAction={() => {
              change((all) => changed(all, note.id, { pinned: !note.pinned }));
              showToast({ style: "done", title: note.pinned ? "Note unpinned" : "Note pinned" });
            }}
          />
        )}
        <Action
          title={note.archived ? "Take Out of Archive" : "Archive Note"}
          icon={symbol(note.archived ? "archiveRestore" : "archive")}
          shortcut={ctrlShift("A")}
          onAction={() => {
            update((all) => changed(all, note.id, { archived: !note.archived, pinned: false }));
            showToast({ style: "done", title: note.archived ? "Note taken out of the archive" : "Note archived" });
            onGone?.();
          }}
        />
      </ActionPanel.Section>
      <ActionPanel.Section>
        <Action
          title="Delete Note"
          style="destructive"
          icon={symbol("trash")}
          shortcut={ctrlShift("X")}
          confirm={{
            title: `Delete "${titleOf(note.text)}"?`,
            message: "It can't be brought back.",
            confirmTitle: "Delete",
          }}
          onAction={() => {
            update((all) => without(all, note.id));
            onGone?.();
          }}
        />
      </ActionPanel.Section>
    </>
  );
}

function Reading({ opened, update }: { opened: Note; update: Update }) {
  const [note, setNote] = useState(opened);
  const tags = tagsOf(note.text);
  return (
    <Detail
      title={titleOf(note.text)}
      markdown={asMarkdown(note.text)}
      metadata={[
        ...(tags.length > 0 ? [{ label: "Tags", text: tags.map((tag) => `#${tag}`).join(" ") }] : []),
        { label: "Changed", text: whenTitle(note.changed) },
      ]}
      actions={
        <ActionPanel>
          <NoteActions note={note} update={update} onChange={setNote} onGone={pop} />
        </ActionPanel>
      }
    />
  );
}

function accessories(note: Note): Accessory[] {
  const tags = tagsOf(note.text).map((tag): Accessory => ({ type: "tag", text: `#${tag}` }));
  return [...tags.slice(0, 3), { type: "text", text: whenTitle(note.changed) }];
}

function Notes() {
  const [notes, setNotes] = useState(load);
  const [search, setSearch] = useState("");
  const [filter, setFilter] = useState(ALL);
  const words = wordsOf(search);
  const update: Update = (change) => {
    const next = save(change(load()));
    setNotes(next);
    return next;
  };
  const newNote = (
    <Action.Push
      title="New Note"
      icon={symbol("plus")}
      shortcut={ctrl("N")}
      target={
        <NoteForm
          text={search.trim()}
          onSave={(text) => {
            pop();
            update((all) => added(all, text));
            setFilter(ALL);
            setQuery("");
            showToast({ style: "done", title: "Note saved" });
          }}
        />
      }
    />
  );
  const shown = filtered(notes, filter).filter((note) => matches(note.text, words));
  const row = (note: Note) => (
    <List.Item
      key={note.id}
      id={note.id}
      title={titleOf(note.text)}
      subtitle={previewOf(note.text, words)}
      accessories={accessories(note)}
      actions={
        <ActionPanel>
          <NoteActions
            note={note}
            update={update}
            open={
              <Action.Push title="Open Note" icon={symbol("note")} target={<Reading opened={note} update={update} />} />
            }
            create={newNote}
          />
        </ActionPanel>
      }
    />
  );
  const tags = allTags(notes);
  const nothing = filter === ARCHIVE ? "No archived notes" : "No notes";
  return (
    <List
      onSearchTextChange={setSearch}
      searchBarPlaceholder="Search notes…"
      searchBarAccessory={
        <List.Dropdown value={filter} onChange={setFilter}>
          <List.Dropdown.Item value={ALL} title="All Notes" />
          <List.Dropdown.Item value={ARCHIVE} title="Archive" />
          <List.Dropdown.Section title="Tags">
            {tags.map((tag) => (
              <List.Dropdown.Item key={tag} value={tagFilter(tag)} title={`#${tag}`} />
            ))}
          </List.Dropdown.Section>
        </List.Dropdown>
      }
    >
      <List.EmptyView
        title={words.length > 0 ? "No notes found" : nothing}
        description={words.length > 0 ? "Press Enter to start one with what you typed" : "Press Enter to write one"}
        actions={<ActionPanel>{newNote}</ActionPanel>}
      />
      <List.Section title="Pinned">{shown.filter((note) => note.pinned).map(row)}</List.Section>
      <List.Section title={filter === ARCHIVE ? "Archive" : "Notes"}>
        {shown.filter((note) => !note.pinned).map(row)}
      </List.Section>
    </List>
  );
}

function keep(text: string) {
  save(added(load(), text));
  hud("Note saved");
}

function NewNote() {
  return <NoteForm text={selectedText()} onSave={keep} />;
}

function saveAsNote(query: string) {
  const text = query.trim();
  if (text) keep(text);
}

export default definePlugin({ commands: { notes: Notes, "new-note": NewNote, "save-as-note": saveAsNote } });
