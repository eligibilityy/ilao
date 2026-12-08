import { Action, ActionPanel, Detail, List, copy, definePlugin, fetch, open, push, useState } from "@spotlight/api";

interface Entry {
  word: string;
  phonetic?: string;
  meanings: { partOfSpeech: string; definitions: { definition: string; example?: string }[] }[];
}

function Define() {
  const [word, setWord] = useState("");
  const typed = word.trim();
  return (
    <List onSearchTextChange={setWord}>
      {typed ? (
        <List.Item
          id="define"
          title={`Define "${typed}"`}
          icon={{ type: "symbol", symbol: "book" }}
          actions={
            <ActionPanel>
              <Action title="Define" icon={{ type: "symbol", symbol: "book" }} onAction={() => lookUp(typed)} />
            </ActionPanel>
          }
        />
      ) : (
        <List.Item id="hint" title="Type a word to define" />
      )}
    </List>
  );
}

async function lookUp(word: string) {
  const response = await fetch(`https://api.dictionaryapi.dev/api/v2/entries/en/${encodeURIComponent(word)}`);
  if (!response.ok && response.status !== 404) throw new Error(`the dictionary answered ${response.status}`);
  const entries = response.ok ? await response.json<Entry[]>() : [];
  push(<Definition word={word} entries={entries} />);
}

function Definition({ word, entries }: { word: string; entries: Entry[] }) {
  const first = entries[0]?.meanings[0]?.definitions[0]?.definition;
  const markdown = entries.length > 0 ? entries.map(described).join("\n\n") : `No definition for "${word}".`;
  return (
    <Detail
      title={word}
      markdown={markdown}
      actions={
        <ActionPanel>
          {first && (
            <Action
              title="Copy First Definition"
              icon={{ type: "symbol", symbol: "copy" }}
              onAction={() => copy(first)}
            />
          )}
          <Action
            title="Open in Wiktionary"
            icon={{ type: "symbol", symbol: "globe" }}
            onAction={() => open(`https://en.wiktionary.org/wiki/${encodeURIComponent(word)}`)}
          />
        </ActionPanel>
      }
    />
  );
}

function described(entry: Entry): string {
  const heading = entry.phonetic ? `# ${entry.word}\n\n*${entry.phonetic}*` : `# ${entry.word}`;
  const meanings = entry.meanings.map(({ partOfSpeech, definitions }) => {
    const numbered = definitions.map(({ definition, example }, i) =>
      example ? `${i + 1}. ${definition}\n\n   > ${example}` : `${i + 1}. ${definition}`,
    );
    return `## ${partOfSpeech}\n\n${numbered.join("\n")}`;
  });
  return [heading, ...meanings].join("\n\n");
}

export default definePlugin({ commands: { define: Define } });
