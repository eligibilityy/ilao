# Writing a Plugin

ilao is a keyboard launcher for Windows. Everything it can do comes from Plugins, and this guide is about writing one: first a small Plugin from start to finish, then each part of the API.

> **The API may still change.** Until ilao's Store opens, a new version of ilao may change anything here and break your Plugin without notice. After that, a breaking change will mean a new `apiVersion`.

- [How a Plugin works](#how-a-plugin-works)
- [Your first Plugin](#your-first-plugin)
- [The dev command](#the-dev-command)
- [The Manifest](#the-manifest)
- [Permissions](#permissions)
- [Commands](#commands)
- [Lists](#lists)
- [Grids](#grids)
- [Details](#details)
- [Forms](#forms)
- [Actions](#actions)
- [Moving between Views](#moving-between-views)
- [Icons](#icons)
- [Saving things](#saving-things)
- [Settings](#settings)
- [Fetching from the web](#fetching-from-the-web)
- [Telling the user](#telling-the-user)
- [The clipboard, files and Windows](#the-clipboard-files-and-windows)
- [Adding to Root Search](#adding-to-root-search)
- [What a Plugin can't do](#what-a-plugin-cant-do)
- [When something goes wrong](#when-something-goes-wrong)

## How a Plugin works

Opening ilao shows **Root Search**, one search box that finds everything. A Plugin offers **Commands** there, such as "Notes" or "Create Issue". A Command either does something at once or opens a **View**: a list, a grid, a page of text or a form.

A Plugin is written in TypeScript. It describes its Views with JSX, much as in React, and ilao draws them, so every Plugin fits the user's Theme and works from the keyboard without you doing anything. It isn't React, though: there are only two hooks, `useState` and `useEffect`, and no HTML.

A row in a list is a **Result**, and what the user can do to it are its **Actions**. Enter runs the first, Ctrl+Enter the second, and Ctrl+K shows them all in the **Action Panel**.

Each Plugin runs by itself inside ilao, apart from the others and from the launcher, so a slow or broken one can't freeze it. It reaches the outside only through `@ilao/api`, and says beforehand which parts of that it needs.

## Your first Plugin

This one keeps a reading list: links to save, open and cross off. You need [Bun](https://bun.sh), ilao running, and a copy of ilao's repository, because `@ilao/api` isn't on npm yet. In the repository, run `bun install` once.

### 1. The folder

Make the folder `plugins/reading-list` for these four files. `manifest.json` tells ilao about the Plugin before any of its code runs:

```json first-plugin/manifest.json
{
  "$schema": "../../crates/ilao-core/plugins/manifest.schema.json",
  "id": "reading-list",
  "name": "Reading List",
  "apiVersion": 1,
  "description": "Keeps links to read later.",
  "icon": { "type": "symbol", "symbol": "bookMarked" },
  "color": "#0b7285",
  "commands": [
    {
      "id": "reading-list",
      "title": "Reading List",
      "description": "Lists the links you saved, to open one or add your own.",
      "mode": "view",
      "keyword": "read"
    }
  ],
  "permissions": ["open"]
}
```

The `$schema` line makes your editor complete and check the file. `package.json` brings in the API and the dev command:

```json package.json
{
  "name": "@ilao/plugin-reading-list",
  "private": true,
  "version": "0.1.0",
  "type": "module",
  "scripts": { "dev": "ilao-dev" },
  "dependencies": { "@ilao/api": "workspace:*" }
}
```

`tsconfig.json` sets up TypeScript and points JSX at ilao instead of React:

```json tsconfig.json
{
  "compilerOptions": {
    "target": "ES2022",
    "module": "ESNext",
    "moduleResolution": "bundler",
    "allowImportingTsExtensions": true,
    "isolatedModules": true,
    "noEmit": true,
    "strict": true,
    "jsx": "react-jsx",
    "jsxImportSource": "@ilao/api",
    "lib": ["ES2022"]
  },
  "include": ["src"]
}
```

And `src/index.tsx` is the Plugin itself. Start with a list of one link:

```tsx
import { Action, ActionPanel, List, definePlugin } from "@ilao/api";

function ReadingList() {
  return (
    <List>
      <List.Item
        title="Lucide"
        subtitle="https://lucide.dev"
        actions={
          <ActionPanel>
            <Action.OpenInBrowser url="https://lucide.dev" />
          </ActionPanel>
        }
      />
    </List>
  );
}

export default definePlugin({ commands: { "reading-list": ReadingList } });
```

The file's default export is what `definePlugin` returns. Its `commands` are named by the `id`s in the Manifest.

### 2. Run it

Run `bun install` in the repository again, so it finds the new folder. Then start the dev command in `plugins/reading-list`:

```sh
bun run dev
```

Open ilao and type "reading". The Command is there; Enter opens the list, and Enter on the link opens it in the browser. Typing `read` and a space opens the list straight away, because that's its Keyword. Leave the dev command running: each time you save, ilao loads the Plugin again.

### 3. Save links

Now for the real thing. The links are kept in `storage`, a Form adds one, and each can be crossed off or removed. Replace `src/index.tsx` with:

```tsx first-plugin/src/index.tsx
import { Action, ActionPanel, Form, List, definePlugin, pop, showToast, storage, useState } from "@ilao/api";

interface Link {
  url: string;
  title: string;
  read: boolean;
}

function load(): Link[] {
  return storage.get<Link[]>("links") ?? [];
}

function AddLink({ onAdd }: { onAdd: (link: Link) => void }) {
  const [error, setError] = useState<string>();
  return (
    <Form
      title="Add Link"
      actions={
        <ActionPanel>
          <Action.SubmitForm
            title="Add Link"
            onSubmit={(values) => {
              const url = String(values.url).trim();
              if (!/^https?:\/\//.test(url)) return setError("Enter an address starting with https://");
              onAdd({ url, title: String(values.title).trim() || url, read: false });
              pop();
            }}
          />
        </ActionPanel>
      }
    >
      <Form.TextField id="url" title="Address" placeholder="https://…" error={error} />
      <Form.TextField id="title" title="Title" placeholder="The address, if left empty" />
    </Form>
  );
}

function ReadingList() {
  const [links, setLinks] = useState(load);

  const update = (change: (links: Link[]) => Link[]) => {
    const next = change(load());
    storage.set("links", next);
    setLinks(next);
  };

  const add = (link: Link) => {
    update((all) => [...all.filter(({ url }) => url !== link.url), link]);
    showToast({ style: "done", title: "Link added" });
  };

  const addLink = (
    <Action.Push
      title="Add Link"
      icon={{ type: "symbol", symbol: "plus" }}
      shortcut={{ ctrl: true, shift: false, alt: false, key: "N" }}
      target={<AddLink onAdd={add} />}
    />
  );

  return (
    <List searchBarPlaceholder="Search links…">
      <List.EmptyView
        title="Nothing to read"
        description="Press Enter to add a link"
        actions={<ActionPanel>{addLink}</ActionPanel>}
      />
      {links.map(({ url, title, read }) => (
        <List.Item
          key={url}
          title={title}
          subtitle={url}
          done={read}
          actions={
            <ActionPanel>
              <Action.OpenInBrowser url={url} />
              <Action
                title={read ? "Mark as Unread" : "Mark as Read"}
                icon={{ type: "symbol", symbol: "check" }}
                onAction={() => update((all) => all.map((link) => (link.url === url ? { ...link, read: !read } : link)))}
              />
              {addLink}
              <Action
                title="Remove Link"
                icon={{ type: "symbol", symbol: "trash" }}
                shortcut={{ ctrl: true, shift: true, alt: false, key: "X" }}
                confirm={{ title: `Remove "${title}"?`, confirmTitle: "Remove" }}
                onAction={() => update((all) => all.filter((link) => link.url !== url))}
              />
            </ActionPanel>
          }
        />
      ))}
    </List>
  );
}

export default definePlugin({ commands: { "reading-list": ReadingList } });
```

Save it and open the list. It's empty and says so; press Enter to add a link, fill in the Form and press Ctrl+Enter. Then type to search, press Ctrl+Enter on a link to cross it off, and Ctrl+K to see every Action.

That's a whole Plugin. Larger ones to read next are in `plugins/`: `reminders` (Forms, dates and Sections), `notes` (a filter dropdown, tags and Details) and `github` (requests, a token and a cache). Most examples below are taken from them, made shorter.

To check the types, run `bunx tsc --noEmit` in the Plugin's folder.

> Everything in `plugins/` becomes part of ilao if you build ilao itself from that copy.

**The examples from here on** leave out `import { … } from "@ilao/api"` to stay short.

## The dev command

`bun run dev` bundles the Plugin into ilao's plugins folder, `%APPDATA%\dev.ilao.launcher\plugins\<id>`, then again on every save of `src/` or `manifest.json`. ilao notices and loads only that Plugin again, without restarting. If one of its Views is open, it's drawn from the start, with its state gone; what's in `storage` stays.

For a folder whose `package.json` has no `dev` script, run `bun packages/api/dev.ts <plugin folder>` from the repository. Set `ILAO_PLUGINS_FOLDER` to bundle somewhere else.

When something is wrong, the previous version keeps running:

- If it doesn't build, the dev command says why in its terminal, and nothing is written.
- If it builds but can't be loaded, such as when it throws while starting or its Manifest has a mistake, a Windows notification says why.

A Plugin in the plugins folder replaces the one with the same `id` that ships with ilao. So running the dev command in `plugins/snippets` tries out changes to Snippets.

**To remove a Plugin,** delete its folder from the plugins folder and restart ilao. If one with the same `id` ships with ilao, that one comes back.

## The Manifest

| Field | |
| --- | --- |
| `id` | Names the Plugin everywhere, such as in its folders. Letters, digits, `.`, `-` and `_`, not starting with `.`. |
| `name` | Shown to the user. |
| `apiVersion` | `1`. ilao doesn't load a Plugin made for another version. |
| `description` | One short sentence saying what it does, shown in Settings. |
| `icon`, `color` | What its Commands and Results show when they have no icon of their own. See [Icons](#icons). |
| `commands` | What the user can run. See [Commands](#commands). |
| `fallbacks` | Commands that act on whatever was typed. See [Fallback Commands](#fallback-commands). |
| `permissions` | Which parts of the API it uses. See [Permissions](#permissions). |
| `settings` | What the user can change about it. See [Settings](#settings). |
| `rootSearch` | `true` if it adds Results to Root Search. See [Adding to Root Search](#adding-to-root-search). |
| `bangs` | `true` if it handles what's typed after a `!`. Only one Plugin can, and ilao's own Bangs already does. |

Only `id`, `name` and `apiVersion` are needed. A field ilao doesn't know stops the Plugin from loading, so a typo doesn't go unnoticed.

## Permissions

A Plugin lists what it uses in its Manifest. Calling something without its Permission throws `missing Permission: …`.

| Permission | What it allows |
| --- | --- |
| `network` | `fetch` |
| `open` | `open`, `showInExplorer`, `Action.Open`, `Action.OpenInBrowser` |
| `clipboard-write` | `copy`, `Action.CopyToClipboard` |
| `clipboard-read` | `readClipboard` |
| `paste` | `paste`, `Action.Paste` |
| `system` | `system` |
| `run-process` | Nothing yet. |

```json
"permissions": ["network", "open", "clipboard-write"]
```

Everything else needs none. ilao doesn't ask the user to approve Permissions yet.

## Commands

| Field | |
| --- | --- |
| `id` | Names the function or component in `definePlugin`'s `commands`. |
| `title` | What the user sees and searches for. |
| `description` | One short sentence saying what it does, shown in Settings. |
| `mode` | `"view"` opens a View. `"no-view"`, the default, runs a function. |
| `keyword` | A short word that opens a `view` Command when it's typed with a space after it. What follows is the View's search text. |
| `icon` | Without one, the Plugin's. |
| `confirm` | For a `no-view` Command that can't be undone: a `title` to ask, perhaps a `message`, and a `confirmTitle` for the button. |

```json
"commands": [
  { "id": "notes", "title": "Notes", "mode": "view", "keyword": "notes" },
  {
    "id": "clear-notes",
    "title": "Delete All Notes",
    "confirm": { "title": "Delete all notes?", "message": "They can't be brought back.", "confirmTitle": "Delete" }
  }
]
```

A `view` Command is a component that returns a `List`, `Grid`, `Detail` or `Form`. Any other is a function, which may be `async`:

```tsx
function Notes() {
  return <List />;
}

function clearNotes() {
  storage.remove("notes");
  hud("Notes deleted");
}

export default definePlugin({ commands: { notes: Notes, "clear-notes": clearNotes } });
```

Typing the Plugin's `name` in Root Search lists its Commands, so their titles needn't repeat it: "My Issues", not "GitHub Issues". Three letters of one of its words are enough, and part of a title narrows them, such as "github iss".

The user can turn off a Command, change its Keyword or give it a Hotkey in Settings.

### Fallback Commands

A Fallback Command is offered below every Root Search, with `{query}` in its `title` replaced by what was typed. It may have an `icon`, and `"singleWord": true` offers it only when a single word was typed.

```json
"fallbacks": [{ "id": "save-as-note", "title": "Save as Note \"{query}\"" }]
```

If its `id` is that of a `view` Command, it opens that View with what was typed as its search text. Otherwise it runs the function with that `id`, given what was typed. That one needn't be among the Manifest's `commands`, which keeps it out of Root Search:

```tsx
function saveAsNote(query: string) {
  const notes = storage.get<string[]>("notes") ?? [];
  storage.set("notes", [...notes, query.trim()]);
  hud("Note saved");
}

export default definePlugin({ commands: { "save-as-note": saveAsNote } });
```

### State and effects

`useState` and `useEffect` work as in React. `useState` takes a first value or a function that makes it, and gives the value and a way to set it, to a new value or to one made from the previous. `useEffect` runs after drawing, again whenever one of its dependencies changes, and may return a function that cleans up.

```tsx
function Counter() {
  const [count, setCount] = useState(() => storage.get<number>("count") ?? 0);
  useEffect(() => {
    storage.set("count", count);
  }, [count]);
  return (
    <List>
      <List.Item
        title={`Counted ${count} times`}
        actions={
          <ActionPanel>
            <Action title="Count" onAction={() => setCount((before) => before + 1)} />
          </ActionPanel>
        }
      />
    </List>
  );
}
```

There's no other hook, but you can write your own from these two; `useSaved` in `plugins/github/src/saved.ts` is one. Call hooks only while a View is drawn, and in the same order each time.

## Lists

```tsx
function Issues() {
  return (
    <List searchBarPlaceholder="Search issues…">
      <List.EmptyView
        title="No open issues"
        description="Nothing is waiting for you"
        icon={{ type: "symbol", symbol: "check" }}
      />
      <List.Section title="Assigned to Me">
        <List.Item
          id="12"
          title="Fix the crash at start"
          subtitle="ada/engine #12"
          icon={{ type: "symbol", symbol: "circleDot", color: "#1a7f37" }}
          accessories={[
            { type: "tag", text: "bug", color: "#d73a4a" },
            { type: "text", text: "Yesterday" },
          ]}
        />
      </List.Section>
    </List>
  );
}
```

**`List`**

| Prop | |
| --- | --- |
| `searchBarPlaceholder` | What the search box says until something is typed. Without it, the Command's title. |
| `searchBarAccessory` | A [filter dropdown](#the-filter-dropdown) beside the search box. |
| `onSearchTextChange` | Called with the search text as it changes. See [Searching](#searching). |
| `isShowingDetail` | Shows the selected Item's `detail` beside the list. |
| `isLoading` | Shows or hides the loading bar. See [Loading](#loading). |

**`List.Item`**

| Prop | |
| --- | --- |
| `title` | The only one needed. |
| `subtitle` | Muted text after the title. |
| `icon` | Without one, the Plugin's. |
| `accessories` | Small pieces of information at the right. See [Accessories](#accessories). |
| `done` | Mutes the title and strikes it through, for something finished. |
| `actions` | An `ActionPanel`. See [Actions](#actions). |
| `detail` | A `List.Item.Detail`, shown when the List has `isShowingDetail`. |
| `id` | What ilao knows the Item by. Without one, its `key`, or else its place in the list. Two Items can't have the same. |

**`List.Section`** groups Items under a `title`. One with no Items, or none that match what was typed, isn't shown.

**`List.EmptyView`** shows when there are no Items, whether none were given or none match, but not while the View is loading. It takes a `title` and perhaps a `description`, an `icon` and `actions`, whose first runs with Enter. Without one, ilao says "No results" once something is typed.

### Searching

ilao filters the Items by title as the user types, and Sections keep their order. To search by something else, give the List `onSearchTextChange`; ilao then shows exactly the Items you draw:

```tsx
const NOTES = ["Buy milk #home", "Plan the trip #travel"];

function Notes() {
  const [search, setSearch] = useState("");
  const words = search.toLowerCase().split(/\s+/);
  const shown = NOTES.filter((note) => words.every((word) => note.toLowerCase().includes(word)));
  return (
    <List onSearchTextChange={setSearch}>
      {shown.map((note) => (
        <List.Item key={note} title={note} />
      ))}
    </List>
  );
}
```

`setQuery(text)` changes what's in the search box, such as `setQuery("")` after adding what was typed.

### Accessories

| `type` | Draws |
| --- | --- |
| `text` | Muted `text`. |
| `tag` | `text` on a small rounded label, tinted with `color` if given. |
| `keys` | `keys` as key caps. |
| `state` | A small switch, `on` or off. |
| `countdown` | The time left `until` a moment, in milliseconds since 1970, ticking as it's shown. |

```tsx
const item = (
  <List.Item
    title="report.pdf"
    accessories={[
      { type: "text", text: "12 MB" },
      { type: "tag", text: "Shared", color: "#30a46c" },
      { type: "keys", keys: ["Ctrl", "Alt", "R"] },
      { type: "state", on: true },
      { type: "countdown", until: Date.now() + 5 * 60_000 },
    ]}
  />
);
```

### A list with details

With `isShowingDetail`, the list narrows and the selected Item's `List.Item.Detail` shows beside it. It takes the same `markdown` and `metadata` as a [`Detail`](#details). Subtitles and Accessories aren't drawn then, since there's no room.

```tsx
function Snippets() {
  return (
    <List isShowingDetail>
      <List.Item
        title="Greeting"
        detail={
          <List.Item.Detail
            markdown="Hello, and thank you for writing!"
            metadata={[{ label: "Used", text: "12 times" }]}
          />
        }
      />
    </List>
  );
}
```

### The filter dropdown

A `List` or `Grid` can have a dropdown beside its search box that narrows what it shows. Ctrl+P opens it. ilao only shows the choice; the Plugin filters the Items itself.

```tsx
const ISSUES = [
  { title: "Fix the crash", state: "open" },
  { title: "Add sounds", state: "closed" },
];

function Issues() {
  const [state, setState] = useState("open");
  return (
    <List
      searchBarAccessory={
        <List.Dropdown storeValue value={state} onChange={setState}>
          <List.Dropdown.Item value="all" title="All Issues" />
          <List.Dropdown.Section title="State">
            <List.Dropdown.Item value="open" title="Open" />
            <List.Dropdown.Item value="closed" title="Closed" />
          </List.Dropdown.Section>
        </List.Dropdown>
      }
    >
      {ISSUES.filter((issue) => state === "all" || issue.state === state).map((issue) => (
        <List.Item key={issue.title} title={issue.title} />
      ))}
    </List>
  );
}
```

| Prop | |
| --- | --- |
| `onChange` | Called with each value the user chooses. Also once as the View opens, with the value it starts with, and when the chosen Item goes away, with the one it falls back to, unless `value` is that already. |
| `value` | What shows as chosen, if you keep it in state. Set it from `onChange`. Without it, the dropdown keeps the choice itself. |
| `defaultValue` | What's chosen at first. Without it, the first Item. |
| `storeValue` | Keeps the choice across restarts, one for each Command. |

The dropdown starts with the stored choice, then `value`, then `defaultValue`, then its first Item, whichever is offered first. If the stored choice's Item is only added later, such as once a request is answered, the dropdown changes to it then. It isn't drawn while it has no Items.

### Loading

The loading bar shows by itself while the open View has a request running, once that has taken 150 ms, and an empty list doesn't say "No results" until its requests are answered. To decide yourself, such as to hide the bar while refreshing what was saved last time, give the `List`, `Grid`, `Detail` or `Form` an `isLoading`; `true` and `false` both win over what ilao sees. An Action the user is waiting for shows the bar either way.

## Grids

A `Grid` shows pictures. It takes the same props as a `List` except `isShowingDetail`, plus `columns`, from 1 to 12 and 5 unless given. `Grid.Section`, `Grid.EmptyView`, `Grid.Dropdown`, `Grid.Dropdown.Item` and `Grid.Dropdown.Section` work like the List's.

A `Grid.Item` has a `title`, perhaps a `subtitle`, `id` and `actions`, and its `content`: an [icon](#icons), or `{ source }` with the path of an image file. It has no Accessories.

```tsx
function Emoji() {
  return (
    <Grid columns={8} searchBarPlaceholder="Search emoji…">
      <Grid.Section title="Smileys">
        <Grid.Item
          title="Grinning Face"
          content={{ type: "emoji", emoji: "😀" }}
          actions={
            <ActionPanel>
              <Action.Paste content="😀" />
            </ActionPanel>
          }
        />
        <Grid.Item title="A picture" content={{ source: "C:\\Pictures\\cat.png" }} />
      </Grid.Section>
    </Grid>
  );
}
```

## Details

A `Detail` fills the launcher with text. It has no search box; the arrow keys, Page Up, Page Down, Home, End and Space scroll it.

```tsx
function Reading() {
  return (
    <Detail
      title="Trip"
      markdown={"# Trip\n\nBook the **train** first."}
      metadata={[
        { label: "Tags", text: "#travel" },
        { label: "Changed", text: "Yesterday" },
      ]}
      actions={
        <ActionPanel>
          <Action.CopyToClipboard content="Book the train first." />
        </ActionPanel>
      }
    />
  );
}
```

| Prop | |
| --- | --- |
| `markdown` | The text. |
| `metadata` | Pairs of a `label` and its `text`, shown apart from it. |
| `title` | Names what's shown, for the Action Panel. |
| `actions`, `isLoading` | As for a List. |

In Markdown a single line break doesn't start a new line; end a line with two spaces where it should, such as for text the user typed. Links are drawn but can't be opened, HTML isn't drawn, and images show only from local files.

## Forms

```tsx
function NewReminder() {
  const [error, setError] = useState<string>();
  return (
    <Form
      title="Add Reminder"
      actions={
        <ActionPanel>
          <Action.SubmitForm
            title="Add Reminder"
            onSubmit={(values) => {
              const title = String(values.title).trim();
              if (!title) return setError("Enter what to remember");
              storage.set("reminder", { title, due: values.due, priority: values.priority });
              hud("Reminder added");
            }}
          />
        </ActionPanel>
      }
    >
      <Form.TextField id="title" title="Title" placeholder="Buy milk" error={error} />
      <Form.DatePicker id="due" title="Due" />
      <Form.Dropdown id="priority" title="Priority" defaultValue="">
        <Form.Dropdown.Item value="" title="None" />
        <Form.Dropdown.Item value="high" title="High" />
      </Form.Dropdown>
    </Form>
  );
}
```

A `Form` takes a `title`, shown instead of the Command's, `actions` and `isLoading`. Its first Action should be an `Action.SubmitForm`, run with Ctrl+Enter, whose `onSubmit` gets each field's value by its `id`. To ask for a fix, set an `error` on a field instead of saving.

Every field has an `id`, a `title`, and perhaps a `defaultValue` and an `error` shown beneath it. ilao keeps what the user enters, so `defaultValue` only matters until they change the field.

| Field | Value | Other props |
| --- | --- | --- |
| `Form.TextField` | Text | `placeholder` |
| `Form.TextArea` | Text of several lines | `placeholder` |
| `Form.Dropdown` | The chosen Item's `value` | `Form.Dropdown.Item`s inside, each with a `value` and a `title` |
| `Form.Checkbox` | `true` or `false` | `label`, text beside the box |
| `Form.DatePicker` | A day as `YYYY-MM-DD`, or `""` | |
| `Form.FilePicker` | A list of paths | `multiple`, and `folders` to choose folders instead |
| `Form.HotkeyField` | Keys like `Ctrl+Shift+K`, or `""` | |

```tsx
const form = (
  <Form>
    <Form.TextArea id="notes" title="Notes" placeholder="Anything else" />
    <Form.Checkbox id="pinned" title="Pin" label="Keep at the top" defaultValue={true} />
    <Form.FilePicker id="files" title="Files" multiple />
    <Form.FilePicker id="folder" title="Folder" folders />
    <Form.HotkeyField id="hotkey" title="Hotkey" />
  </Form>
);
```

- **`Form.Dropdown`** opens a list under the field, with a box that narrows it as the user types, so it suits many Items too. A click, Enter, Space, the up and down arrows or Ctrl+P open it.
- **`Form.HotkeyField`** records the keys pressed while it's focused. Backspace clears it; Tab, Esc and Ctrl+Enter keep their usual meaning. It only records them: a Plugin can't make them work in Windows.
- **A `Form` whose only field is a `Form.TextArea`** fills the launcher with it, for writing something long. The field's title isn't drawn then, so let the Form's `title` and the `placeholder` say what to write.

Esc asks before it throws away what the user entered, and so does opening Settings or another Command's View. A Form with something entered is still there however long the launcher was hidden. You don't have to do anything for that, but `pop()` never asks, so call it only once the Form is saved or given up.

## Actions

An `ActionPanel` holds the Actions of an Item, an Empty View, a Detail or a Form.

```tsx
const actions = (
  <ActionPanel>
    <Action.Open title="Open Log" target="C:\logs\today.txt" />
    <Action
      title="Delete Log"
      icon={{ type: "symbol", symbol: "trash" }}
      shortcut={{ ctrl: true, shift: true, alt: false, key: "X" }}
      confirm={{ title: "Delete the log?", message: "It can't be brought back.", confirmTitle: "Delete" }}
      onAction={() => storage.remove("log")}
    />
  </ActionPanel>
);
```

**`Action`** runs its `onAction`, which may be `async`. It has a `title` and perhaps an `icon`, a `shortcut`, and a `confirm` asked first, for something that can't be undone.

The rest are ready-made. All but `Action.Push` have a `title` and an `icon` already, which yours replace:

| Action | Does | Needs |
| --- | --- | --- |
| `Action.OpenInBrowser` | Opens `url`, only if it's `http` or `https`. Use it for an address that came from elsewhere, such as a web answer. | `open` |
| `Action.Open` | Opens `target`: a file, a folder, or an address with any scheme Windows handles. | `open` |
| `Action.CopyToClipboard` | Copies `content`. | `clipboard-write` |
| `Action.Paste` | Pastes `content` into the app the user was in. | `paste` |
| `Action.Push` | Shows `target`, another View, above this one. | |
| `Action.SubmitForm` | Runs `onSubmit` with a Form's values. | |

Give every Action an icon; ilao's own all have one.

A `shortcut` says which of `ctrl`, `shift` and `alt` are held, and the `key`, such as `"N"` or `"Delete"`. The first Action runs with Enter, or Ctrl+Enter in a Form, and its shortcut is ignored. The second of a Result runs with Ctrl+Enter as well as its own. ilao keeps Ctrl+K, Ctrl+P, Ctrl+, and the keys for editing text, such as Ctrl+C and Ctrl+Backspace, for itself.

An Action goes on to its end after the user presses Esc, types or closes the launcher. From then on it can still store, copy, open, use `system`, and show a HUD or a Toast, but it can't change what the launcher shows (`push`, `pop`, `setQuery`, `openSettings`) or paste, since the user may be in another app. A Command run from Root Search still finishes its own work, but nothing it asks of the launcher happens, except its Toasts.

## Moving between Views

`Action.Push` is the usual way to show another View, and Esc goes back. `push(view)` does the same from code, such as after a request is answered, and `pop()` goes back, such as after a Form is saved.

```tsx
async function lookUp(word: string) {
  const response = await fetch(`https://api.dictionaryapi.dev/api/v2/entries/en/${encodeURIComponent(word)}`);
  push(<Detail title={word} markdown={response.ok ? await response.text() : "No definition."} />);
}

function Define() {
  const [word, setWord] = useState("");
  return (
    <List onSearchTextChange={setWord}>
      <List.Item
        title={`Define "${word}"`}
        actions={
          <ActionPanel>
            <Action title="Define" onAction={() => lookUp(word)} />
          </ActionPanel>
        }
      />
    </List>
  );
}
```

A View keeps the props it was pushed with, whatever the one beneath does. So keep what changes in its own state:

```tsx
function Note({ opened }: { opened: string }) {
  const [text, setText] = useState(opened);
  return (
    <Detail
      markdown={text}
      actions={
        <ActionPanel>
          <Action title="Add a Line" onAction={() => setText((before) => `${before}\n\nAnother line`)} />
        </ActionPanel>
      }
    />
  );
}
```

## Icons

| `type` | Draws | In a Manifest |
| --- | --- | --- |
| `symbol` | One of ilao's own, by its `symbol` name. | Yes |
| `emoji` | An `emoji`. | Yes |
| `brand` | A one-colour logo: its SVG `path` (24×24) and its `color`. | Yes |
| `image` | The image file at `path`. | Yes, a file in the Plugin's own folder |
| `file` | What Windows shows for the file at `path`. | No |
| `app` | An app's, by its `id` in the Start menu. | No |
| `letter` | A `letter` on a tile of a `color`. | No |

A Plugin without an `icon` shows the first letter of its name. The dev command copies only the Manifest and the code, so put an image the Manifest names into `%APPDATA%\dev.ilao.launcher\plugins\<id>` yourself.

**Symbols.** The `Symbol` type in `@ilao/api` lists them, and your editor completes them. Most are drawn from [Lucide](https://lucide.dev). In a list a symbol is white on a rounded tile of its `color`. Without one the tile takes the Plugin's `color`, and a Plugin without that gets one picked from its `id`. In the Action Panel the colour tints the symbol. Set `tile: false` for one that shows a state, such as whether a Reminder is done: it's then drawn by itself in its `color`, or in the Theme's muted text colour. Pick a `color` that stands out on light and dark Themes, since there's no tile behind it any more.

```tsx
const open: Icon = { type: "symbol", symbol: "circle", tile: false };
const done: Icon = { type: "symbol", symbol: "circleCheckFilled", color: "#238c57", tile: false };
const note: Icon = { type: "symbol", symbol: "note", color: "#b7791f" };
```

**Logos** are trademarks, so use one only for the service it names. [simple-icons](https://simpleicons.org) has many; import only the ones you use. One on a light colour is drawn dark instead of white.

A colour is written `#rgb` or `#rrggbb`. A symbol ilao doesn't know, or a colour that isn't hex, stops the Plugin from loading if it's in the Manifest, and anywhere else makes the View fail with a Toast naming it.

## Saving things

`storage` keeps the Plugin's own data across restarts, and no other Plugin can read it. `cache` is the same, for data the Plugin can get again: it's in a folder that may be cleared. Both have `get`, `set` and `remove`, and hold anything JSON can.

```tsx
interface Reminder {
  id: string;
  title: string;
  doneAt?: number;
}

function load(): Reminder[] {
  return storage.get<Reminder[]>("reminders") ?? [];
}

function tick(id: string) {
  storage.set(
    "reminders",
    load().map((reminder) => (reminder.id === id ? { ...reminder, doneAt: Date.now() } : reminder)),
  );
}
```

`get` gives `undefined` for what was never set, and always a copy, so changing it changes nothing until you `set` it. Each `set` writes everything the Plugin has stored, so it isn't for large data.

Variables outside your components last only until ilao closes, the Plugin is loaded again or it's [stopped](#when-something-goes-wrong).

The files are `%APPDATA%\dev.ilao.launcher\plugin-data\<id>\storage.json` and `%LOCALAPPDATA%\dev.ilao.launcher\plugin-cache\<id>\cache.json`.

## Settings

A Plugin declares its settings in its Manifest, and ilao shows them on the Plugin's page in Settings. Each has an `id`, a `title`, a `kind`, and perhaps a `description` and a `default`.

```json
"settings": [
  { "id": "greeting", "title": "Greeting", "kind": { "type": "text", "placeholder": "Hello" }, "default": "Hello" },
  { "id": "days", "title": "Keep For (Days)", "kind": { "type": "number", "min": 1, "max": 365 }, "default": 30 },
  { "id": "archived", "title": "Archive", "kind": { "type": "checkbox", "label": "Show archived notes" } },
  {
    "id": "sort",
    "title": "Sort By",
    "kind": {
      "type": "dropdown",
      "options": [
        { "value": "changed", "title": "Last Changed" },
        { "value": "title", "title": "Title" }
      ]
    },
    "default": "changed"
  },
  {
    "id": "token",
    "title": "Token",
    "description": "Made on github.com under Settings → Developer settings.",
    "kind": { "type": "password", "placeholder": "ghp_…" },
    "required": true
  }
]
```

| Kind | Value | Its own fields |
| --- | --- | --- |
| `text` | Text | `placeholder` |
| `password` | Text, hidden as it's typed | `placeholder` |
| `number` | A number | `min` and `max`, themselves allowed |
| `checkbox` | `true` or `false` | `label`, shown instead of the `description` |
| `dropdown` | The chosen option's `value` | `options`, each with a `value` and a `title` |

`settings()` gives an object with one value for each: what the user set, or else the `default`, or else empty, `false` or the first option. Read it when it's needed, not once at the start, since the user can change it at any time.

```tsx
interface Settings {
  greeting: string;
  days: number;
  archived: boolean;
  sort: "changed" | "title";
  token: string;
}

function greet() {
  hud(settings<Settings>().greeting);
}
```

**Passwords** are for secrets such as a token. Windows encrypts them for the user's account, and they're kept apart from the settings file. `settings()` gives `""` until the user sets one, or when it can't be decrypted, such as after moving to another PC. A password can't have a `default`.

**Required settings.** Mark a setting `required` when the Plugin can't work without it. If it's missing when the user opens one of the Plugin's Commands, ilao asks for it first, with its `description`, then goes on to the Command. A setting with a `default` is never asked for, and neither is a checkbox. Root Search doesn't ask, so a Plugin with `rootSearch` must still cope with it being empty there.

**`openSettings()`** opens the Plugin's page in Settings, such as from an Action shown when a service refuses the user's token. It leaves the View, and asks first if a Form has something entered. The user can also get there from any of the Plugin's Views with Ctrl+,.

```tsx
const refused = (
  <List.EmptyView
    title="GitHub doesn't accept your token"
    description="Press Enter to change it in Settings"
    icon={{ type: "symbol", symbol: "lock" }}
    actions={
      <ActionPanel>
        <Action title="Open Settings" icon={{ type: "symbol", symbol: "settings" }} onAction={openSettings} />
      </ActionPanel>
    }
  />
);
```

## Fetching from the web

With the `network` Permission, `fetch` sends a request. It's ilao's own and does less than a browser's: it takes a `method`, `headers` and a `body` of text, and answers with a `status`, `ok` for 200 to 299, `text()` and `json()`.

```tsx
interface Issue {
  title: string;
  html_url: string;
}

async function createIssue(repository: string, title: string): Promise<Issue> {
  const { token } = settings<{ token: string }>();
  const response = await fetch(`https://api.github.com/repos/${repository}/issues`, {
    method: "POST",
    headers: { Authorization: `Bearer ${token}`, "Content-Type": "application/json" },
    body: JSON.stringify({ title }),
  });
  if (!response.ok) throw new Error(`GitHub answered with ${response.status}`);
  return response.json<Issue>();
}
```

Any status is an answer. `fetch` rejects only when none came, such as without a connection or after 10 seconds. It can't be used while the Plugin is loading, only from a Command, a View, an Action or `rootSearch`.

A View that fetches in `useEffect` shows at once and is drawn again as answers change its state. Show what you saved last time meanwhile, so the user seldom waits:

```tsx
function Repositories() {
  const [names, setNames] = useState(() => cache.get<string[]>("names") ?? []);
  useEffect(() => {
    const refresh = async () => {
      const response = await fetch("https://api.github.com/users/octocat/repos");
      if (!response.ok) throw new Error(`GitHub answered with ${response.status}`);
      const fresh = (await response.json<{ name: string }[]>()).map(({ name }) => name);
      cache.set("names", fresh);
      setNames(fresh);
    };
    refresh();
  }, []);
  return (
    <List>
      {names.map((name) => (
        <List.Item key={name} title={name} />
      ))}
    </List>
  );
}
```

- Requests started together run side by side, up to 8 at a time. Typing and Actions still work meanwhile.
- Other code of the Plugin can run between a line that waits and the next. Set state from the previous value, such as `setCount((c) => c + 1)`, not from one read before the wait.
- Answers may come in another order than you asked, so make sure an older one doesn't replace a newer.
- An answer for a View that has closed changes nothing the user sees.
- If a request fails in an open View and you don't catch it, a Toast says so and the View stays as it was.

## Telling the user

**A Toast** is a small message inside the launcher. `showToast` takes a `style` (`working`, `done` or `problem`), a `title` and perhaps a `message`. Change those on the Toast it returns to turn it into its outcome:

```tsx
async function create() {
  const toast = showToast({ style: "working", title: "Creating issue…" });
  try {
    const response = await fetch("https://example.com/issues", { method: "POST" });
    toast.style = "done";
    toast.title = "Issue created";
    toast.message = await response.text();
  } catch (error) {
    toast.style = "problem";
    toast.title = "Couldn't create the issue";
    toast.message = String(error);
  }
}
```

- A `working` Toast stays while the user types, presses Esc or goes elsewhere, until it's changed. The others go away with the next key or click, and changing their text after that doesn't bring them back.
- If the launcher has closed by the time a Toast says `done` or `problem`, that shows as a HUD instead.
- A `working` Toast never stays forever. If what showed it fails, it turns into that failure, and if nothing is left running that could change it, it goes away.
- It can't be used while the Plugin is loading.

**A HUD** is a small message near the bottom of the screen, for when the launcher has done its job. `hud(message)` closes the launcher and shows it.

## The clipboard, files and Windows

| Function | Does | Needs |
| --- | --- | --- |
| `copy(text)` | Copies, with a HUD saying "Copied to Clipboard". Call `hud` as well to say something else. | `clipboard-write` |
| `paste(text)` | Pastes into the app the user was in. | `paste` |
| `readClipboard()` | Gives the text on the clipboard. | `clipboard-read` |
| `open(target)` | Opens a file, a folder, or an address with any scheme Windows handles. | `open` |
| `showInExplorer(path)` | Opens the folder holding a file or folder, with it selected. | `open` |
| `system(action)` | Does one of `lock`, `sleep`, `restart`, `shut-down`, `sign-out` and `empty-recycle-bin`, without asking. | `system` |

All but `readClipboard` close the launcher. They take effect once the code that called them has finished, so reading the clipboard straight after `copy` still gives the old text.

```tsx
function copyInCapitals() {
  const text = readClipboard();
  if (text === undefined) {
    showToast({ style: "problem", title: "There's no text to change" });
  } else {
    copy(text.toUpperCase());
  }
}

export default definePlugin({ commands: { "copy-in-capitals": copyInCapitals } });
```

`readClipboard` returns `undefined` when the clipboard holds something else, such as an image or files, and when the app that filled it asked to be kept out of clipboard history, as password managers do. It throws when another app keeps the clipboard busy for half a second. The history can't be read.

## Adding to Root Search

A Plugin with `"rootSearch": true` in its Manifest can add Results of its own to Root Search, beside its Commands. `rootSearch` gets what was typed and returns them, and `runAction` runs their Actions. These are plain objects, not components:

```tsx
const PAGES = [
  { uri: "display", title: "Display", searchTerms: ["monitor", "brightness"] },
  { uri: "sound", title: "Sound", searchTerms: ["volume"] },
];

export default definePlugin({
  rootSearch(query) {
    if (query.trim() === "") return [];
    return PAGES.map(
      (page): ResultSpec => ({
        id: page.uri,
        title: page.title,
        searchTerms: page.searchTerms,
        actions: [{ id: "open", title: "Open", icon: { type: "symbol", symbol: "externalLink" } }],
      }),
    );
  },
  runAction(resultId, actionId) {
    if (actionId === "open") open(`ms-settings:${resultId}`);
  },
});
```

| Field | |
| --- | --- |
| `id` | Keep it the same between searches, since ilao remembers what the user picks by it. |
| `title`, `subtitle`, `icon`, `accessories`, `done` | As for a `List.Item`. |
| `actions` | Each with an `id` and a `title`, and perhaps an `icon`, a `shortcut` and a `confirm`. |
| `searchTerms` | Other words it's found by, such as "wifi" for "Wi-Fi". |
| `ranking` | `"byTitle"`, the default: ilao matches it to what was typed and ranks it by how often the user picks it. `"fromQuery"`: you matched it, and it's shown first; with nothing typed, in a Section above Favorites. `"last"`: shown after everything but Fallback Commands. |
| `completion` | What Tab puts in the search box. |
| `answer`, `conversion` | Draw it as a large card. See below. |

With `byTitle`, return everything you have and let ilao match it, as above. `rootSearch` also runs with nothing typed.

It runs on every key, so be quick. What isn't there within 8 ms is added below the selected row, so nothing moves under the user's hands. It may be `async`; its second argument has a `signal` whose `aborted` turns `true` once the user has typed on:

```tsx
export default definePlugin({
  async rootSearch(query, { signal }) {
    if (query.length < 3) return [];
    const response = await fetch(`https://example.com/search?q=${encodeURIComponent(query)}`);
    if (signal.aborted || !response.ok) return [];
    const titles = await response.json<string[]>();
    return titles.map((title): ResultSpec => ({ id: title, title, ranking: "fromQuery" }));
  },
});
```

**Answers.** A Result with `answer: true` is drawn as a large card, the way the calculator answers `2+2`: its `subtitle` (what was asked) on the left and its `title` (the answer) on the right. A `text` Accessory goes small beneath, such as where the numbers came from. For a conversion, `conversion` draws each side with its name beneath: `asked`, which may be left out, and `answer`. Each is a `measure`, or `money` with an ISO code as its `currency`, which is written the user's own way. Give an answer `ranking: "fromQuery"`.

```tsx
const length: ResultSpec = {
  id: "length",
  title: "5.08 cm",
  subtitle: "2 in",
  answer: true,
  ranking: "fromQuery",
  conversion: {
    asked: { type: "measure", text: "2 in", unit: "Inches" },
    answer: { type: "measure", text: "5.08 cm", unit: "Centimeters" },
  },
};

const price: ResultSpec = {
  id: "price",
  title: "₱128.35",
  answer: true,
  ranking: "fromQuery",
  conversion: { answer: { type: "money", amount: 128.35, currency: "PHP" } },
};
```

## What a Plugin can't do

- **Draw its own interface.** No HTML or CSS, and no colours beyond those of icons and tags. Views are the four kinds above.
- **Use Node, Bun or a browser.** There's no `fs`, `process`, `window` or `document`, nor `setTimeout`, `setInterval`, `console`, `URL`, `Intl`, `crypto` or `structuredClone`. The language itself is there, with `Date`, `Math`, `JSON`, `RegExp` and promises. An npm package works if it's plain JavaScript that needs none of those.
- **Read or write files.** A `Form.FilePicker` gives paths, and they can be opened or shown as an image or icon, but not read.
- **Run programs,** beyond opening a file the way Windows would.
- **Work in the background.** It runs when the user does something or an answer comes, not on a schedule.
- **See what the user has selected** in another app, the clipboard's history, or other Plugins' data.
- **Sign in through the browser (OAuth).** Ask for a token in a `password` setting instead.
- **Stream an answer, or read its headers.** An answer comes as a whole, as text.
- **Run Raycast extensions.** The components are named alike where they fit, but the rest differs.

## When something goes wrong

If a Command, an Action or a View throws, a Toast shows the message, so write errors the user can understand. It also goes to `%APPDATA%\dev.ilao.launcher\logs\ilao.log`. There's no `console`; to look at a value while you work, show it in a Toast.

ilao stops a Plugin that:

- works for more than 5 seconds on one thing, or 1 second in `rootSearch`. Waiting for an answer doesn't count.
- uses more than 64 MB of memory.

It starts afresh the next time it's needed, with its variables gone and its `storage` intact.
