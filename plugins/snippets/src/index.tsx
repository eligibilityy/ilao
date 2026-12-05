import { Action, ActionPanel, Form, List, definePlugin, pop, storage, useEffect, useState } from "@spotlight/api";

interface Snippet {
  id: string;
  name: string;
  text: string;
}

const KEY = "snippets";

const STARTERS: Snippet[] = [
  { id: "thank-you", name: "Thank you", text: "Thank you so much, I really appreciate it!" },
  {
    id: "meeting-follow-up",
    name: "Meeting follow-up",
    text: "Hi, thanks for your time today. Here is a quick summary of what we agreed:",
  },
  { id: "shrug", name: "Shrug", text: "¯\\_(ツ)_/¯" },
];

function matches(snippet: Snippet, search: string): boolean {
  const words = search.toLowerCase().split(/\s+/).filter(Boolean);
  const haystack = `${snippet.name}\n${snippet.text}`.toLowerCase();
  return words.every((word) => haystack.includes(word));
}

// A fence longer than any run of backticks in the text, so the text shows exactly as written.
function asCode(text: string): string {
  const longest = Math.max(2, ...(text.match(/`+/g) ?? []).map((run) => run.length));
  const fence = "`".repeat(longest + 1);
  return `${fence}\n${text}\n${fence}`;
}

function newId(): string {
  return `snippet-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}`;
}

// Creates a Snippet, or edits the one given, then goes back to the list.
function SnippetForm({
  snippet,
  name,
  onSave,
}: {
  snippet?: Snippet;
  /** A name to start a new Snippet with. */
  name?: string;
  onSave: (snippet: Snippet) => void;
}) {
  const [nameError, setNameError] = useState<string>();
  const [textError, setTextError] = useState<string>();
  return (
    <Form
      title={snippet ? "Edit Snippet" : "Create Snippet"}
      actions={
        <ActionPanel>
          <Action.SubmitForm
            title={snippet ? "Save Snippet" : "Create Snippet"}
            onSubmit={(values) => {
              const name = String(values.name).trim();
              const text = String(values.text);
              setNameError(name ? undefined : "Enter a name");
              setTextError(text ? undefined : "Enter the text to paste");
              if (!name || !text) return;
              onSave({ id: snippet?.id ?? newId(), name, text });
              pop();
            }}
          />
        </ActionPanel>
      }
    >
      <Form.TextField
        id="name"
        title="Name"
        placeholder="Thank you"
        defaultValue={snippet?.name ?? name}
        error={nameError}
      />
      <Form.TextArea id="text" title="Text" defaultValue={snippet?.text} error={textError} />
    </Form>
  );
}

function SearchSnippets() {
  const [snippets, setSnippets] = useState(() => storage.get<Snippet[]>(KEY) ?? STARTERS);
  const [search, setSearch] = useState("");
  useEffect(() => {
    if (storage.get(KEY) === undefined) storage.set(KEY, STARTERS);
  }, []);
  const save = (next: Snippet[]) => {
    storage.set(KEY, next);
    setSnippets(next);
  };
  const saveOne = (snippet: Snippet) =>
    save(
      snippets.some((s) => s.id === snippet.id)
        ? snippets.map((s) => (s.id === snippet.id ? snippet : s))
        : [...snippets, snippet],
    );
  const shown = snippets.filter((snippet) => matches(snippet, search));

  return (
    <List onSearchTextChange={setSearch} isShowingDetail>
      {shown.length === 0 && (
        // With nothing to show, there's no Snippet to press Ctrl+N on, so the search starts one.
        <List.Item
          id="create"
          title="Create Snippet"
          actions={
            <ActionPanel>
              <Action.Push title="Create Snippet" target={<SnippetForm name={search.trim()} onSave={saveOne} />} />
            </ActionPanel>
          }
        />
      )}
      {shown.map((snippet) => (
          <List.Item
            key={snippet.id}
            id={snippet.id}
            title={snippet.name}
            detail={<List.Item.Detail markdown={asCode(snippet.text)} />}
            actions={
              <ActionPanel>
                <Action.Paste content={snippet.text} />
                <Action.CopyToClipboard content={snippet.text} />
                <Action.Push
                  title="Create Snippet"
                  shortcut={{ ctrl: true, shift: false, alt: false, key: "N" }}
                  target={<SnippetForm onSave={saveOne} />}
                />
                <Action.Push
                  title="Edit Snippet"
                  shortcut={{ ctrl: true, shift: false, alt: false, key: "E" }}
                  target={<SnippetForm snippet={snippet} onSave={saveOne} />}
                />
                <Action
                  title="Delete Snippet"
                  shortcut={{ ctrl: true, shift: true, alt: false, key: "X" }}
                  confirm={{ title: `Delete "${snippet.name}"?`, confirmTitle: "Delete" }}
                  onAction={() => save(snippets.filter((s) => s.id !== snippet.id))}
                />
              </ActionPanel>
            }
          />
        ))}
    </List>
  );
}

export default definePlugin({ commands: { "search-snippets": SearchSnippets } });
