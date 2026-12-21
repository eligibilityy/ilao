# Writing a Plugin

Everything you can do in ilao comes from a Plugin, including the parts that ship with it. This guide walks you through making a small one, then goes over the rest of the API.

> A Plugin written for `apiVersion` 1 keeps working when ilao updates. If something in the API has to change or go away, that comes with `apiVersion` 2, and ilao runs both for at least a year.

## How a Plugin works

When you open ilao, you land in **Root Search**, the search box that finds everything. You can add commands via Plugins. Some Commands do their job right away, like locking the screen. Others open a `View`, which can be a list, a grid, a page of text or a form.

You write Plugins in TypeScript and describe Views with JSX. If you've used React, it will look familiar, but it isn't React. You get `useState` and `useEffect`, and there's no HTML. ilao draws everything itself, so your Plugin matches the user's Theme and works with the keyboard without any extra code.

Two more words come up a lot. A row in a list is called a `Result`, and the things you can do with it are its `Actions`. Enter runs the first `Action` and Ctrl+Enter runs the second. Ctrl+K opens the Action Panel, where the user can see all of them.

## Your first Plugin

Let's make a Plugin that keeps a list of links to read later. You'll need [Bun](https://bun.sh) and a running copy of ilao.

Make a folder called `reading-list` anywhere on your PC. It needs four files.

The first is `manifest.json`, which tells ilao what your Plugin is called and what it offers:

```json first-plugin/manifest.json
{
  "$schema": "./node_modules/@ilao/api/manifest.schema.json",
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

Next is `package.json`, which brings in the API and its two commands:

```json package.json
{
  "name": "reading-list",
  "private": true,
  "version": "0.1.0",
  "type": "module",
  "scripts": { "dev": "ilao-dev", "publish": "ilao-publish" },
  "dependencies": { "@ilao/api": "0.3.0" },
  "devDependencies": { "typescript": "6.0.3" }
}
```

Then `tsconfig.json`, so that your editor understands the JSX:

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

The last one is the Plugin itself, in `src/index.tsx`. Notice that the key in `commands` at the bottom is the same as the Command's `id` in the Manifest. That's how ilao knows what to run.

```tsx first-plugin/src/index.tsx
import {
  Action,
  ActionPanel,
  Form,
  List,
  definePlugin,
  pop,
  showToast,
  storage,
  useState,
} from "@ilao/api";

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
              if (!/^https?:\/\//.test(url))
                return setError("Enter an address starting with https://");
              onAdd({
                url,
                title: String(values.title).trim() || url,
                read: false,
              });
              pop();
            }}
          />
        </ActionPanel>
      }
    >
      <Form.TextField
        id="url"
        title="Address"
        placeholder="https://…"
        error={error}
      />
      <Form.TextField
        id="title"
        title="Title"
        placeholder="The address, if left empty"
      />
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
                onAction={() =>
                  update((all) =>
                    all.map((link) =>
                      link.url === url ? { ...link, read: !read } : link,
                    ),
                  )
                }
              />
              {addLink}
              <Action
                title="Remove Link"
                style="destructive"
                icon={{ type: "symbol", symbol: "trash" }}
                shortcut={{ ctrl: true, shift: true, alt: false, key: "X" }}
                confirm={{
                  title: `Remove "${title}"?`,
                  confirmTitle: "Remove",
                }}
                onAction={() =>
                  update((all) => all.filter((link) => link.url !== url))
                }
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

In the `reading-list` folder, install the API and start the dev command:

```sh
bun install
bun run dev
```

Now open ilao and type `read` followed by a space. Your list is empty, so press Enter to add a link, fill in the Form and press Ctrl+Enter to save it. Leave the dev command running while you work, and ilao will reload the Plugin every time you save a file.

If you want to check your types, run `bunx tsc --noEmit` in the Plugin's folder. When you're ready for something bigger, have a look at the [Reminders](../plugins/reminders) and [Notes](../plugins/notes) Plugins that come with ilao, or [GitHub](https://github.com/getilao/store/tree/main/plugins/github) in the Store.

To keep the rest of the examples short, they leave out `import { … } from "@ilao/api"`.

## The dev command

`bun run dev` puts a bundled copy of your Plugin in `%APPDATA%\dev.ilao.launcher\plugins\<id>`, and updates it whenever you change `src/`, `manifest.json` or an image the Manifest uses. ilao sees the change and reloads the Plugin. If one of its Views is open, it starts over and loses its state, but anything in `storage` is safe.

If your code doesn't build, you'll see why in the terminal. If it builds but ilao can't load it, you'll get a Windows notification instead. In both cases the last working version keeps running.

You can also use this to change a Plugin that comes with ilao, because a Plugin in that folder replaces the built-in one with the same `id`. To remove a Plugin, delete its folder. ilao notices, and keeps what the Plugin stored in case you put it back.

You can set `ILAO_PLUGINS_FOLDER` if you want the bundle to go somewhere else.

## The Manifest

You only have to fill in `id`, `name` and `apiVersion`. Watch out for typos, because ilao won't load a Manifest that has a field it doesn't recognize.

| Field           |                                                                                                                             |
| --------------- | --------------------------------------------------------------------------------------------------------------------------- |
| `id`            | Can have letters, digits, `.`, `-` and `_`, but can't start with `.`. The Store only takes lowercase letters, digits and `-`. |
| `name`          | The name people see.                                                                                                        |
| `apiVersion`    | Always `1` for now.                                                                                                         |
| `description`   | A short sentence about the Plugin, shown in Settings.                                                                       |
| `author`        | Your GitHub username. Only the Store needs it.                                                                             |
| `license`       | Your Plugin's license, such as `"MIT"`. Only the Store needs it.                                                           |
| `icon`, `color` | Used for any Command or Result without an icon of its own. See [Icons](#icons).                                             |
| `commands`      | See [Commands](#commands).                                                                                                  |
| `fallbacks`     | See [Fallback Commands](#fallback-commands).                                                                                |
| `permissions`   | See [Permissions](#permissions).                                                                                            |
| `settings`      | See [Settings](#settings).                                                                                                  |
| `rootSearch`    | Set it to `true` to add your own Results to [Root Search](#adding-to-root-search).                                          |
| `bangs`         | Set it to `true` to handle text typed after a `!`. Only one Plugin can do this, and the built-in Bangs Plugin already does. |

## Permissions

Some parts of the API only work if you list a Permission for them in the Manifest. If you forget one, the call throws an error that names the missing Permission.

None of your code runs until the user approves the Permissions you list. ilao asks the next time it's opened after your Plugin lands in the plugins folder. If you add a Permission later, your Plugin stops until the user approves that one too. Changing only your code never asks again, and a Plugin with no Permissions starts right away. The answers are in `settings.json`, under `approved` and `keptOff`.

| Permission        | What you can use with it                                        |
| ----------------- | --------------------------------------------------------------- |
| `network`         | `fetch`                                                         |
| `open`            | `open`, `showInExplorer`, `Action.Open`, `Action.OpenInBrowser` |
| `clipboard-write` | `copy`, `Action.CopyToClipboard`                                |
| `clipboard-read`  | `readClipboard`                                                 |
| `paste`           | `paste`, `Action.Paste`                                         |
| `system`          | `system`, `setVolume`                                           |
| `selected-text`   | `selectedText`                                                  |
| `run-process`     | Nothing yet.                                                    |

## Commands

You list your Commands in the Manifest:

```json
"commands": [
  { "id": "notes", "title": "Notes", "mode": "view", "keyword": "notes" },
  {
    "id": "clear-notes",
    "title": "Delete All Notes",
    "confirm": { "title": "Delete all notes?", "message": "They can't be brought back.", "confirmTitle": "Delete" },
    "style": "destructive"
  }
]
```

| Field          |                                                                                                                                                                                         |
| -------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `id`, `title`  | Every Command needs both.                                                                                                                                                               |
| `description`  | A short sentence about the Command, shown in Settings.                                                                                                                                  |
| `mode`         | Use `"view"` if the Command opens a View. The default is `"no-view"`, which runs a function.                                                                                            |
| `keyword`      | A shortcut for a `view` Command, or one with [Arguments](#arguments). The user types it and a space, and whatever they type next goes into the View's search box or the first Argument. |
| `icon`         | If you leave it out, the Command gets the Plugin's icon.                                                                                                                                |
| `arguments`    | Boxes the user fills in before a `no-view` Command runs. See [Arguments](#arguments).                                                                                                   |
| `selectedText` | Set it to `true` if the Command uses the text the user selected in another app. See [Selected Text](#selected-text).                                                                    |
| `confirm`      | Asks the user before a `no-view` Command runs. Give it a `title`, a `confirmTitle` for the button and, if you like, a `message`.                                                        |
| `style`        | `destructive` if the Command deletes or loses something, which draws its `confirm` button in red.                                                                                       |

Then you write the code for each one. A `view` Command is a component that returns a `List`, `Grid`, `Detail` or `Form`. A `no-view` Command is a plain function, and it can be `async`.

```tsx
function Notes() {
  return <List />;
}

function clearNotes() {
  storage.remove("notes");
  hud("Notes deleted");
}

export default definePlugin({
  commands: { notes: Notes, "clear-notes": clearNotes },
});
```

People can find your Commands by typing the Plugin's `name`, so you don't have to repeat it in every title. "My Issues" is enough. It doesn't have to be "GitHub Issues".

### Arguments

A `no-view` Command can ask for up to three things before it runs. When it's selected in Root Search, a box for each one shows beside the search text, and Tab moves between them.

```json
"commands": [
  {
    "id": "set-volume",
    "title": "Set Volume",
    "keyword": "vol",
    "arguments": [
      { "id": "level", "title": "Level", "required": true },
      {
        "id": "device",
        "title": "Device",
        "kind": {
          "type": "dropdown",
          "options": [
            { "value": "speakers", "title": "Speakers" },
            { "value": "headphones", "title": "Headphones" }
          ]
        }
      }
    ]
  }
]
```

An Argument is a text box unless you give it a `kind`. The `title` shows in the box until it's filled in. The Command doesn't run while a `required` one is empty. Instead, ilao takes the user to that box.

Your function gets what was typed as its second value, by `id`. Everything is a string, and an optional Argument that was left empty is `undefined`.

```tsx
async function setVolume(query: string, { level, device }: ArgumentValues) {
  hud(`Volume set to ${level} on ${device ?? "every device"}`);
}
```

With a keyword, the user can type `vol 40` and press Enter. If the user gives the Command a Hotkey, ilao opens at the first required Argument, or runs the Command right away when none is required. A Fallback Command with the same `id` puts the typed text in the first Argument.

### Selected Text

A Command can use the text the user has selected in the app they were in. Set `selectedText` on the Command and list the `selected-text` Permission:

```json
"commands": [{ "id": "count-words", "title": "Count Words", "selectedText": true }],
"permissions": ["selected-text"]
```

ilao reads the text just before your Command starts, so `selectedText()` has it right away. It works in a View too.

```tsx
function countWords() {
  const text = selectedText();
  hud(text ? `${text.trim().split(/\s+/).length} words` : "No text selected");
}
```

It returns `undefined` when nothing is selected, when ilao can't read the app, and always for password boxes. It also does when the user typed text for the Command with a keyword or a Fallback Command, because what they typed wins. The text is as it was when the Command started, and the next Command that uses Selected Text replaces it. So call `selectedText()` first, before any `await`.

### Fallback Commands

Fallback Commands show up at the bottom of Root Search, whatever the user types. They're good for things like "Save as Note", where the typed text is what you want to work with. ilao puts that text where you write `{query}` in the `title`.

```json
"fallbacks": [{ "id": "save-as-note", "title": "Save as Note \"{query}\"" }]
```

You can give a Fallback Command an `icon`. If it only makes sense for one word, like looking up a definition, add `"singleWord": true`.

When the `id` matches one of your `view` Commands, ilao opens that View with the text already in the search box. Otherwise it calls the function with that `id` in `definePlugin` and passes it the text, which also fills the first Argument if the Command has any. That Argument has to be a text box. You don't have to list that function under `commands` in the Manifest. If you don't, it only shows up as a fallback.

## Lists

Most Views are lists, and a simple one looks like this:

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

These are the props for `List`, and you can leave out any of them:

| Prop                   |                                                                                    |
| ---------------------- | ---------------------------------------------------------------------------------- |
| `searchBarPlaceholder` | The text in the empty search box. If you leave it out, that's the Command's title. |
| `searchBarAccessory`   | A [filter dropdown](#filter-dropdown) next to the search box.                      |
| `onSearchTextChange`   | Called when the user types. See [Searching](#searching).                           |
| `isShowingDetail`      | Shows the selected Item's `detail` next to the list.                               |
| `isLoading`            | Turns the loading bar on or off. See [Loading](#loading).                          |

A `List.Item` only needs a `title`:

| Prop                |                                                                                                                           |
| ------------------- | ------------------------------------------------------------------------------------------------------------------------- |
| `title`, `subtitle` | The subtitle comes after the title in a muted colour.                                                                     |
| `icon`              | If you leave it out, the Item gets the Plugin's icon.                                                                     |
| `accessories`       | Extra information on the right side of the row. See [Accessories](#accessories).                                          |
| `done`              | Crosses out the title.                                                                                                    |
| `actions`           | An `ActionPanel`. See [Actions](#actions).                                                                                |
| `detail`            | A `List.Item.Detail`.                                                                                                     |
| `id`                | Has to be different for every Item. If you leave it out, ilao uses the `key`, or the Item's position if there's no `key`. |

Use `List.Section` to group Items under a `title`. You don't need to check for empty Sections, because ilao hides them.

`List.EmptyView` is what people see when there's nothing to show. Give it a `title`, and add a `description`, `icon` and `actions` if they help. It waits until the View has finished loading.

### Searching

ilao searches the titles for you. If you want to search something else, such as the text of a note, pass `onSearchTextChange` and filter the Items yourself. ilao then shows every Item you return.

```tsx
const NOTES = ["Buy milk #home", "Plan the trip #travel"];

function Notes() {
  const [search, setSearch] = useState("");
  const words = search.toLowerCase().split(/\s+/);
  const shown = NOTES.filter((note) =>
    words.every((word) => note.toLowerCase().includes(word)),
  );
  return (
    <List onSearchTextChange={setSearch}>
      {shown.map((note) => (
        <List.Item key={note} title={note} />
      ))}
    </List>
  );
}
```

To open the View with something already in the search box, pass it as `defaultSearchText`. Text the user typed for the Command wins over it. Later, you can change what's in the search box with `setQuery(text)`. For example, you could clear it after the user adds something.

### Accessories

There are five kinds of Accessory. `text` is muted text, `tag` is a small label, and `keys` shows key caps. `state` is a switch that's on or off. `countdown` counts down to a time, which you give in milliseconds since 1970.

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

### Detail pane

Sometimes a title isn't enough to tell Items apart. Turn on `isShowingDetail` and give each Item a `List.Item.Detail`, and ilao shows it next to the list. It takes the same `markdown` and `metadata` as a [`Detail`](#details). An entry of the `metadata` can have an `icon`, shown before its text. There's less room for the list this way, so subtitles and Accessories are hidden.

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

### Filter dropdown

You can put a dropdown next to the search box of a `List` or `Grid`, for example to switch between open and closed issues. The user can open it with Ctrl+P. ilao only tells you what they picked, so you still have to filter the Items.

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
      {ISSUES.filter((issue) => state === "all" || issue.state === state).map(
        (issue) => (
          <List.Item key={issue.title} title={issue.title} />
        ),
      )}
    </List>
  );
}
```

| Prop           |                                                                                                                                                 |
| -------------- | ----------------------------------------------------------------------------------------------------------------------------------------------- |
| `onChange`     | Called when the user picks something. It's also called when the View opens and when the chosen Item goes away, unless `value` is already right. |
| `value`        | The chosen value, if you keep it in state.                                                                                                      |
| `defaultValue` | What's chosen at the start. If you leave it out, that's the first Item.                                                                         |
| `storeValue`   | Remembers the choice after a restart. A remembered choice wins over `value` and `defaultValue` when the View opens.                             |

### Loading

You usually don't have to think about the loading bar. ilao shows it when a request from the open View takes longer than 150 ms. If you'd rather decide yourself, set `isLoading` on the `List`, `Grid`, `Detail` or `Form`.

## Grids

Use a `Grid` when pictures matter more than text. It works like a `List`, with the same props except `isShowingDetail`. You can also set `columns` to anything from 1 to 12, and you get 5 if you don't. `Grid.Section`, `Grid.EmptyView` and `Grid.Dropdown` work the same way as they do in a `List`.

Each `Grid.Item` needs a `title` and some `content`, which is either an [icon](#icons) or the path of an image. It can also have a `subtitle`, an `id` and `actions`.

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
        <Grid.Item
          title="A picture"
          content={{ source: "C:\\Pictures\\cat.png" }}
        />
      </Grid.Section>
    </Grid>
  );
}
```

## Details

A `Detail` is a full page of Markdown:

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

You only need the `markdown`. If you add a `title`, it shows up in the Action Panel.

Not all of Markdown works here. HTML isn't drawn, and images have to be files on the user's PC. Links to web pages open in the browser when the user clicks them, or moves to one with Tab and presses Enter. Other links are drawn as plain text. To start a new line without starting a new paragraph, end the line with two spaces.

## Forms

Here's a Form with a few fields and a check on the title:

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
              storage.set("reminder", {
                title,
                due: values.due,
                priority: values.priority,
              });
              hud("Reminder added");
            }}
          />
        </ActionPanel>
      }
    >
      <Form.TextField
        id="title"
        title="Title"
        placeholder="Buy milk"
        error={error}
      />
      <Form.DatePicker id="due" title="Due" />
      <Form.Dropdown id="priority" title="Priority" defaultValue="">
        <Form.Dropdown.Item value="" title="None" />
        <Form.Dropdown.Item value="high" title="High" />
      </Form.Dropdown>
    </Form>
  );
}
```

Make `Action.SubmitForm` the first Action. It runs when the user presses Ctrl+Enter, and your `onSubmit` gets the value of each field by its `id`. If something's wrong, set an `error` on the field and don't save. The Form's own `title` is shown in place of the Command's.

Every field needs an `id` and a `title`, and can have a `defaultValue` and an `error`. ilao keeps track of what the user types, so you don't need state for that.

| Field              | What you get                      | Other props                         |
| ------------------ | --------------------------------- | ----------------------------------- |
| `Form.TextField`   | Text                              | `placeholder`                       |
| `Form.TextArea`    | Text with line breaks             | `placeholder`                       |
| `Form.Dropdown`    | The `value` of the chosen Item    | Put `Form.Dropdown.Item`s inside it |
| `Form.Checkbox`    | `true` or `false`                 | `label`                             |
| `Form.DatePicker`  | A date like `2026-12-31`, or `""` |                                     |
| `Form.FilePicker`  | A list of paths                   | `multiple`, `folders`               |
| `Form.HotkeyField` | Keys like `Ctrl+Shift+K`, or `""` |                                     |

```tsx
const form = (
  <Form>
    <Form.TextArea id="notes" title="Notes" placeholder="Anything else" />
    <Form.Checkbox
      id="pinned"
      title="Pin"
      label="Keep at the top"
      defaultValue={true}
    />
    <Form.FilePicker id="files" title="Files" multiple />
    <Form.FilePicker id="folder" title="Folder" folders />
    <Form.HotkeyField id="hotkey" title="Hotkey" />
  </Form>
);
```

If the only field is a `Form.TextArea`, it fills the whole launcher and its title is hidden. That's handy for writing something long.

`Form.HotkeyField` tells you which keys the user pressed, but a Plugin can't make those keys do anything in Windows.

You don't have to worry about people losing their work. If they press Esc after typing something, ilao asks before closing the Form. `pop()` doesn't ask, so only call it once you've saved.

## Actions

Actions go inside an `ActionPanel`:

```tsx
const actions = (
  <ActionPanel>
    <Action.Open title="Open Log" target="C:\logs\today.txt" />
    <Action
      title="Delete Log"
      style="destructive"
      icon={{ type: "symbol", symbol: "trash" }}
      shortcut={{ ctrl: true, shift: true, alt: false, key: "X" }}
      confirm={{
        title: "Delete the log?",
        message: "It can't be brought back.",
        confirmTitle: "Delete",
      }}
      onAction={() => storage.remove("log")}
    />
  </ActionPanel>
);
```

An `Action` needs a `title` and an `onAction`, which can be `async`. You can also give it a `shortcut`, and a `confirm` if it does something that can't be undone. Please give it an `icon` too, since every Action in ilao has one. Without one there's a gap where the icon would be.

Add `style="destructive"` if the Action deletes or loses something (the default is `normal`). That draws it in red, in the Theme's `danger` colour, and the button in its `confirm` question too. It doesn't ask anything by itself, so add a `confirm` as well if there's no way back.

When there are more than a few Actions, group them with `ActionPanel.Section`. ilao draws a line between the groups:

```tsx
const grouped = (
  <ActionPanel>
    <ActionPanel.Section>
      <Action.OpenInBrowser url="https://example.com" />
    </ActionPanel.Section>
    <ActionPanel.Section>
      <Action.CopyToClipboard title="Copy Link" content="https://example.com" />
    </ActionPanel.Section>
    <ActionPanel.Section>
      <Action
        title="Delete Link"
        style="destructive"
        icon={{ type: "symbol", symbol: "trash" }}
        onAction={() => storage.remove("link")}
      />
    </ActionPanel.Section>
  </ActionPanel>
);
```

ilao's own Plugins put the main Actions first, then copying, then things like pinning and archiving, and what deletes last. A section can have a `title`, but most are clear without one. The first two Actions still run with Enter and Ctrl+Enter, whichever sections they're in. ilao's own Actions, such as Add to Favorites, always come last in a group of their own.

For common jobs you can use one of these. They all come with a title and an icon, except `Action.Push`, which needs a title from you.

| Action                   |                                                                                                              |
| ------------------------ | ------------------------------------------------------------------------------------------------------------ |
| `Action.OpenInBrowser`   | Opens `url`. It only accepts `http` and `https`, so it's the safe choice for addresses you got from the web. |
| `Action.Open`            | Opens `target`, which can be a file, a folder or any address Windows knows how to open.                      |
| `Action.CopyToClipboard` | Copies `content`.                                                                                            |
| `Action.Paste`           | Pastes `content` into the app the user came from.                                                            |
| `Action.Push`            | Opens another View, which you pass as `target`.                                                              |
| `Action.SubmitForm`      | Gives you a Form's values in `onSubmit`.                                                                     |

There's no point in giving the first Action a shortcut, since Enter already runs it and ilao ignores any other. ilao also keeps Ctrl+K, Ctrl+P, Ctrl+, and Shift+Esc, and the usual text editing shortcuts for itself, as well as Ctrl and Alt with the up and down arrows.

An Action keeps going even if the user leaves the View or closes the launcher. By then they may be doing something else, so it can no longer paste or call `push`, `pop`, `setQuery` or `openSettings`.

## Moving between Views

Most of the time, `Action.Push` is all you need to open another View, and Esc takes the user back. When you have to wait for something first, call `push(view)` yourself. `pop()` goes back.

```tsx
async function lookUp(word: string) {
  const response = await fetch(
    `https://api.dictionaryapi.dev/api/v2/entries/en/${encodeURIComponent(word)}`,
  );
  push(
    <Detail
      title={word}
      markdown={response.ok ? await response.text() : "No definition."}
    />,
  );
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

A View that you push keeps the props it started with, even if the View under it changes. If something in it needs to change, keep that in its own state.

## Icons

An icon is an object with a `type`:

```tsx
const open: Icon = { type: "symbol", symbol: "circle", tile: false };
const done: Icon = {
  type: "symbol",
  symbol: "circleCheckFilled",
  color: "#238c57",
  tile: false,
};
const note: Icon = { type: "symbol", symbol: "note", color: "#b7791f" };
```

| `type`   | What it looks like                                 | Works in a Manifest                 |
| -------- | -------------------------------------------------- | ----------------------------------- |
| `symbol` | One of ilao's own symbols.                         | Yes                                 |
| `emoji`  | An `emoji`.                                        | Yes                                 |
| `brand`  | A logo, from a 24×24 SVG `path` and a `color`.     | Yes                                 |
| `image`  | The image at `path`.                               | Yes, if it's in the Plugin's folder |
| `file`   | The icon Windows shows for the file at `path`.     | No                                  |
| `app`    | The icon of an app, by its `id` in the Start menu. | No                                  |
| `letter` | A `letter` on a tile with a `color`.               | No                                  |
| `color`  | A plain tile of `color`.                           | No                                  |

Your editor will suggest the symbols as you type, or you can look at the `Symbol` type. Symbols are drawn in white on a coloured tile. The tile uses the symbol's `color`, or the Plugin's if it has none. Add `tile: false` if you want just the symbol in that colour, which works well for things like done and not done.

Write colours as `#rgb` or `#rrggbb`.

If you need a logo, [simple-icons](https://simpleicons.org) has plenty. They're trademarks, so only use one for the service it belongs to.

If your Manifest uses an image, put it in your Plugin's folder and the dev command copies it along. ilao remembers a picture by its path for up to a day, so if you change one, give it a new name to see it right away.

## Saving things

Use `storage` for anything the user would be upset to lose. Use `cache` for things you can download again, because that folder may be cleared. They work the same way, with `get`, `set` and `remove`, and can hold anything you can write as JSON.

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
    load().map((reminder) =>
      reminder.id === id ? { ...reminder, doneAt: Date.now() } : reminder,
    ),
  );
}
```

If nothing has been saved, `get` returns `undefined`. What it does return is a copy, so remember to call `set` after changing it. Every `set` writes the whole file again, so this isn't the place for a lot of data.

If you want to look at the files, they're at `%APPDATA%\dev.ilao.launcher\plugin-data\<id>\storage.json` and `%LOCALAPPDATA%\dev.ilao.launcher\plugin-cache\<id>\cache.json`.

## Settings

If you list settings in your Manifest, ilao makes a page for them in Settings. Here's one of each kind:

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

| Kind       | What you get                     | Extra fields  |
| ---------- | -------------------------------- | ------------- |
| `text`     | Text                             | `placeholder` |
| `password` | Text                             | `placeholder` |
| `number`   | A number                         | `min`, `max`  |
| `checkbox` | `true` or `false`                | `label`       |
| `dropdown` | The `value` of the chosen option | `options`     |

Call `settings()` to get all the values as one object. If the user hasn't changed a setting, you get its `default`. If it has no `default`, you get `""`, `false` or the first option. The user can change settings while your Plugin is running, so call `settings()` when you need a value and don't hold on to it.

Use `password` for tokens and other secrets. Windows encrypts them for the user's account. If one can't be decrypted, for example on a new PC, you get `""`. Passwords can't have a `default`.

Add `"required": true` to a setting your Plugin can't work without. If it's missing, ilao asks for it before opening any of your Commands. It never asks for checkboxes or for settings with a `default`. It also doesn't ask in Root Search, so if you use `rootSearch`, be ready for an empty value.

`openSettings()` takes the user to your Plugin's page in Settings. It's a good thing to offer when a service turns down their token.

## Fetching from the web

With the `network` Permission, you can call `fetch`. It's a smaller version of the one in browsers. You can set the `method`, `headers` and a text `body`, and the response has `status`, `ok`, `text()` and `json()`.

```tsx
interface Issue {
  title: string;
  html_url: string;
}

async function createIssue(repository: string, title: string): Promise<Issue> {
  const { token } = settings<{ token: string }>();
  const response = await fetch(
    `https://api.github.com/repos/${repository}/issues`,
    {
      method: "POST",
      headers: {
        Authorization: `Bearer ${token}`,
        "Content-Type": "application/json",
      },
      body: JSON.stringify({ title }),
    },
  );
  if (!response.ok) throw new Error(`GitHub answered with ${response.status}`);
  return response.json<Issue>();
}
```

As in a browser, a status like 404 doesn't throw, so check `ok`. You only get an error when there's no answer at all, for example after 10 seconds of waiting. You can't call `fetch` while the Plugin is still loading.

Nobody likes to stare at an empty list. Show what you saved last time, and fetch the new version in `useEffect`:

```tsx
function Repositories() {
  const [names, setNames] = useState(() => cache.get<string[]>("names") ?? []);
  useEffect(() => {
    const refresh = async () => {
      const response = await fetch(
        "https://api.github.com/users/octocat/repos",
      );
      if (!response.ok)
        throw new Error(`GitHub answered with ${response.status}`);
      const fresh = (await response.json<{ name: string }[]>()).map(
        ({ name }) => name,
      );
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

You can have up to 8 requests going at once, but they won't always come back in the order you sent them. State can also change while you wait, so update it from the previous value, as in `setCount((c) => c + 1)`.

If a request fails and you don't catch the error, ilao shows it in a Toast and leaves the View as it was.

## Telling the user

A Toast is a small message inside the launcher. Its `style` is `working`, `done` or `problem`. `showToast` gives the Toast back to you, so you can start with `working` and change it when you know how things went:

```tsx
async function create() {
  const toast = showToast({ style: "working", title: "Creating issue…" });
  try {
    const response = await fetch("https://example.com/issues", {
      method: "POST",
    });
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

A `working` Toast stays until you change it. If your code fails, or finishes without changing it, ilao takes care of it for you. The other two go away when the user presses a key or clicks.

If the launcher is already closed when a Toast changes to `done` or `problem`, the user sees a HUD instead, which is a message near the bottom of the screen. You can show one yourself with `hud(message)`, which also closes the launcher.

Like `fetch`, `showToast` doesn't work while the Plugin is loading.

## The clipboard, files and Windows

| Function               |                                                                                                                                                                                                 |
| ---------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `copy(text)`           | Copies text and shows "Copied to Clipboard". If you want a different message, call `hud` as well.                                                                                               |
| `paste(text)`          | Pastes into the app the user came from.                                                                                                                                                         |
| `readClipboard()`      | Returns the text on the clipboard.                                                                                                                                                              |
| `open(target)`         | Opens a file, a folder or any address Windows knows how to open.                                                                                                                                |
| `showInExplorer(path)` | Opens the folder a file is in, with the file selected.                                                                                                                                          |
| `system(action)`       | Does `lock`, `sleep`, `restart`, `shut-down`, `sign-out`, `empty-recycle-bin`, `play-pause`, `next-track`, `previous-track`, `volume-up`, `volume-down` or `toggle-mute`. It doesn't ask first. |
| `setVolume(level)`     | Sets the PC's volume, from 0 to 100, and unmutes it unless it's 0. Any other number throws an error.                                                                                            |

All of these close the launcher except `readClipboard`. They also wait until your code has finished, so if you call `copy` and then `readClipboard`, you'll still get the old text.

```tsx
function copyInCapitals() {
  const text = readClipboard();
  if (text === undefined) {
    showToast({ style: "problem", title: "There's no text to change" });
  } else {
    copy(text.toUpperCase());
  }
}

export default definePlugin({
  commands: { "copy-in-capitals": copyInCapitals },
});
```

You get `undefined` from `readClipboard` if there's no text on the clipboard, or if it came from a password manager that asked for it to stay private. If another app is holding on to the clipboard, you get an error.

## Adding to Root Search

Your Plugin can put its own Results in Root Search, next to its Commands. Set `"rootSearch": true` in the Manifest, then return the Results from `rootSearch`. They're plain objects here, not JSX, and their Actions run through `runAction`.

```tsx
const PAGES = [
  { uri: "display", title: "Display", searchTerms: ["monitor", "brightness"] },
  { uri: "sound", title: "Sound", searchTerms: ["volume"] },
];

export default definePlugin({
  rootSearch(query) {
    if (query.trim() === "") return [];
    return PAGES.map((page): ResultSpec => ({
      id: page.uri,
      title: page.title,
      searchTerms: page.searchTerms,
      actions: [
        {
          id: "open",
          title: "Open",
          icon: { type: "symbol", symbol: "externalLink" },
        },
      ],
    }));
  },
  runAction(resultId, actionId) {
    if (actionId === "open") open(`ms-settings:${resultId}`);
  },
});
```

| Field                                              |                                                                                                                                                                                                |
| -------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `id`                                               | Keep it the same every time, because ilao uses it to remember what the user picks.                                                                                                             |
| `title`, `subtitle`, `icon`, `accessories`, `done` | The same as for a `List.Item`.                                                                                                                                                                 |
| `actions`                                          | Each one needs an `id` and a `title`, and can have an `icon`, a `shortcut`, a `confirm` and a `style`. Neighbours with the same `group` number are one group, and `groupTitle` is its heading. |
| `searchTerms`                                      | Other words people might type to find it.                                                                                                                                                      |
| `ranking`                                          | With `"byTitle"`, the default, ilao does the matching and ranking. Use `"fromQuery"` if you've matched it yourself and want it at the top, or `"last"` to put it below the other Results.      |
| `completion`                                       | What Tab fills in.                                                                                                                                                                             |
| `answer`, `conversion`                             | Show the Result as a large card.                                                                                                                                                               |

`rootSearch` runs on every key the user presses, and once when the search box is empty, so keep it fast. Anything that takes longer than 8 ms is added below the selected row, so that the list doesn't jump around.

It can be `async`. If you're fetching something, use the `signal` in the second argument. Once the user types something else, `signal.aborted` is `true` and you can stop.

### Answers

When you type `2+2`, ilao shows the answer on a large card. You can do the same by setting `answer: true`. The `subtitle` goes on the left and the `title` on the right. For conversions, use `conversion` to show an amount on each side with its unit underneath. ilao writes `money` the way it's written in the user's region.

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

## Publishing to the Store

When your Plugin is ready for other people, you can put it in ilao's Store. You need a GitHub account, [Git](https://git-scm.com) and the [GitHub CLI](https://cli.github.com), signed in with `gh auth login`.

1. Add `description`, `author`, `license` and `icon` to the Manifest. `author` is your GitHub username, and the license can be `MIT`, `Apache-2.0`, `BSD-2-Clause`, `BSD-3-Clause`, `MPL-2.0`, `GPL-3.0-only` or `GPL-3.0-or-later`.
2. Write exact versions in `package.json`, such as `"1.2.3"`, and run `bun install`.
3. If your Plugin needs any setup, explain it in a `README.md`. The Store shows it.
4. Run `bun run publish` in the Plugin's folder.

It runs the Store's checks and tells you if something has to change. Then it lists the files that will be public and asks before it sends them as a pull request to [getilao/store](https://github.com/getilao/store). Someone reads the code there, and the Plugin is in the Store a few minutes after it's merged. Its [rules](https://github.com/getilao/store/blob/main/CONTRIBUTING.md) say what can be in the Store.

To run only the checks, use `bun run publish --check`. That doesn't need a GitHub account.

To update your Plugin, change it and run `bun run publish` again. There are no version numbers, because everyone gets the latest one. Most people get it on their own, within a day. If you add a Permission, they keep the version they have until they approve it.

Include the word `run`: `bun publish` is a command of Bun's own that sends packages to npm.

## What a Plugin can't do

- It can't draw its own interface.
- It can't use Node, Bun or browser APIs. That includes `setTimeout`, `console`, `URL`, `Intl`, `crypto` and `structuredClone`. npm packages are fine if they're plain JavaScript and don't need any of those.
- It can't read or write files, only open them or show them as images.
- It can't run programs, except by opening a file.
- It can't run in the background or on a schedule.
- It can't see the text selected in another app, the clipboard history or another Plugin's data.
- It can't sign in with OAuth. Ask for a token in a `password` setting.
- It can't stream a response or read its headers.
- It can't run Raycast extensions, even though many of the components have the same names.

## When something goes wrong

If your code throws an error, the user sees the message in a Toast, so write it for them. The error is also saved in `%APPDATA%\dev.ilao.launcher\logs\ilao.log`. Since there's no `console`, a Toast is also the easiest way to look at a value while you're working.

ilao stops a Plugin that runs for more than 5 seconds, or 1 second in `rootSearch`. Waiting for a response doesn't count. It also stops a Plugin that uses more than 64 MB of memory. The Plugin starts again the next time someone uses it. Its variables will be gone, but its `storage` won't.
