# ilao

ilao is a keyboard launcher for Windows. Press Alt+Space, type a few letters, and press Enter to open an app, find a file, do a sum or paste something you copied last week.

It's free and open source. Everything it can do comes from Plugins, and you can write your own in TypeScript.

## Install it

You need 64-bit Windows 11. Windows 10 may work, but nobody has tried it yet.

1. Download the installer from the [latest release](https://github.com/eligibilityy/ilao/releases/latest) and open it.
2. Windows will probably warn you that it doesn't know the publisher, because the installer isn't signed. Choose **More info**, then **Run anyway**.
3. Open ilao from the Start menu if it isn't open yet. A short setup lets you pick a hotkey and a Theme.

ilao installs for your account only, so it doesn't need an administrator. It doesn't update itself yet. To update, download the new installer and run it. Your settings stay.

File Search uses [Everything](https://www.voidtools.com/), a free app that keeps an index of your files. Install it and leave it running if you want to find files in ilao. The rest of ilao works without it.

## Use it

Start typing and ilao searches your apps, files and Commands at once. What you pick often moves up the list.

| Key | What it does |
| --- | --- |
| Alt+Space | Opens ilao, unless you picked another hotkey |
| Enter | Runs the first Action, such as Open |
| Ctrl+Enter | Runs the second Action |
| Ctrl+K | Shows every Action for the selected row |
| Esc | Goes back, or closes ilao |

Some Commands have a Keyword. Type it, then a space, and you're searching inside that Command. For example, `clip invoice` looks for "invoice" in what you've copied.

## What it comes with

| Plugin | What you can do with it |
| --- | --- |
| Apps | Open the apps on your PC |
| Appearance | Switch Windows between light and dark mode |
| Bangs | Search a website directly, such as `!yt lofi` for YouTube |
| Calculator | Do sums and convert units and currencies, such as `15% of 80` or `10 kg to lb` |
| Clipboard History (`clip`) | Find what you copied and paste it again. It keeps copies for 30 days unless you change that |
| Define (`define`) | Look up what an English word means |
| Emoji & Symbols (`e`) | Find an emoji or symbol by name and paste it |
| File Search (`f`) | Find files by name |
| GitHub (`prs`, `issues`, `repos`) | See your pull requests, issues and repositories. It needs a GitHub token |
| Notes (`notes`) | Write something down and find it later |
| Quicklinks (`ql`) | Open folders, files and web pages by a name you choose |
| Quit Apps | Quit one or more running apps |
| Reminders (`rem`) | Keep a to-do list |
| Snippets (`snip`) | Save text you type often and paste it |
| Switch Windows (`w`) | Jump to any open window |
| System | Lock, sleep, restart or shut down your PC, sign out, or empty the Recycle Bin |
| Timers | Start a countdown, such as `timer 5m tea` |
| Window Management | Move a window to half of the screen, the center or the next display |
| Windows Settings | Open a page of Windows Settings, such as Display |

## Make it yours

Type `settings` to open Settings. You can change the hotkey, give a Command its own hotkey or Keyword, and turn off Plugins you don't use.

ilao comes with a light and a dark Theme. A Theme is a JSON file with the colors in it. To make one, open the Themes Folder from Settings, copy a file and change it. ilao shows your changes when you save.

## What goes online

ilao has no account and collects nothing about you. What you type, copy and save stays on your PC, except for what these Plugins need:

- **Calculator** downloads exchange rates from [Frankfurter](https://frankfurter.dev).
- **Define** sends the word you look up to [dictionaryapi.dev](https://dictionaryapi.dev).
- **GitHub** talks to GitHub with your token. Windows encrypts the token on your PC.
- **Bangs** opens your search in your browser, so the website gets it.

Plugins you add yourself can use the internet too, if their Manifest asks for the `network` Permission.

## Write a Plugin

Plugins are written in TypeScript and JSX. You describe a list, a form or a page of text, and ilao draws it. [Writing a Plugin](docs/plugin-dev.md) takes you through your first one.

The API isn't settled yet, so an update to ilao can break a Plugin.

## Build it yourself

You need [Rust](https://rustup.rs) with the Visual Studio C++ build tools, and [Bun](https://bun.sh).

```sh
bun install
cd app
bun run tauri dev
```

Run the tests with `cargo test --workspace`. To make the installer, run `bun run release` in `app/`. It ends up in `target/release/bundle/nsis/`.

| Folder | What's in it |
| --- | --- |
| `app/` | The window, its interface and the Tauri program |
| `crates/ilao-core/` | What the launcher does: searching, ranking, Views and Settings |
| `crates/ilao-plugin-host/` | Runs Plugins, and has the ones written in Rust |
| `crates/ilao-windows/` | Everything that talks to Windows |
| `packages/api/` | `@ilao/api`, which Plugins use |
| `plugins/` | The TypeScript Plugins that come with ilao |
| `site/` | The website |

[GLOSSARY.md](GLOSSARY.md) explains the words the project uses, and `docs/adr/` has the reasons behind the bigger decisions.

## Licence

ilao is licensed under the [GNU General Public License, version 3](LICENSE). The Plugin API in `packages/api` is under the [MIT licence](packages/api/LICENSE), so you can license the Plugins you write however you like.

The installer puts the licences of the libraries and fonts ilao uses in its `licences` folder.
