import {
  Action,
  ActionPanel,
  Form,
  List,
  copy,
  definePlugin,
  open,
  pop,
  setQuery,
  storage,
  useState,
  type ResultSpec,
} from "@spotlight/api";

interface Bang {
  bang: string;
  name: string;
  home: string;
  search: string;
}

const BANGS: Bang[] = [
  { bang: "g", name: "Google", home: "https://www.google.com", search: "https://www.google.com/search?q={query}" },
  { bang: "ddg", name: "DuckDuckGo", home: "https://duckduckgo.com", search: "https://duckduckgo.com/?q={query}" },
  {
    bang: "yt",
    name: "YouTube",
    home: "https://www.youtube.com",
    search: "https://www.youtube.com/results?search_query={query}",
  },
  { bang: "gh", name: "GitHub", home: "https://github.com", search: "https://github.com/search?q={query}" },
  {
    bang: "w",
    name: "Wikipedia",
    home: "https://en.wikipedia.org",
    search: "https://en.wikipedia.org/wiki/Special:Search?search={query}",
  },
  { bang: "r", name: "Reddit", home: "https://www.reddit.com", search: "https://www.reddit.com/search/?q={query}" },
  { bang: "a", name: "Amazon", home: "https://www.amazon.com", search: "https://www.amazon.com/s?k={query}" },
  {
    bang: "maps",
    name: "Google Maps",
    home: "https://www.google.com/maps",
    search: "https://www.google.com/maps/search/{query}",
  },
  { bang: "imdb", name: "IMDb", home: "https://www.imdb.com", search: "https://www.imdb.com/find/?q={query}" },
  { bang: "npm", name: "npm", home: "https://www.npmjs.com", search: "https://www.npmjs.com/search?q={query}" },
];

// The user's own Bangs. One with the same Bang as a built-in one takes its place.
interface CustomBang {
  bang: string;
  name: string;
  search: string;
}

const CUSTOM = "custom-bangs";

function customBangs(): CustomBang[] {
  return storage.get<CustomBang[]>(CUSTOM) ?? [];
}

// A custom Bang with nothing after it opens its site's front page.
function siteOf(search: string): string {
  return /^[a-z][a-z0-9+.-]*:\/\/[^/?#]+/i.exec(search)?.[0] ?? search.replace("{query}", "");
}

function allBangs(): Bang[] {
  const custom = customBangs().map((c) => ({ ...c, home: siteOf(c.search) }));
  return [...custom, ...BANGS.filter((b) => !custom.some((c) => c.bang === b.bang))];
}

const GLOBE = { type: "symbol", symbol: "globe" } as const;

const SUGGESTION = "suggest:";

function url(bang: Bang, query: string): string {
  return query ? bang.search.replace("{query}", encodeURIComponent(query)) : bang.home;
}

function suggestions(typed: string): ResultSpec[] {
  return allBangs().filter((b) => b.bang.startsWith(typed)).map((b) => ({
    id: SUGGESTION + b.bang,
    title: b.name,
    subtitle: `!${b.bang}`,
    icon: GLOBE,
    ranking: "fromQuery",
    actions: [{ id: "use", title: "Use Bang" }],
    completion: `!${b.bang} `,
  }));
}

const GOOGLE = BANGS.find((b) => b.bang === "g")!;

function search(typed: string, query: string): ResultSpec[] {
  const bang = allBangs().find((b) => b.bang === typed.toLowerCase());
  if (!bang) return [{ id: "unknown", title: `No Bang !${typed}`, ranking: "fromQuery" }];
  const target = url(bang, query);
  return [
    {
      id: target,
      title: query ? `Search ${bang.name} for ${query}` : `Open ${bang.name}`,
      subtitle: target,
      icon: GLOBE,
      ranking: "fromQuery",
      actions: [
        { id: "open", title: "Open" },
        { id: "copy-url", title: "Copy URL" },
      ],
    },
  ];
}

const NEW = { ctrl: true, shift: false, alt: false, key: "N" };
const REMOVE = { ctrl: true, shift: true, alt: false, key: "X" };

// Adds a Bang of the user's own, or edits the one given, then goes back to the list.
function BangForm({ editing, onSave }: { editing?: CustomBang; onSave: (bang: CustomBang) => void }) {
  const [errors, setErrors] = useState<Partial<Record<keyof CustomBang, string>>>({});
  return (
    <Form
      title={editing ? "Edit Bang" : "Add Bang"}
      actions={
        <ActionPanel>
          <Action.SubmitForm
            title={editing ? "Save Bang" : "Add Bang"}
            onSubmit={(values) => {
              const bang = String(values.keyword).trim().replace(/^!/, "").toLowerCase();
              const name = String(values.name).trim();
              const search = String(values.url).trim();
              const takenBy = customBangs().find((c) => c.bang === bang && c.bang !== editing?.bang);
              const found = {
                bang: !bang
                  ? "Enter the word to type after !"
                  : /\s/.test(bang)
                    ? "Use one word, without spaces"
                    : takenBy
                      ? `!${bang} is already ${takenBy.name}`
                      : undefined,
                name: name ? undefined : "Enter a name",
                search: search.includes("{query}") ? undefined : "Put {query} where the search text goes",
              };
              setErrors(found);
              if (found.bang || found.name || found.search) return;
              onSave({ bang, name, search });
              pop();
            }}
          />
        </ActionPanel>
      }
    >
      <Form.TextField id="keyword" title="Bang" placeholder="wiki" defaultValue={editing?.bang} error={errors.bang} />
      <Form.TextField id="name" title="Name" placeholder="My Wiki" defaultValue={editing?.name} error={errors.name} />
      <Form.TextField
        id="url"
        title="URL"
        placeholder="https://wiki.example/search?q={query}"
        defaultValue={editing?.search}
        error={errors.search}
      />
    </Form>
  );
}

// Every Bang, the user's own first. Only those can be edited or removed. Add Bang comes third
// on each, since the first two Actions are Enter's and Ctrl+Enter's and take no shortcut.
function ManageBangs() {
  const [custom, setCustom] = useState(customBangs);
  const save = (next: CustomBang[]) => {
    storage.set(CUSTOM, next);
    setCustom(next);
  };
  const saveOne = (editing: CustomBang | undefined) => (bang: CustomBang) =>
    save(editing ? custom.map((c) => (c.bang === editing.bang ? bang : c)) : [...custom, bang]);
  const add = <Action.Push title="Add Bang" shortcut={NEW} target={<BangForm onSave={saveOne(undefined)} />} />;
  const builtIn = BANGS.filter((b) => !custom.some((c) => c.bang === b.bang));

  return (
    <List>
      {custom.map((bang) => (
        <List.Item
          key={`custom:${bang.bang}`}
          title={bang.name}
          subtitle={`!${bang.bang}`}
          icon={GLOBE}
          actions={
            <ActionPanel>
              <Action.Push title="Edit Bang" target={<BangForm editing={bang} onSave={saveOne(bang)} />} />
              <Action title="Copy URL" onAction={() => copy(bang.search)} />
              {add}
              <Action
                title="Remove Bang"
                shortcut={REMOVE}
                confirm={{ title: `Remove !${bang.bang}?`, confirmTitle: "Remove" }}
                onAction={() => save(custom.filter((c) => c.bang !== bang.bang))}
              />
            </ActionPanel>
          }
        />
      ))}
      {builtIn.map((bang) => (
        <List.Item
          key={`built-in:${bang.bang}`}
          title={bang.name}
          subtitle={`!${bang.bang}`}
          icon={GLOBE}
          actions={
            <ActionPanel>
              <Action title="Open Site" onAction={() => open(bang.home)} />
              <Action title="Copy URL" onAction={() => copy(bang.search)} />
              {add}
            </ActionPanel>
          }
        />
      ))}
    </List>
  );
}

export default definePlugin({
  rootSearch(text) {
    const [, typed = "", space, query = ""] = /^!(\S*)(\s?)(.*)$/s.exec(text) ?? [];
    return space ? search(typed, query.trim()) : suggestions(typed.toLowerCase());
  },

  runAction(resultId, actionId) {
    if (resultId.startsWith(SUGGESTION)) setQuery(`!${resultId.slice(SUGGESTION.length)} `);
    else if (actionId === "open") open(resultId);
    else if (actionId === "copy-url") copy(resultId);
  },

  commands: {
    "search-google": (query) => open(url(GOOGLE, query)),
    "manage-bangs": ManageBangs,
  },
});
