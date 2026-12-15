<p align="center">
  <img src="./site/public/favicon.png" alt="ilao" width="126" />
</p>

<h1 align="center">ilao</h1>

<p align="center">
  <a href="https://github.com/eligibilityy/ilao/releases/latest">Download</a> ·
  <a href="./docs/plugin-dev.md">Write a Plugin</a> ·
  <a href="https://github.com/eligibilityy/ilao/issues">Report a problem</a>
</p>

ilao is a keyboard launcher for Windows.

Press Alt+Space, type a few letters, and press Enter to open an app or a file. It also does sums and keeps what you copy, so you can paste it again days later.

Everything ilao does comes from Plugins, and you can write your own in TypeScript.

> [!IMPORTANT]
> The installer isn't signed, so Windows may warn you about an unknown publisher. Choose **More info**, then **Run anyway**.

## Getting started

You need 64-bit Windows 11. Windows 10 is untested.

Download the installer from the [latest release](https://github.com/eligibilityy/ilao/releases/latest) and open it. Then open ilao from the Start menu if it isn't open yet. A short setup lets you pick a hotkey and a Theme.

ilao installs for your account only, so it doesn't need an administrator. It doesn't update itself. To update, download the new installer and run it. You keep your settings.

To find files in ilao, install [Everything](https://www.voidtools.com/), a free app that keeps an index of your files, and leave it running. The other Plugins work without it.

## Using ilao

ilao searches your apps, files and Commands as you type. The ones you pick most often move up the list.

| Key        | What it does                                 |
| ---------- | -------------------------------------------- |
| Alt+Space  | Opens ilao, unless you picked another hotkey |
| Enter      | Runs the first Action, such as Open          |
| Ctrl+Enter | Runs the second Action                       |
| Ctrl+K     | Shows every Action for the selected row      |
| Esc        | Goes back, or closes ilao                    |

Some Commands have a Keyword. Type the Keyword and a space to search inside that Command. For example, `clip invoice` looks for "invoice" in what you've copied.

## Built-in Plugins

Keywords are in brackets.

| Plugin                            | What you can do with it                                                                                |
| --------------------------------- | ------------------------------------------------------------------------------------------------------ |
| Apps                              | Open the apps on your PC                                                                               |
| Appearance                        | Switch Windows between light and dark mode                                                             |
| Bangs                             | Search a website directly, such as `!yt lofi` for YouTube                                              |
| Calculator                        | Do sums and convert units and currencies, such as `15% of 80` or `10 kg to lb`                         |
| Clipboard History (`clip`)        | Find what you copied and paste it again. Copies are kept for 30 days, which you can change in Settings |
| Define (`define`)                 | Look up what an English word means                                                                     |
| Emoji & Symbols (`e`)             | Find an emoji or symbol by name and paste it                                                           |
| File Search (`f`)                 | Find files by name                                                                                     |
| GitHub (`prs`, `issues`, `repos`) | See your pull requests, issues and repositories. It needs a GitHub token                               |
| Notes (`notes`)                   | Write notes and search them                                                                            |
| Quicklinks (`ql`)                 | Open folders, files and web pages by a name you choose                                                 |
| Quit Apps                         | Quit one or more running apps                                                                          |
| Reminders (`rem`)                 | Keep a to-do list                                                                                      |
| Snippets (`snip`)                 | Save text you type often and paste it                                                                  |
| Switch Windows (`w`)              | Switch to any open window                                                                              |
| System                            | Lock, sleep, restart or shut down your PC, sign out, or empty the Recycle Bin                          |
| Timers                            | Start a countdown, such as `timer 5m tea`                                                              |
| Window Management                 | Move a window to half of the screen, the center or the next display                                    |
| Windows Settings                  | Open a page of Windows Settings, such as Display                                                       |

## Settings and Themes

Type `settings` to open Settings. You can change the hotkey, give a Command its own hotkey or Keyword, and turn off Plugins you don't use.

ilao comes with a light and a dark Theme. A Theme is a JSON file of colors. To make your own, open the Themes Folder from Settings, copy one of the files and edit the copy. ilao updates each time you save.

## Privacy

ilao has no accounts and no tracking. What you type, copy and save stays on your PC, except for what these Plugins do online:

- Calculator downloads exchange rates from [Frankfurter](https://frankfurter.dev). It doesn't send your sums.
- Define sends the word you look up to [dictionaryapi.dev](https://dictionaryapi.dev).
- GitHub sends your token and your requests to GitHub. The token is encrypted on your PC.
- Bangs opens your search in your browser, on the website you chose.

A Plugin you add yourself can use the internet only if its Manifest asks for the `network` Permission.

## Writing a Plugin

You write Plugins in TypeScript and JSX. Your code describes a list, a grid, a form or a page of text, and ilao draws it. To make your first one, follow [Writing a Plugin](docs/plugin-dev.md).

The API is still changing, so an ilao update may break your Plugin.

## Running locally

### Prerequisites

- [Rust](https://rustup.rs) with the Visual Studio C++ build tools
- [Bun](https://bun.sh)

### Local development

```sh
bun install
cd app
bun run tauri dev
```

Run the tests with `cargo test --workspace`. To make the installer, run `bun run release` in `app/`. The installer is saved in `target/release/bundle/nsis/`.

### Folders

| Folder                     | What's in it                                        |
| -------------------------- | --------------------------------------------------- |
| `app/`                     | The window, its interface and the Tauri program     |
| `crates/ilao-core/`        | Searching, ranking, Views and Settings              |
| `crates/ilao-plugin-host/` | Runs Plugins, and contains the ones written in Rust |
| `crates/ilao-windows/`     | The code that calls Windows                         |
| `packages/api/`            | `@ilao/api`, which Plugins use                      |
| `plugins/`                 | The TypeScript Plugins that come with ilao          |
| `site/`                    | The website                                         |

[`GLOSSARY.md`](./GLOSSARY.md) defines the project's terms. [`docs/adr/`](./docs/adr) records the design decisions and the reasons for them.

## Feedback

Found a problem or have an idea? [Open an issue](https://github.com/eligibilityy/ilao/issues).

## License

ilao is licensed under the 3rd version of the [GNU General Public License](./LICENSE). The Plugin API in `packages/api` has the [MIT License](./packages/api/LICENSE), so you can choose any license for the Plugins you write.

It uses the [Allo typeface](https://allo.joshpuckett.me) and [Commit Mono](https://commitmono.com) (both SIL Open Font License 1.1), and [Lucide](https://lucide.dev) icons (ISC License). The installer puts the licenses of every library and font ilao uses in its `licenses` folder.
