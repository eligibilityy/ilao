<p align="center">
  <img src="./site/public/favicon.png" alt="ilao" width="126" />
</p>

<h1 align="center">ilao</h1>

<p align="center">    ilao is a small and focused app launcher with productivity features. It helps you find and launch apps, search the
    web, and perform actions quickly.</p>

<p align="center">
  <a href="https://github.com/eligibilityy/ilao/releases/latest"><strong>Download</strong></a> ·
  <a href="https://ilao.yiliya.studio">Website</a> ·
  <a href="#running-locally">Local Development</a> ·
  <a href="./docs/plugin-dev.md">Write a Plugin</a> ·
  <a href="https://github.com/eligibilityy/ilao/issues">Report a problem</a>
</p>

## Getting started

> ilao is currently for Windows only and, so far, has been used in a machine running Windows 11. Please <a href="https://github.com/eligibilityy/ilao/issues">open an Issue</a> if bugs appear, stating your OS Version and other necessary information.

Download the installer from the [latest release](https://github.com/eligibilityy/ilao/releases/latest) and run it. If ilao doesn't open by itself, open it from the Start menu.

> [!IMPORTANT]
> The installer isn't signed, so Windows may say that it doesn't know the publisher. Click **More info**, then **Run anyway**.

File Search looks in your home folder and on your other built-in drives. You can add folders or leave some out in Settings. If you have [Everything](https://www.voidtools.com/) running, ilao uses it and finds files on the rest of your PC too.

## Built-in Plugins

| Plugin                            | Purpose                                                                                                 |
| --------------------------------- | ------------------------------------------------------------------------------------------------------- |
| Apps                              | Open the apps on your PC                                                                                |
| Appearance                        | Switch Windows between light and dark mode                                                              |
| Bangs                             | Search a website directly, such as `!yt lofi` for YouTube                                               |
| Calculator                        | Do sums and convert units and currencies, such as `15% of 80` or `10 kg to lb`                          |
| Clipboard History (`clip`)        | Find what you copied and paste it again. It keeps copies for 30 days, or as long as you set in Settings |
| Color Picker                      | Pick a color from your screen, and find the ones you picked before                                      |
| Define (`define`)                 | Look up what an English word means                                                                      |
| Emoji & Symbols (`e`)             | Find an emoji or symbol by name and paste it                                                            |
| File Search (`f`)                 | Find files and folders by name                                                                          |
| Media                             | Play, pause, skip tracks and change the volume                                                          |
| Notes (`notes`)                   | Write notes and search them                                                                             |
| Quicklinks (`ql`)                 | Open folders, files and web pages by a name you choose                                                  |
| Quit Apps                         | Quit one or more running apps                                                                           |
| Reminders (`rem`)                 | Keep a to-do list                                                                                       |
| Screenshots (`ss`)                | Find a screenshot by the text inside it                                                                 |
| Snippets (`snip`)                 | Save text you type often, to paste it later                                                             |
| Switch Windows (`w`)              | Switch to any open window                                                                               |
| System                            | Lock, sleep, restart or shut down your PC, sign out, or empty the Recycle Bin                           |
| Timers                            | Start a countdown, such as `timer 5m tea`                                                               |
| Window Management                 | Move a window to half of the screen, the center or the next screen                                      |
| Windows Settings                  | Open a page of Windows Settings, such as Display                                                        |

For more Plugins and Themes, open the `Store` in ilao. GitHub is the first Plugin there: it finds your pull requests, issues and repositories.

## Settings and Themes

You can open Settings by either searching for the `Open Settings` command, or by pressing `Ctrl + ,`. There you can change the hotkey, give a Command its own hotkey or Keyword, and turn off the Plugins you don't use.

ilao follows Windows' light or dark mode with its own two Themes. It also comes with Catppuccin, Gruvbox, Nord, Rosé Pine and Tokyo Night. Run `Switch Theme` to try them on and pick one, or choose `Use as Light Theme` or `Use as Dark Theme` in its Action Panel to keep following Windows with the Themes you like.

A Theme is a JSON file that lists its colors.

To make your own, run `Open Themes Folder`, copy one of the files and edit the copy. You'll see your changes each time you save.

## Privacy

ilao has no accounts and doesn't track you. What you type, copy and save stays on your PC. These are the only times ilao uses the internet:

- ilao asks GitHub once a day if there's a new version. You can turn this off in Settings, under About.
- Calculator downloads exchange rates from [Frankfurter](https://frankfurter.dev). Your sums aren't sent.
- Define sends the word you look up to [dictionaryapi.dev](https://dictionaryapi.dev).
- The Store downloads its list from GitHub when you open it, and once a day if you've installed something from it.
- Bangs open your browser and sends your search to the website you chose.

Screenshots reads the text in your screenshots with Windows' own text recognition, without sending them anywhere. It keeps that text in ilao's cache folder.

File Search keeps the names of your files in memory while ilao runs. On disk, it only keeps a list of the files you opened with ilao.

If you add other Plugins, they can only use the internet if their Manifest asks for the `network` Permission.

## Writing a Plugin

Plugins are written in TypeScript and JSX. You can read up on how to start [writing a Plugin](./docs/plugin-dev.md).

When it's ready, `bun run publish` sends it to the Store. A new version of ilao won't break it.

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

To run the tests, use `cargo test --workspace`.

To make the installer, run `bun run release` in `app/`. The executable will be in `target/release/bundle/nsis/`.

### Folders

| Folder                     | Content                                             |
| -------------------------- | --------------------------------------------------- |
| `app/`                     | The launcher's window and the Tauri program         |
| `crates/ilao-core/`        | Searching, ranking, Views and Settings              |
| `crates/ilao-plugin-host/` | Runs Plugins, and contains the ones written in Rust |
| `crates/ilao-windows/`     | The code that calls Windows                         |
| `packages/api/`            | `@ilao/api`, which Plugins use                      |
| `plugins/`                 | The TypeScript Plugins that come with ilao          |
| `site/`                    | The website                                         |

See [`GLOSSARY.md`](./GLOSSARY.md) for the words used in the project.

## Feedback

Did you find a problem, or do you have an idea? [Open an issue](https://github.com/eligibilityy/ilao/issues/new/choose). If you'd like to change the code, read [Contributing](./CONTRIBUTING.md) first.

## License

ilao is licensed under version 3 of the [GNU General Public License](./LICENSE). The Plugin API in `packages/api` is under the [MIT License](./packages/api/LICENSE), so you can choose any license for your own Plugins.
