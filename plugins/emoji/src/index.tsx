import { Action, ActionPanel, Grid, copy, definePlugin, paste, storage, useState } from "@spotlight/api";
import data from "./emoji.json";

interface Emoji {
  emoji: string;
  name: string;
  nameWords: string[];
  tagWords: string[];
}

function wordsOf(text: string): string[] {
  return text.toLowerCase().split(/[\s:,.-]+/).filter(Boolean);
}

const ALL: Emoji[] = (data as [string, string, string][]).map(([emoji, name, tags]) => ({
  emoji,
  name,
  nameWords: wordsOf(name),
  tagWords: wordsOf(tags),
}));

const SHOWN_AT_MOST = 240;
const RECENT_AT_MOST = 24;
const RECENT_KEY = "recent";

function search(query: string): Emoji[] {
  const typed = wordsOf(query);
  if (typed.length === 0) {
    const recent = storage.get<string[]>(RECENT_KEY) ?? [];
    const used = recent.map((e) => ALL.find((x) => x.emoji === e)).filter((e): e is Emoji => e !== undefined);
    return [...used, ...ALL.filter((e) => !recent.includes(e.emoji))].slice(0, SHOWN_AT_MOST);
  }
  const found = (e: Emoji) =>
    typed.every((t) => e.nameWords.some((w) => w.startsWith(t)) || e.tagWords.some((w) => w.startsWith(t)));
  const exact = typed.join(" ");
  const matches = ALL.filter(found);
  const named = matches.filter((e) => e.nameWords.join(" ") === exact);
  return [...named, ...matches.filter((e) => !named.includes(e))].slice(0, SHOWN_AT_MOST);
}

function used(emoji: string) {
  const recent = storage.get<string[]>(RECENT_KEY) ?? [];
  storage.set(RECENT_KEY, [emoji, ...recent.filter((e) => e !== emoji)].slice(0, RECENT_AT_MOST));
}

function SearchEmoji() {
  const [query, setQuery] = useState("");
  return (
    <Grid columns={8} onSearchTextChange={setQuery}>
      {search(query).map((e) => (
        <Grid.Item
          key={e.emoji}
          title={e.name}
          content={{ type: "emoji", emoji: e.emoji }}
          actions={
            <ActionPanel>
              <Action
                title="Paste Emoji"
                icon={{ type: "symbol", symbol: "clipboardPaste" }}
                onAction={() => {
                  used(e.emoji);
                  paste(e.emoji);
                }}
              />
              <Action
                title="Copy Emoji"
                icon={{ type: "symbol", symbol: "copy" }}
                onAction={() => {
                  used(e.emoji);
                  copy(e.emoji);
                }}
              />
            </ActionPanel>
          }
        />
      ))}
    </Grid>
  );
}

export default definePlugin({ commands: { "search-emoji": SearchEmoji } });
