import { copy, definePlugin, open, showInExplorer, storage, type ActionSpec, type ResultSpec } from "@spotlight/api";

interface Quicklink {
  id: string;
  name: string;
  address: string;
}

const KEY = "quicklinks";

const STARTERS: Quicklink[] = [
  { id: "downloads", name: "Downloads", address: "shell:Downloads" },
  { id: "documents", name: "Documents", address: "shell:Personal" },
  { id: "desktop", name: "Desktop", address: "shell:Desktop" },
];

function quicklinks(): Quicklink[] {
  const saved = storage.get<Quicklink[]>(KEY);
  if (saved !== undefined) return saved;
  storage.set(KEY, STARTERS);
  return STARTERS;
}

function domain(address: string): string | undefined {
  return /^https?:\/\/(?:www\.)?([^/?#:]+)/i.exec(address)?.[1]?.toLowerCase();
}

function subtitle(quicklink: Quicklink): string {
  if (quicklink.address.startsWith("shell:")) return "Folder";
  return domain(quicklink.address) ?? quicklink.address;
}

const OPEN: ActionSpec = { id: "open", title: "Open", icon: { type: "symbol", symbol: "externalLink" } };
const REVEAL: ActionSpec = { id: "reveal", title: "Show in Explorer", icon: { type: "symbol", symbol: "folder" } };
const COPY: ActionSpec = {
  id: "copy",
  title: "Copy Address",
  icon: { type: "symbol", symbol: "copy" },
  shortcut: { ctrl: true, shift: true, alt: false, key: "C" },
};

function deleting(quicklink: Quicklink): ActionSpec {
  return {
    id: "delete",
    title: "Delete Quicklink",
    icon: { type: "symbol", symbol: "trash" },
    confirm: { title: `Delete ${quicklink.name}?`, message: "Only the Quicklink goes, not what it opens.", confirmTitle: "Delete" },
  };
}

function result(quicklink: Quicklink): ResultSpec {
  const web = domain(quicklink.address) !== undefined;
  return {
    id: quicklink.id,
    title: quicklink.name,
    subtitle: subtitle(quicklink),
    icon: web ? { type: "symbol", symbol: "globe" } : { type: "file", path: quicklink.address },
    actions: web ? [OPEN, COPY, deleting(quicklink)] : [OPEN, REVEAL, COPY, deleting(quicklink)],
  };
}

function find(id: string): Quicklink | undefined {
  return quicklinks().find((q) => q.id === id);
}

export default definePlugin({
  rootSearch() {
    return quicklinks().map(result);
  },

  runAction(resultId, actionId) {
    const quicklink = find(resultId);
    if (!quicklink) return;
    if (actionId === "open") open(quicklink.address);
    else if (actionId === "reveal") showInExplorer(quicklink.address);
    else if (actionId === "copy") copy(quicklink.address);
    else if (actionId === "delete") storage.set(KEY, quicklinks().filter((q) => q.id !== quicklink.id));
  },
});
