import { Action, ActionPanel, List, definePlugin, storage, useEffect, useState } from "@spotlight/api";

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

function SearchSnippets() {
  const [snippets] = useState(() => storage.get<Snippet[]>(KEY) ?? STARTERS);
  const [search, setSearch] = useState("");
  useEffect(() => {
    if (storage.get(KEY) === undefined) storage.set(KEY, STARTERS);
  }, []);

  return (
    <List onSearchTextChange={setSearch} isShowingDetail>
      {snippets
        .filter((snippet) => matches(snippet, search))
        .map((snippet) => (
          <List.Item
            key={snippet.id}
            id={snippet.id}
            title={snippet.name}
            detail={<List.Item.Detail markdown={asCode(snippet.text)} />}
            actions={
              <ActionPanel>
                <Action.Paste content={snippet.text} />
                <Action.CopyToClipboard content={snippet.text} />
              </ActionPanel>
            }
          />
        ))}
    </List>
  );
}

export default definePlugin({ commands: { "search-snippets": SearchSnippets } });
