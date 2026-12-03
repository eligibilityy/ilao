import { copy, definePlugin, open, setQuery, type ResultSpec } from "@spotlight/api";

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

const GLOBE = { type: "symbol", symbol: "globe" } as const;

const SUGGESTION = "suggest:";

function url(bang: Bang, query: string): string {
  return query ? bang.search.replace("{query}", encodeURIComponent(query)) : bang.home;
}

function suggestions(typed: string): ResultSpec[] {
  return BANGS.filter((b) => b.bang.startsWith(typed)).map((b) => ({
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
  const bang = BANGS.find((b) => b.bang === typed.toLowerCase());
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
  },
});
