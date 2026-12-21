import type { ActionRow } from "../../../app/src/bindings/ActionRow";
import type { Arguments } from "../../../app/src/bindings/Arguments";
import type { Icon } from "../../../app/src/bindings/Icon";
import type { Input } from "../../../app/src/bindings/Input";
import type { Key } from "../../../app/src/bindings/Key";
import type { ResultRow } from "../../../app/src/bindings/ResultRow";
import type { ScreenModel } from "../../../app/src/bindings/ScreenModel";
import type { Section } from "../../../app/src/bindings/Section";
import type { Shortcut } from "../../../app/src/bindings/Shortcut";
import type { Symbol } from "../../../app/src/bindings/Symbol";
import type { Target } from "../../../app/src/bindings/Target";
import type { Toast } from "../../../app/src/bindings/Toast";
import type { View } from "../../../app/src/bindings/View";
import light from "../../../crates/ilao-core/themes/light.json";
import { calculate, convert } from "./calculate";
import { emit } from "./tauri-event";

type Item = {
  row: ResultRow;
  plugin?: string;
  verb: string;
  done: Toast;
  asks?: { id: string; title: string }[];
  opens?: () => Page;
  run?: () => void;
};
type Typed = { row: string; values: Record<string, string>; focused: number | null; refused: boolean };
type Listing = { items: Item[]; sections: Section[] };
type Page = { title: string | null; columns?: number; list: (query: string) => Listing };
type Panel = { filter: string; selected: number };

function keys(key: string, mods: Partial<Shortcut> = {}): Shortcut {
  return { ctrl: false, shift: false, alt: false, key, ...mods };
}

const ENTER = keys("Enter");
const ACTIONS = keys("K", { ctrl: true });

const symbol = (name: Symbol, color?: string): Icon =>
  color ? { type: "symbol", symbol: name, color } : { type: "symbol", symbol: name };
const letter = (title: string, color: string): Icon => ({ type: "letter", letter: title[0], color });
const done = (title: string, message = ""): Toast => ({ title, message, kind: "done" });

function row(id: string, title: string, icon: Icon | null, extra: Partial<ResultRow> = {}): ResultRow {
  return {
    id,
    title,
    subtitle: "",
    icon,
    done: false,
    answer: false,
    conversion: null,
    keyword: null,
    accessories: [],
    source: null,
    ...extra,
  };
}

function grouped(groups: [string, Item[]][]): Listing {
  const items: Item[] = [];
  const sections: Section[] = [];
  for (const [title, members] of groups) {
    if (members.length === 0) continue;
    sections.push({ title, start: items.length });
    items.push(...members.map((m) => ({ ...m, row: { ...m.row, id: `${title}:${m.row.id}` } })));
  }
  return { items, sections };
}

function matches(item: Item, query: string): number {
  const q = query.toLowerCase();
  const title = item.row.title.toLowerCase();
  if (item.row.keyword === q) return 4;
  if (title.startsWith(q)) return 3;
  if (item.row.keyword?.startsWith(q) || title.split(/\s+/).some((w) => w.startsWith(q))) return 2;
  if (item.plugin && namedAfterPlugin(q, item.plugin.toLowerCase(), title)) return 1.5;
  return title.includes(q) ? 1 : 0;
}

function namedAfterPlugin(query: string, plugin: string, title: string): boolean {
  const words = query.split(/\s+/).filter(Boolean);
  const startsIn = (text: string, word: string) => text.split(/\s+/).some((w) => w.startsWith(word));
  const ofPlugin = (word: string) => word.length >= 3 && startsIn(plugin, word);
  return words.some(ofPlugin) && words.every((word) => ofPlugin(word) || startsIn(title, word));
}

function search(items: Item[], query: string): Item[] {
  return items
    .map((item, order) => ({ item, order, score: matches(item, query) }))
    .filter((m) => m.score > 0)
    .sort((a, b) => b.score - a.score || a.order - b.order)
    .map((m) => m.item);
}

const EMOJI: [string, string][] = [
  ["😀", "grinning face"],
  ["😄", "smile"],
  ["😂", "tears of joy"],
  ["🥹", "holding back tears"],
  ["😊", "blush"],
  ["😍", "heart eyes"],
  ["🤔", "thinking"],
  ["😎", "sunglasses"],
  ["🥳", "party"],
  ["😴", "sleeping"],
  ["🤯", "mind blown"],
  ["😭", "crying"],
  ["👍", "thumbs up"],
  ["👋", "wave"],
  ["🙏", "thanks pray"],
  ["👏", "clap"],
  ["💪", "strong"],
  ["✌️", "peace victory"],
  ["🤝", "handshake"],
  ["👀", "eyes"],
  ["❤️", "red heart"],
  ["🧡", "orange heart"],
  ["✨", "sparkles"],
  ["🔥", "fire"],
  ["⭐", "star"],
  ["🎉", "tada party"],
  ["✅", "check done"],
  ["❌", "cross"],
  ["☕", "coffee"],
  ["🍵", "tea"],
  ["🍕", "pizza"],
  ["🍩", "doughnut"],
  ["🚀", "rocket"],
  ["💡", "idea bulb"],
  ["📌", "pin"],
  ["📎", "paperclip"],
  ["🐱", "cat"],
  ["🐶", "dog"],
  ["🌱", "seedling plant"],
  ["🌙", "moon night"],
];

function emojiPage(): Page {
  const all: Item[] = EMOJI.map(([emoji, name]) => ({
    row: row(`emoji:${name}`, name, { type: "emoji", emoji }),
    verb: "Paste",
    done: done(`Pasted ${emoji}`),
  }));
  return {
    title: "Search Emoji",
    columns: 8,
    list: (query) => ({
      items: query ? all.filter((i) => i.row.title.includes(query.toLowerCase())) : all,
      sections: [],
    }),
  };
}

const PICKED_COLORS = [
  "#E07F44",
  "#0091FF",
  "#30A46C",
  "#8E4EC6",
  "#F5A524",
  "#E5484D",
  "#12A594",
  "#D6409F",
  "#1B1B1F",
];

function pickedColorsPage(): Page {
  const all: Item[] = PICKED_COLORS.map((color) => ({
    row: row(`color:${color}`, color, { type: "color", color }),
    verb: "Copy to Clipboard",
    done: done(`Copied ${color}`),
  }));
  return { title: "Picked Colors", columns: 5, list: (query) => ({ items: search(all, query), sections: [] }) };
}

function textPage(title: string, verb: string, entries: [string, string, Symbol][]): Page {
  const all: Item[] = entries.map(([text, note, icon]) => ({
    row: row(`${title}:${text}`, text, symbol(icon), { accessories: [{ type: "text", text: note }] }),
    verb,
    done: done(verb === "Paste" ? "Pasted" : "Copied", text),
  }));
  return { title, list: (query) => ({ items: query ? search(all, query) : all, sections: [] }) };
}

const clipboardPage = () =>
  textPage("Clipboard History", "Paste", [
    ["Meeting moved to 3:30, same room", "Just now", "text"],
    ["https://github.com/ilao", "2 min ago", "link"],
    ["#e07f44", "8 min ago", "palette"],
    ['git commit -m "first try"', "15 min ago", "text"],
    ["42 Wallaby Way, Sydney", "1 hour ago", "text"],
    ["Thanks so much, talk soon!", "Yesterday", "text"],
  ]);

const snippetsPage = () =>
  textPage("Search Snippets", "Paste", [
    ["Email signature", "sig", "pencil"],
    ["Home address", "addr", "pencil"],
    ["Meeting link", "meet", "link"],
    ["Bug report template", "bug", "list"],
  ]);

let timers: { label: string; until: number }[] = [];

function command(
  id: string,
  title: string,
  icon: Icon,
  source: string,
  then: Partial<Item> = {},
  keyword: string | null = null,
): Item {
  return {
    row: row(id, title, icon, { source, keyword }),
    plugin: source,
    verb: then.opens ? "Open Command" : "Run Command",
    done: then.done ?? done(title),
    ...then,
  };
}

function volumeSet(text: string): Toast {
  const level = text.trim().match(/^(-?\d+(?:\.\d+)?)\s*%?$/)?.[1];
  if (level === undefined) return { title: "Type a volume from 0 to 100", message: "", kind: "problem" };
  return done(`Volume ${Math.round(Math.min(Math.max(Number(level), 0), 100))}%`);
}

function app(title: string, color: string): Item {
  return {
    row: row(`app:${title}`, title, letter(title, color), { source: "App" }),
    verb: "Open",
    done: done(`Opened ${title}`),
  };
}

const CLIPBOARD = command(
  "clip",
  "Clipboard History",
  symbol("clipboard", "#e5484d"),
  "Clipboard",
  { opens: clipboardPage },
  "clip",
);
const EMOJI_COMMAND = command(
  "emoji",
  "Search Emoji",
  symbol("smile", "#f5a524"),
  "Emoji",
  { opens: emojiPage },
  "emoji",
);
const SNIPPETS = command(
  "snip",
  "Search Snippets",
  symbol("text", "#30a46c"),
  "Snippets",
  { opens: snippetsPage },
  "snip",
);
const DEFINE = command(
  "define",
  "Define Word",
  symbol("book", "#8e4ec6"),
  "Define",
  { done: done("Define Word", "Type a word after “define”") },
  "define",
);
const LEFT = command("left", "Left Half", symbol("windowLeftHalf", "#0091ff"), "Window Management", {
  done: done("Moved to the left half"),
});
const RIGHT = command("right", "Right Half", symbol("windowRightHalf", "#0091ff"), "Window Management", {
  done: done("Moved to the right half"),
});
const MAXIMIZE = command("max", "Maximize", symbol("windowMaximize", "#0091ff"), "Window Management", {
  done: done("Maximized"),
});
const CENTER = command("center", "Center", symbol("windowCenter", "#0091ff"), "Window Management", {
  done: done("Centered"),
});
const SWITCH = command(
  "switch",
  "Switch Windows",
  symbol("window", "#12a594"),
  "Windows",
  { done: done("Switch Windows", "Lists every open window") },
  "sw",
);
const TIMER = command(
  "timer",
  "Start Timer",
  symbol("timer", "#e07f44"),
  "Timers",
  { done: done("Start Timer", "Try “timer 5m tea”") },
  "timer",
);
const REMIND: Item = {
  ...command("remind", "Add Reminder", symbol("plus", "#30a46c"), "Reminders"),
  asks: [{ id: "title", title: "What to do" }],
  run: () => show(done("Reminder added", typed?.values.title.trim())),
};
const COLORS = command("colors", "Picked Colors", symbol("palette", "#f76b15"), "Color Picker", {
  opens: pickedColorsPage,
});
const PLAY = command("play", "Play or Pause", symbol("playPause", "#d6409f"), "Media", { done: done("Play or Pause") });
const VOLUME: Item = {
  ...command("volume", "Set Volume", symbol("volumeUp", "#d6409f"), "Media"),
  asks: [{ id: "level", title: "0 to 100" }],
  run: () => show(volumeSet(typed?.values.level ?? "")),
};
const LOCK = command("lock", "Lock Screen", symbol("lock", "#6b6b70"), "System", {
  done: done("Locked", "(not really, it’s a demo)"),
});
const SLEEP = command("sleep", "Sleep", symbol("moon", "#6b6b70"), "System", {
  done: done("Sleeping", "(not really, it’s a demo)"),
});
const THEMES = command("themes", "Switch Theme", symbol("palette", "#d6409f"), "Settings", {
  done: done("Switch Theme", "Light, Dark, or your own"),
});
const SETTINGS = command("settings", "ilao Settings", symbol("settings", "#6b6b70"), "Settings", {
  done: done("ilao Settings"),
});

const INBOX: Item = {
  row: row("ql:inbox", "Inbox", symbol("link", "#2f6fde"), { source: "Quicklink", keyword: "mail" }),
  verb: "Open Quicklink",
  done: done("Opened Inbox"),
};

const APPS = [
  app("File Explorer", "#f5a524"),
  app("Notepad", "#2f6fde"),
  app("Terminal", "#1b1b1f"),
  app("Paint", "#d6409f"),
  app("Photos", "#0091ff"),
  app("Calculator", "#6b6b70"),
];

const COMMANDS = [
  CLIPBOARD,
  EMOJI_COMMAND,
  SNIPPETS,
  DEFINE,
  SWITCH,
  TIMER,
  REMIND,
  LEFT,
  RIGHT,
  MAXIMIZE,
  CENTER,
  COLORS,
  PLAY,
  VOLUME,
  LOCK,
  SLEEP,
  THEMES,
  SETTINGS,
  INBOX,
];

const BANGS: Record<string, string> = {
  yt: "YouTube",
  g: "Google",
  w: "Wikipedia",
  gh: "GitHub",
  a: "Amazon",
  r: "Reddit",
};

function answers(query: string): Item[] {
  const result = calculate(query);
  if (result !== null) {
    return [
      {
        row: row("answer", result, null, { subtitle: query.trim(), answer: true }),
        verb: "Copy Answer",
        done: done(`Copied ${result}`),
      },
    ];
  }
  const conversion = convert(query);
  if (conversion) {
    const text = conversion.answer.type === "measure" ? conversion.answer.text : "";
    return [
      {
        row: row("answer", text, null, { answer: true, conversion }),
        verb: "Copy Answer",
        done: done(`Copied ${text}`),
      },
    ];
  }
  const bang = /^!(\w+)\s+(.+)$/.exec(query.trim());
  if (bang && BANGS[bang[1]]) {
    const site = BANGS[bang[1]];
    return [
      {
        row: row("bang", `Search ${site} for “${bang[2]}”`, symbol("globe", "#2f6fde"), { source: "Bangs" }),
        verb: "Search",
        done: done(`Searched ${site}`, bang[2]),
      },
    ];
  }
  const timer = /^timer\s+(\d+)\s*(s|m|h)\s*(.*)$/i.exec(query.trim());
  if (timer) {
    const amount = Number(timer[1]);
    const unit = timer[2].toLowerCase();
    const label = timer[3] || "Timer";
    const ms = amount * { s: 1000, m: 60000, h: 3600000 }[unit as "s" | "m" | "h"];
    const spoken = `${amount} ${{ s: "second", m: "minute", h: "hour" }[unit as "s" | "m" | "h"]}${amount === 1 ? "" : "s"}`;
    return [
      {
        row: row("timer:new", `Start “${label}”`, symbol("timer", "#e07f44"), { subtitle: spoken, source: "Timers" }),
        verb: "Start Timer",
        done: done("Timer started", `${label}, ${spoken}`),
        run: () => timers.push({ label, until: Date.now() + ms }),
      },
    ];
  }
  return [];
}

function fallbacks(query: string): Item[] {
  const q = query.trim();
  const items = [
    {
      row: row("fb:google", `Search Google for “${q}”`, symbol("search", "#6b6b70"), { source: "Fallback" }),
      verb: "Search",
      done: done("Searched Google", q),
    },
  ];
  if (/^[a-z]+$/i.test(q)) {
    items.push({
      row: row("fb:define", `Define “${q}”`, symbol("book", "#8e4ec6"), { source: "Define" }),
      verb: "Define",
      done: done(`Defined “${q}”`),
    });
  }
  return items;
}

function running(): Item[] {
  timers = timers.filter((t) => t.until > Date.now());
  return timers.map((t, i) => ({
    row: row(`timer:${i}`, t.label, symbol("timer", "#e07f44"), {
      accessories: [{ type: "countdown", until: t.until }],
    }),
    verb: "Stop Timer",
    done: done("Timer stopped", t.label),
    run: () => timers.splice(i, 1),
  }));
}

const ROOT: Page = {
  title: null,
  list: (query) => {
    if (!query.trim()) {
      return grouped([
        ["Timers", running()],
        ["Favorites", [CLIPBOARD, EMOJI_COMMAND, APPS[1]]],
        ["Recent", [LEFT, SNIPPETS, INBOX, APPS[2]]],
        ["Commands", COMMANDS.filter((c) => ![CLIPBOARD, EMOJI_COMMAND, LEFT, SNIPPETS, INBOX].includes(c))],
        ["Apps", APPS],
      ]);
    }
    const found = answers(query);
    const named = search([...COMMANDS, ...APPS], query);
    return { items: [...found, ...named, ...fallbacks(query)], sections: [] };
  },
};

let stack: Page[] = [ROOT];
let query = "";
let revision = 0;
let selected = 0;
let panel: Panel | null = null;
let typed: Typed | null = null;
let toast: Toast | null = null;
let toastTimer = 0;
let searches: string[] = [];
let recalled = -1;

const page = () => stack[stack.length - 1];
const listing = () => page().list(query);

function actionsFor(item: Item): { row: ActionRow; group: number; run: () => void }[] {
  const all: ReturnType<typeof actionsFor> = [
    {
      row: { id: "primary", title: item.verb, icon: item.row.icon, shortcut: ENTER, style: "normal" },
      group: 0,
      run: () => activate(item),
    },
    {
      row: {
        id: "copy",
        title: "Copy Name",
        icon: symbol("copy"),
        shortcut: keys("C", { ctrl: true, shift: true }),
        style: "normal",
      },
      group: 1,
      run: () => show(done("Copied", item.row.title)),
    },
    {
      row: {
        id: "favorite",
        title: "Add to Favorites",
        icon: symbol("star"),
        shortcut: keys("F", { ctrl: true, shift: true }),
        style: "normal",
      },
      group: 2,
      run: () => show(done("Added to Favorites", item.row.title)),
    },
  ];
  const filter = panel?.filter.toLowerCase() ?? "";
  return all.filter((a) => a.row.title.toLowerCase().includes(filter));
}

function actionSections(actions: ReturnType<typeof actionsFor>): Section[] {
  return actions.flatMap((a, start) => (a.group === actions[start - 1]?.group ? [] : [{ title: "", start }]));
}

function show(next: Toast) {
  toast = next;
  window.clearTimeout(toastTimer);
  toastTimer = window.setTimeout(() => {
    toast = null;
    emit("screen", screen());
  }, 2400);
}

function setQuery(text: string) {
  typed = null;
  recalled = -1;
  query = text;
  revision++;
  selected = 0;
}

function firstMissing(item: Item): number {
  return item.asks?.findIndex((box) => !typed?.values[box.id]?.trim()) ?? -1;
}

function followArguments() {
  const item = stack.length === 1 ? selectedItem() : undefined;
  if (!item?.asks) typed = null;
  else if (typed?.row !== item.row.id) typed = { row: item.row.id, values: {}, focused: null, refused: false };
}

function argumentsOf(item: Item | undefined): Arguments | null {
  if (!item?.asks || !typed) return null;
  const missing = typed.refused ? firstMissing(item) : -1;
  const { values, focused } = typed;
  const fields = item.asks.map((box, i) => ({
    ...box,
    required: true,
    value: values[box.id] ?? "",
    chosen: null,
    missing: missing === i,
  }));
  return { fields, focused, choosing: null };
}

function argumentKey(key: Key): boolean {
  const item = selectedItem();
  if (panel || !typed || !item?.asks) return false;
  const { focused } = typed;
  if (key === "tab") {
    const next = focused === null ? 0 : focused + 1;
    typed.focused = next < item.asks.length ? next : null;
    return true;
  }
  if (focused === null) return false;
  if (key === "up" && selected === 0) return true;
  const leaves = key === "escape" || (key === "backspace" && focused === 0 && !typed.values[item.asks[0].id]);
  if (leaves) typed.focused = null;
  return leaves;
}

function activate(item: Item) {
  panel = null;
  const missing = firstMissing(item);
  if (typed && missing >= 0) {
    typed = { ...typed, focused: missing, refused: true };
    return;
  }
  const searched = query.trim();
  if (stack.length === 1 && searched) {
    searches = [searched, ...searches.filter((text) => text.toLowerCase() !== searched.toLowerCase())].slice(0, 50);
    recalled = -1;
  }
  if (item.opens) {
    stack.push(item.opens());
    setQuery("");
    return;
  }
  show(item.done);
  item.run?.();
  stack = [ROOT];
  setQuery("");
}

function selectedItem(): Item | undefined {
  return listing().items[selected];
}

export function screen(): ScreenModel {
  const { items, sections } = listing();
  selected = Math.max(0, Math.min(selected, items.length - 1));
  const current = items[selected];
  followArguments();
  const top = page();
  const list = {
    query,
    queryRevision: revision,
    results: items.map((i) => i.row),
    noResults: items.length === 0 && query !== "",
    empty: null,
    placeholder: null,
    dropdown: null,
    sections,
    selected: items.length ? selected : null,
    primaryAction: current?.verb ?? null,
    primaryShortcut: ENTER,
    hasActions: current !== undefined,
    layout: top.columns
      ? ({ type: "grid", columns: top.columns } as const)
      : ({ type: "list", detailPane: false } as const),
    detail: null,
    form: null,
    settings: null,
    shelves: null,
    arguments: argumentsOf(current),
  };
  const view: View = top.title ? { type: "command", title: top.title, ...list } : { type: "rootSearch", ...list };
  const actions = panel && current ? actionsFor(current) : [];
  return {
    visible: true,
    busy: false,
    view,
    actionPanel:
      panel && current
        ? {
            filter: panel.filter,
            actions: actions.map((a) => a.row),
            sections: actionSections(actions),
            selected: actions.length ? panel.selected : null,
            recording: null,
          }
        : null,
    actionPanelShortcut: ACTIONS,
    toast,
    confirmation: null,
    confirmationStyle: "normal",
    onlyConfirmation: false,
    approval: null,
    wide: false,
    setup: null,
    theme: { appearance: "light", backdrop: "solid", colors: light.colors },
  };
}

function move(by: number) {
  if (panel) {
    const count = selectedItem() ? actionsFor(selectedItem()!).length : 0;
    panel.selected = Math.max(0, Math.min(panel.selected + by, count - 1));
    return;
  }
  selected = Math.max(0, Math.min(selected + by, listing().items.length - 1));
}

function jumped(sections: Section[], from: number, count: number, down: boolean): number {
  const starts = sections.length ? sections.map((s) => s.start) : [0];
  const to = down ? starts.find((s) => s > from) : starts.findLast((s) => s < from);
  return Math.max(0, to ?? (down ? count - 1 : 0));
}

function jump(down: boolean) {
  const { items, sections } = listing();
  if (panel) {
    const actions = selectedItem() ? actionsFor(selectedItem()!) : [];
    panel.selected = jumped(actionSections(actions), panel.selected, actions.length, down);
    return;
  }
  selected = jumped(sections, selected, items.length, down);
}

function movePage(down: boolean, rows: number) {
  const columns = panel ? 1 : (page().columns ?? 1);
  const count = panel ? 0 : listing().items.length;
  const inColumn = down
    ? Math.floor((count - 1) / columns) - Math.floor(selected / columns)
    : Math.floor(selected / columns);
  const by = (columns > 1 ? Math.min(rows, inColumn) : rows) * columns;
  move(down ? by : -by);
}

function toRootSearch() {
  const wasOpen = panel !== null;
  panel = null;
  if (stack.length > 1) {
    stack = [ROOT];
    setQuery("");
  } else if (!wasOpen && query) setQuery("");
}

function searchAgain(): boolean {
  if (stack.length > 1 || selected > 0) return false;
  const at = searches.findIndex((text, i) => i > recalled && text.toLowerCase() !== query.trim().toLowerCase());
  if (at >= 0) {
    setQuery(searches[at]);
    recalled = at;
  }
  return true;
}

function runAction(index: number) {
  const item = selectedItem();
  const action = item && actionsFor(item)[index];
  panel = null;
  action?.run();
}

function escape() {
  if (panel) panel = null;
  else if (stack.length > 1) {
    stack.pop();
    setQuery("");
  } else if (query) setQuery("");
}

function togglePanel() {
  panel = panel || !selectedItem() ? null : { filter: "", selected: 0 };
}

function respond(input: Input): boolean {
  const columns = page().columns ?? 1;
  switch (input.type) {
    case "queryChanged":
      query = input.value;
      selected = 0;
      recalled = -1;
      if (typed) typed.focused = null;
      return true;
    case "fieldChanged":
      if (typed) {
        typed.values[input.value.field] = String(input.value.value);
        typed.refused = false;
      }
      return true;
    case "actionFilterChanged":
      if (panel) panel = { filter: input.value, selected: 0 };
      return true;
    case "keyRepeated":
      if (input.value === "up" && !panel && stack.length === 1 && selected === 0) return false;
      return respond({ type: "key", value: input.value });
    case "key":
      if (argumentKey(input.value)) return true;
      switch (input.value) {
        case "down":
          move(panel ? 1 : columns);
          return true;
        case "up":
          if (!panel && searchAgain()) return true;
          move(panel ? -1 : -columns);
          return true;
        case "right":
          move(1);
          return true;
        case "left":
          move(-1);
          return true;
        case "enter": {
          if (panel) runAction(panel.selected);
          else if (selectedItem()) activate(selectedItem()!);
          return true;
        }
        case "escape":
          escape();
          return true;
        default:
          return false;
      }
    case "page":
      movePage(input.value.down, input.value.rows);
      return true;
    case "shortcut": {
      const s = input.value;
      if (s.shift && !s.ctrl && !s.alt && s.key === "Escape") {
        toRootSearch();
        return true;
      }
      if (s.ctrl && !s.shift && !s.alt && (s.key === "ArrowUp" || s.key === "ArrowDown")) {
        jump(s.key === "ArrowDown");
        return true;
      }
      if (s.shift && !s.ctrl && !s.alt && s.key === "Tab" && typed && !panel) {
        const count = selectedItem()?.asks?.length ?? 0;
        const before = typed.focused === null ? count - 1 : typed.focused - 1;
        typed.focused = before < 0 ? null : before;
        return true;
      }
      if (s.ctrl && !s.shift && !s.alt && s.key === "K") {
        togglePanel();
        return true;
      }
      return false;
    }
    case "clicked":
      return clicked(input.value);
    case "doubleClicked":
      return doubleClicked(input.value);
    case "rightClicked":
      return rightClicked(input.value);
    default:
      return false;
  }
}

function clicked(target: Target): boolean {
  if (panel) {
    switch (target.type) {
      case "action":
        panel.selected = target.index;
        return true;
      case "actionsButton":
        togglePanel();
        return true;
      case "primaryAction":
        if (selectedItem()) activate(selectedItem()!);
        return true;
      default:
        panel = null;
        return true;
    }
  }
  switch (target.type) {
    case "result":
      selected = target.index;
      return true;
    case "searchBox":
    case "argument":
      if (typed) typed.focused = target.type === "argument" ? target.index : null;
      return true;
    case "primaryAction":
      if (selectedItem()) activate(selectedItem()!);
      return true;
    case "actionsButton":
      togglePanel();
      return true;
    case "back":
      escape();
      return true;
    default:
      return false;
  }
}

function doubleClicked(target: Target): boolean {
  if (target.type === "action") {
    runAction(target.index);
    return true;
  }
  if (target.type !== "result") return false;
  if (panel) {
    panel = null;
    return true;
  }
  selected = target.index;
  if (selectedItem()) activate(selectedItem()!);
  return true;
}

function rightClicked(target: Target): boolean {
  if (target.type === "action") {
    if (panel) panel.selected = target.index;
    return true;
  }
  panel = null;
  if (target.type === "result") {
    selected = target.index;
    togglePanel();
  }
  return true;
}

export function handle(input: Input) {
  if (respond(input)) emit("screen", screen());
}

export function typeQuery(text: string) {
  stack = [ROOT];
  panel = null;
  setQuery(text);
  emit("screen", screen());
  emit("focus-search", null);
}
