# Developing a Plugin

A Plugin is a folder with a `manifest.json` (see `crates/ilao-core/plugins/manifest.schema.json`) and its TypeScript under `src/index.tsx` or `src/index.ts`, written against `@ilao/api`.

Give the Plugin and each of its Commands a `description`: one short sentence saying what it does, shown in Settings beside them.

```json
"description": "Keeps text you type often, ready to paste.",
"commands": [{ "id": "search-snippets", "title": "Search Snippets", "description": "Lists your Snippets, to paste one or add your own." }]
```

Typing the Plugin's `name` in Root Search lists its Commands, so their titles needn't repeat it: "My Issues", not "GitHub Issues". Three letters of one of its words are enough, and part of a title narrows them, such as "github iss".

## The dev command

With ilao running, in the Plugin's folder:

```sh
bun run dev
```

Or, for a folder whose `package.json` has no `dev` script, `bun packages/api/dev.ts <plugin folder>` from the repository root.

It bundles the Plugin with Bun into ilao's plugins folder (`%APPDATA%\dev.ilao.launcher\plugins\<id>`), then bundles it again on every save of `src/` or `manifest.json`. ilao notices the new bundle and reloads only that Plugin, without restarting. If one of its Views is open, it draws again from the start.

When it goes wrong, the previous version keeps running:

- A bundle that fails to build is reported in the dev command's terminal, and nothing is written.
- A bundle that builds but fails to load (it throws while starting, say) is reported by a Windows notification from Ilao.

A Plugin in the plugins folder replaces the Built-in Plugin with the same id, so running the dev command in `plugins/snippets` tries out changes to the Snippets Plugin. Delete its folder from the plugins folder and restart ilao to go back to the built-in one.

Set `ILAO_PLUGINS_FOLDER` to bundle somewhere else.

## Settings

A Plugin declares its own settings in its Manifest, and ilao draws a form for them under Settings → the Plugin → "<Plugin> Settings". Each setting has an `id`, a `title`, a `kind` (`text`, `password`, `number` with optional inclusive `min` and `max`, `checkbox` or `dropdown` with `options`), an optional `description`, shown with it in Settings (a checkbox with a `label` shows that instead), and an optional `default`:

```json
"settings": [
  { "id": "greeting", "title": "Greeting", "kind": { "type": "text" }, "default": "Hello" },
  { "id": "days", "title": "Keep For (Days)", "kind": { "type": "number", "min": 1 }, "default": 30 }
]
```

The Plugin reads them with `settings()` from `@ilao/api`. It gets an object with one value per setting: what the user set, or the default. Read it when it's needed, not once at startup, since the user can change it at any time:

```ts
const { greeting } = settings<{ greeting: string; days: number }>();
```

A `password` is for a secret such as a token. It's hidden as it's typed, and Settings only shows whether one is set, with a way to replace or clear it. Windows encrypts it for the user's account, and it's kept in `passwords.json` beside the settings file, never in the settings file itself. The Plugin reads it with `settings()` like the others, and gets `""` until the user sets one or when it can't be decrypted, such as after moving to another PC. It can't have a `default`; one in the Manifest is ignored.

```json
{ "id": "token", "title": "Token", "kind": { "type": "password", "placeholder": "ghp_…" } }
```

Mark a setting `required` when the Plugin can't work without it. If it's missing when the user opens one of the Plugin's Commands, ilao shows a Form with just the missing settings and their descriptions, saves them, and goes on to the Command with whatever was typed for it. The Plugin doesn't have to do anything, and Esc goes back without running the Command.

```json
{
  "id": "token",
  "title": "Token",
  "description": "Made on the website under Settings → Developer.",
  "kind": { "type": "password" },
  "required": true
}
```

A setting with a `default` is never asked for, and neither is a checkbox. A number or dropdown without one is asked for until the user has chosen a value. Root Search Results don't ask, so a Plugin with `rootSearch` must still cope with the setting being empty there.

`openSettings()` from `@ilao/api` opens the Plugin's own page in Settings, such as from an Action shown when a service refuses the user's token. It leaves the Plugin's View, and asks first if a Form has something entered. The user can also get there from any of the Plugin's Views with Ctrl+,.

The other values are kept in ilao's settings file (`%APPDATA%\dev.ilao.launcher\settings.json`, schema beside it) under `plugins.<id>`. A hand-edited value that doesn't fit its setting is reported, and the default is used instead.

## Icons

A Plugin's Manifest may give it an `icon` and a `color` (`#rgb` or `#rrggbb`), and each Command and Fallback Command its own `icon`:

```json
"icon": { "type": "symbol", "symbol": "power" },
"color": "#e5484d",
"commands": [{ "id": "lock-screen", "title": "Lock Screen", "icon": { "type": "symbol", "symbol": "lock" } }]
```

A Command or Result without an icon shows its Plugin's; a Plugin without one shows the first letter of its name. Symbols without a colour of their own are drawn on the Plugin's colour, and a Plugin without a `color` gets one picked from its id. A Manifest icon may also be an `emoji`, a `brand`, or an `image` file in the Plugin's own folder (`{ "type": "image", "path": "icon.png" }`). An unknown symbol, a colour that isn't hex, or an image outside the folder stops the Plugin from loading.

A Result or Action may have an `icon`: an `app`, a `file`, an `image`, an `emoji`, or a `symbol` from ilao's own list (`Symbol` in `@ilao/api`, drawn from [Lucide](https://lucide.dev), plus pictures of screen regions for window management). A symbol may carry a `color`, written `#rgb` or `#rrggbb`. In a list it's drawn white on a rounded tile of that colour; in the Action Panel it tints the glyph:

```ts
{ type: "symbol", symbol: "clipboard", color: "#8e4ec6" }
```

Set `tile: false` on a symbol that shows a state rather than what something is, such as whether a reminder is done. It's then drawn by itself in its `color`, or in the Theme's secondary text colour without one. Pick a `color` that stands out on both light and dark Themes, selected rows included, since there's no tile behind it any more:

```ts
{ type: "symbol", symbol: "circle", tile: false }
{ type: "symbol", symbol: "circleCheckFilled", color: "#238c57", tile: false }
```

Give every Action an icon; the built-in Plugins all do. `Action.Paste`, `Action.CopyToClipboard`, `Action.Open`, `Action.OpenInBrowser` and `Action.SubmitForm` bring their own (`clipboardPaste`, `copy`, `externalLink`, `globe` and `check`), which an `icon` prop replaces.

`Action.Open` opens its `target`: a file, a folder, or an address with any scheme Windows handles. `Action.OpenInBrowser` takes a `url` and only opens `http` and `https` addresses, so use it for an address that came from elsewhere, such as a web answer. Both need the `open` Permission.

```tsx
<ActionPanel>
  <Action.OpenInBrowser url={issue.url} />
  <Action.Open title="Open Log" target={issue.logFile} />
</ActionPanel>
```

A `brand` icon is a one-colour logo: its SVG `path` (24×24) and its `color`, drawn white on a tile of that colour. The Bangs Plugin takes its logos from [simple-icons](https://simpleicons.org), importing only the ones it uses:

```ts
import { siYoutube } from "simple-icons";
const icon = {
  type: "brand",
  path: siYoutube.path,
  color: `#${siYoutube.hex}`,
};
```

Logos are trademarks: use one only for the service it names. A logo on a light colour, such as IMDb's yellow, is drawn dark instead of white.

## Accessories

A Result may show small pieces of information at the right of its row, before its Keyword and the label saying where it comes from. Each is `text` (muted), a `tag` (a small rounded label, tinted with an optional `color`), `keys` (key caps) or a `state` (on or off, drawn as a small switch) or a `countdown` (the time left until `until`, in milliseconds since 1970, ticking as it's shown):

```tsx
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
```

`done` on a `List.Item` mutes its title and strikes it through, for something finished, such as a reminder.

Grid cells show neither. A tag colour that isn't hex makes the View fail with a toast, like an icon's.

## Sections, empty Views and the search box

Group the Items of a `List` or `Grid` with `List.Section` or `Grid.Section`. When the launcher filters, sections keep their order, and one with nothing left is hidden. `searchBarPlaceholder` is what the search box says until something is typed; without it, that's the Command's title.

`List.EmptyView` or `Grid.EmptyView` shows when there are no Items, whether none were given or none match what was typed, but not while the View is loading. Its first Action runs with Enter, like a Result's. Without one, ilao says "No results" once something is typed.

```tsx
<List searchBarPlaceholder="Search issues…">
  <List.EmptyView
    title="No issues"
    description="Nothing is waiting for you"
    icon={{ type: "symbol", symbol: "check" }}
    actions={
      <ActionPanel>
        <Action title="Create Issue" icon={{ type: "symbol", symbol: "plus" }} onAction={create} />
      </ActionPanel>
    }
  />
  <List.Section title="Open">
    {open.map((issue) => (
      <List.Item key={issue.id} title={issue.title} />
    ))}
  </List.Section>
</List>
```

## The filter dropdown

A `List` or `Grid` can have a dropdown beside its search box that narrows what it shows. Give `searchBarAccessory` a `List.Dropdown` (or `Grid.Dropdown`) of `List.Dropdown.Item`s, grouped with `List.Dropdown.Section` where that helps. Ctrl+P opens it. ilao only shows the choice: the Plugin filters the Items itself.

```tsx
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
    {issues
      .filter((issue) => state === "all" || issue.state === state)
      .map((issue) => (
        <List.Item key={issue.id} title={issue.title} />
      ))}
  </List>
);
```

- `onChange` runs with each value the user chooses. It also runs once as the View opens, with the value the dropdown starts with, unless `value` is that already. If the chosen Item goes away, the dropdown falls back to one that's offered and `onChange` hears of that too.
- The dropdown starts with the stored choice, then `value`, then `defaultValue`, then its first Item, whichever is offered first. If the stored choice's Item is only added later, such as once a request is answered, the dropdown changes to it then.
- With `value`, what shows as chosen is always `value`, so set it from `onChange`. Without it, the dropdown keeps the choice itself.
- `storeValue` keeps the choice across restarts, one for each Command, in the Plugin's `storage`.
- It isn't drawn while it has no Items.

ilao keeps Ctrl+P for itself in every View, as it does Ctrl+K: an Action whose `shortcut` asks for either doesn't get it.

## Long text

A `Form` whose only field is a `Form.TextArea` fills the launcher with it, for writing something long. Its title isn't drawn, so let the Form's `title` and the field's `placeholder` say what to write.

Esc in a Form asks before it throws away what the user entered, and so does opening Settings or another Command's View. A Form with something entered is still there however long the launcher was hidden; an untouched one closes after 90 seconds. The Plugin doesn't have to do anything. `pop()` never asks, so call it only when the Form is being saved or given up. The Form ilao shows for `required` settings closes without asking.

A `Detail` View fills the launcher with Markdown. The arrow keys, Page Up, Page Down, Home, End and Space scroll it, and it has no search box. In Markdown a single line break doesn't start a new line; end a line with two spaces where it should, such as for text the user typed. Links are drawn but can't be opened, and images show only from local files.

## Choosing one of several

`Form.Dropdown` shows its options in a list under the field, with a box that narrows them by title as the user types, so it suits a long list too. A click, Enter, Space, the up and down arrows or Ctrl+P open it.

## Recording a key combination

`Form.HotkeyField` records a key combination instead of taking typed text: focused, it shows the chord pressed as key caps, and its value is the chord written like `Ctrl+Shift+K`. Backspace clears it; Tab, Esc and Ctrl+Enter keep their usual meaning in the Form. It only records: registering the combination with Windows is up to ilao's own Settings.

```tsx
<Form.HotkeyField id="hotkey" title="Hotkey" />
```

## Answers

A Result with `answer: true` is drawn as a large card, the way the calculator answers `2+2`: its `subtitle` (what was asked) on the left, an arrow, and its `title` (the answer) on the right. A `text` Accessory goes small beneath, such as where the numbers came from. For a conversion, set `conversion: { asked, answer }` to draw each side on its own with its name beneath. Each side is either `{ type: "measure", text: "2 in", unit: "Inches" }` or `{ type: "money", amount, currency }` with an ISO code such as `"USD"`; money is written the user's own way, such as `₱128.35`, and named after its currency. Give it `ranking: "fromQuery"` too, so it stays where the Plugin put it.

A symbol that isn't on the list, or a colour that isn't hex, makes the View fail with a toast naming it.

## Fetching from the web

With the `network` Permission, `fetch(url, { method, headers, body })` from `@ilao/api` sends a request and resolves to `{ status, ok, text(), json() }`. Any status is an answer; it rejects only when none came, such as after 10 seconds. Waiting doesn't count against the Plugin's time limit. A request can't be sent while the Plugin is still loading, only from a Command, a View, an Action or `rootSearch`. There's no streaming and none of the browser's other `fetch` options.

```ts
const response = await fetch(
  `https://api.dictionaryapi.dev/api/v2/entries/en/${word}`,
);
if (response.ok) show(await response.json<Entry[]>());
```

A request doesn't hold up the Plugin. A View that fetches in `useEffect` shows at once and is drawn again as answers change its state, requests started together run side by side (up to 8 at a time), and typing and Actions still work meanwhile:

```tsx
const [entries, setEntries] = useState<Entry[]>(cache.get("entries") ?? []);
useEffect(() => {
  load().then(setEntries);
}, []);
```

So other code of the Plugin can run between the line that waits and the next one. Set state from the previous value (`setCount((c) => c + 1)`) rather than from one read before the wait.

The loading bar shows by itself while the open View has a request running, once it has taken 150 ms, and an empty list doesn't say "No results" until its requests are answered. To decide yourself, such as to hide it while refreshing what was saved last time, give the `List`, `Grid`, `Detail` or `Form` an `isLoading`: `true` or `false` each win over what ilao sees. An Action the user is waiting for shows the bar either way.

- An answer for a View that has closed changes nothing the user sees. If a request fails in an open View and the Plugin doesn't catch it, a toast says so and the View stays as it was.
- An Action goes on to its end after the user presses Esc, types or closes the launcher: it can still store things, copy, open, use `system`, and show a HUD or a toast. By then it can't change what the launcher shows (`push`, `pop`, `setQuery`, `openSettings`) or paste, since the user may be in another app. A Command run from Root Search still finishes its own work, but nothing it asks of the launcher happens, except its toasts.

## Reading the clipboard

With the `clipboard-read` Permission, `readClipboard()` from `@ilao/api` returns the text on the clipboard now. It returns `undefined` when the clipboard holds no text, such as an image or files, and when the app that put it there asked for it to be kept out of clipboard history, as password managers do. It throws when another app keeps the clipboard busy for half a second, so that isn't mistaken for an empty one. The history itself can't be read. `copy` takes effect once the code that called it has finished, so reading straight after it still gives the old text.

## Toasts

`showToast({ style, title, message })` from `@ilao/api` shows a small message in the launcher. It needs no Permission. The styles are `working`, `done` and `problem`, and `message` is optional. It returns the toast: set its `style`, `title` or `message` to change it.

```ts
const toast = showToast({ style: "working", title: "Creating issue…" });
try {
  const issue = await create();
  toast.style = "done";
  toast.title = "Issue created";
  toast.message = issue.title;
} catch (error) {
  toast.style = "problem";
  toast.title = "Couldn't create the issue";
  toast.message = String(error);
}
```

- A `working` toast stays while the user types, presses Esc or goes elsewhere, until it's changed. The other two go away with the next key or click, and changing their text after that doesn't bring them back.
- If the launcher has closed by the time a toast says `done` or `problem`, that shows as a HUD instead, with its title and message.
- A `working` toast never stays forever. If the Action or View that showed it fails, it turns into that failure, and if the Plugin has nothing left running that could change it, it goes away.
- It can't be used while the Plugin is loading, like `fetch`.

## Fallback Commands

A Fallback Command is offered below every Root Search, with `{query}` in its title replaced by what was typed. `"singleWord": true` offers it only when that's a single word. A Fallback whose `id` names a View Command opens that View with what was typed as its search text. Any other runs the function with its `id` in `definePlugin`'s `commands`, given what was typed. That one needn't be among the Manifest's `commands`, which keeps it out of Root Search.
