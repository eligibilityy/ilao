import {
  Action,
  ActionPanel,
  Form,
  List,
  copy,
  definePlugin,
  open,
  pop,
  showInExplorer,
  storage,
  useState,
  type ActionSpec,
  type ResultSpec,
} from "@spotlight/api";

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

const OPEN: ActionSpec = {
  id: "open",
  title: "Open",
  icon: { type: "symbol", symbol: "externalLink" },
};
const REVEAL: ActionSpec = {
  id: "reveal",
  title: "Show in Explorer",
  icon: { type: "symbol", symbol: "folder" },
};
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
    confirm: {
      title: `Delete ${quicklink.name}?`,
      message: "Only the Quicklink goes, not what it opens.",
      confirmTitle: "Delete",
    },
  };
}

function result(quicklink: Quicklink): ResultSpec {
  const web = domain(quicklink.address) !== undefined;
  return {
    id: quicklink.id,
    title: quicklink.name,
    subtitle: subtitle(quicklink),
    icon: web
      ? { type: "symbol", symbol: "globe" }
      : { type: "file", path: quicklink.address },
    actions: web
      ? [OPEN, COPY, deleting(quicklink)]
      : [OPEN, REVEAL, COPY, deleting(quicklink)],
  };
}

function byName(a: Quicklink, b: Quicklink): number {
  return a.name.localeCompare(b.name, undefined, { sensitivity: "base" });
}

function matches(quicklink: Quicklink, search: string): boolean {
  const words = search.toLowerCase().split(/\s+/).filter(Boolean);
  const haystack = `${quicklink.name}
${quicklink.address}`.toLowerCase();
  return words.every((word) => haystack.includes(word));
}

function newId(): string {
  return `quicklink-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}`;
}

function asAddress(typed: string): string | undefined {
  if (/^https?:\/\/\S+$/i.test(typed)) return typed;
  if (/^([a-z]:\\|\\\\|shell:)/i.test(typed)) return typed;
  if (/^[^\s\\]+\.[^\s\\]+$/.test(typed)) return `https://${typed}`;
  return undefined;
}

function nameFor(address: string): string {
  const site = domain(address);
  if (site) return site;
  const parts = address.replace(/\\+$/, "").split("\\");
  return parts[parts.length - 1] || address;
}

function chosen(value: unknown): string {
  return Array.isArray(value) && typeof value[0] === "string" ? value[0] : "";
}

function QuicklinkForm({
  quicklink,
  others,
  onSave,
}: {
  quicklink?: Quicklink;
  others: Quicklink[];
  onSave: (quicklink: Quicklink) => void;
}) {
  const [nameError, setNameError] = useState<string>();
  const [addressError, setAddressError] = useState<string>();
  const title = quicklink ? "Edit Quicklink" : "Add Quicklink";
  return (
    <Form
      title={title}
      actions={
        <ActionPanel>
          <Action.SubmitForm
            title={quicklink ? "Save Quicklink" : "Add Quicklink"}
            onSubmit={(values) => {
              const given = [
                String(values.address).trim(),
                chosen(values.folder),
                chosen(values.file),
              ].filter(Boolean);
              const address =
                given.length === 1 ? asAddress(given[0]) : undefined;
              setAddressError(
                given.length !== 1
                  ? "Give one address: typed, a folder or a file"
                  : address
                    ? undefined
                    : "Enter a web address, or a folder or file path",
              );
              if (!address) return setNameError(undefined);
              const name = String(values.name).trim() || nameFor(address);
              const taken = others.find(
                (o) =>
                  o.id !== quicklink?.id &&
                  o.name.toLowerCase() === name.toLowerCase(),
              );
              setNameError(taken && `Already a Quicklink called ${taken.name}`);
              if (taken) return;
              onSave({ id: quicklink?.id ?? newId(), name, address });
              pop();
            }}
          />
        </ActionPanel>
      }
    >
      <Form.TextField
        id="name"
        title="Name"
        placeholder="Named after what it opens"
        defaultValue={quicklink?.name}
        error={nameError}
      />
      <Form.TextField
        id="address"
        title="Address"
        placeholder="example.com or C:\Reports"
        defaultValue={quicklink?.address}
        error={addressError}
      />
      <Form.FilePicker id="folder" title="Folder" folders />
      <Form.FilePicker id="file" title="File" />
    </Form>
  );
}

function QuicklinksView() {
  const [saved, setSaved] = useState(quicklinks);
  const save = (next: Quicklink[]) => {
    storage.set(KEY, next);
    setSaved(next);
  };
  const saveOne = (quicklink: Quicklink) =>
    save(
      saved.some((q) => q.id === quicklink.id)
        ? saved.map((q) => (q.id === quicklink.id ? quicklink : q))
        : [...saved, quicklink],
    );
  const adding = (
    <Action.Push
      title="Add Quicklink"
      icon={{ type: "symbol", symbol: "plus" }}
      shortcut={{ ctrl: true, shift: false, alt: false, key: "N" }}
      target={<QuicklinkForm others={saved} onSave={saveOne} />}
    />
  );
  const [search, setSearch] = useState("");
  const shown = saved.filter((q) => matches(q, search)).sort(byName);
  return (
    <List onSearchTextChange={setSearch}>
      {saved.length === 0 && (
        <List.Item
          id="add"
          title="Add Quicklink"
          icon={{ type: "symbol", symbol: "plus" }}
          actions={<ActionPanel>{adding}</ActionPanel>}
        />
      )}
      {shown.map((quicklink) => (
        <List.Item
          key={quicklink.id}
          id={quicklink.id}
          title={quicklink.name}
          subtitle={
            quicklink.address.startsWith("shell:")
              ? "Folder"
              : quicklink.address
          }
          actions={
            <ActionPanel>
              <Action
                title="Open"
                icon={{ type: "symbol", symbol: "externalLink" }}
                onAction={() => open(quicklink.address)}
              />
              <Action.Push
                title="Edit Quicklink"
                icon={{ type: "symbol", symbol: "pencil" }}
                target={
                  <QuicklinkForm
                    quicklink={quicklink}
                    others={saved}
                    onSave={saveOne}
                  />
                }
              />
              {adding}
              <Action.CopyToClipboard
                title="Copy Address"
                content={quicklink.address}
                shortcut={{ ctrl: true, shift: true, alt: false, key: "C" }}
              />
              <Action
                title="Delete Quicklink"
                icon={{ type: "symbol", symbol: "trash" }}
                shortcut={{ ctrl: true, shift: true, alt: false, key: "X" }}
                confirm={deleting(quicklink).confirm}
                onAction={() =>
                  save(saved.filter((q) => q.id !== quicklink.id))
                }
              />
            </ActionPanel>
          }
        />
      ))}
    </List>
  );
}

function find(id: string): Quicklink | undefined {
  return quicklinks().find((q) => q.id === id);
}

export default definePlugin({
  commands: { quicklinks: QuicklinksView },

  rootSearch() {
    return quicklinks().map(result);
  },

  runAction(resultId, actionId) {
    const quicklink = find(resultId);
    if (!quicklink) return;
    if (actionId === "open") open(quicklink.address);
    else if (actionId === "reveal") showInExplorer(quicklink.address);
    else if (actionId === "copy") copy(quicklink.address);
    else if (actionId === "delete")
      storage.set(
        KEY,
        quicklinks().filter((q) => q.id !== quicklink.id),
      );
  },
});
