# ilao

A keyboard-driven launcher for Windows: one hotkey opens a search box from which the user finds and runs things. Everything it can do comes from **Plugins**, and its look comes from a **Theme**. Its name is written "ilao", all lowercase, even at the start of a sentence. It was called "Spotlight" until 2026-12-10.

## Language

**Plugin**:
An installable unit that adds capabilities to the launcher by offering one or more **Commands**. Features that ship with the launcher are **Plugins** too.
_Avoid_: Extension, addon, module

**Permission**:
A capability a **Plugin** declares up front, such as network, clipboard or a filesystem path, before the launcher lets it use that part of the API.
_Avoid_: Scope, entitlement, capability

**Installed Plugin**:
A **Plugin** from the plugins folder, not one that ships with the launcher. It counts as installed even if it uses a **Built-in Plugin**'s id to replace it.
_Avoid_: Third-party plugin, external plugin

**Approval**:
The user's answer that an **Installed Plugin** may run with the **Permissions** it wants. Until then none of its code runs.
_Avoid_: Consent, grant, trust

**Manifest**:
What a **Plugin** declares up front, before any of its code runs: its name, icon and colour, its **Commands** (each may have its own icon), **Keywords**, **Fallback Commands**, **Permissions**, whether it adds **Results** to **Root Search** or handles **Bangs**, and the API version it targets.
_Avoid_: Config, package info

**Built-in Plugin**:
A **Plugin** that ships with the launcher, built on the same plugin protocol as any other **Plugin**.
_Avoid_: Core feature, native feature

**Command**:
One entry point a **Plugin** offers, such as "Search Clipboard" or "Quit ilao".
_Avoid_: Action (that is a different thing), script, feature

**View**:
What a **Command** shows (a list, detail, form or grid), described as data and drawn by the launcher in the active **Theme**'s style. A **Plugin** never draws its own pixels.
_Avoid_: Page, panel, window

**Result**:
One row in a list **View**, such as an app, a file or a calculation.
_Avoid_: Item, entry, hit

**Section**:
A run of neighbouring **Results** in a **View** under one heading, such as "Open" above the open issues. The **Action Panel** has them too: **Actions** kept together, split from the rest by a line, often without a heading.
_Avoid_: Group, category

**Empty View**:
What a list or grid **View** shows in place of its **Results** when it has none: a title, perhaps a description and an icon, and **Actions** of its own.
_Avoid_: Placeholder (that is the search box's text), blank state

**Filter Dropdown**:
A short list of choices beside the search box of a list or grid **View**, such as "Open" or "Closed", that narrows its **Results**. The **Plugin** says what there is to choose and draws the **View** again after each choice.
_Avoid_: Accessory (that is on a **Result**; only the API's `searchBarAccessory` prop says it, after Raycast), picker, menu

**Accessory**:
A small piece of information at the right of a **Result**, such as its **Keyword**, where it comes from, whether it is on, or a **Hotkey** drawn as key caps.
_Avoid_: Badge, decoration

**Action**:
Something the user can do to a **Result**, such as Open, Copy or Reveal in Explorer. A **Result**'s first **Action** is its primary **Action**, run by Enter; its second is its secondary **Action**, run by Ctrl+Enter. One that deletes or loses something is marked destructive and drawn in the **Theme**'s danger colour.
_Avoid_: Command (that is a different thing), operation

**Root Search**:
The **View** the hotkey opens: one search box that matches **Commands** by name, shows **Results** that some **Plugins** add to it, and ends with **Fallback Commands**. With nothing typed, it shows the user's **Favorites**, then the five other **Results** and **Commands** with the highest **Frecency** under Recent, then every **Command** grouped by **Plugin**, then every **App**. Once something is typed, a row the user picked before after typing the same text ranks first, then a row whose title, **Keyword** or other search word is exactly what was typed. A **Plugin**'s name finds all its **Commands**, below the rows whose own titles match.
_Avoid_: Main search, home, global search

**Frecency**:
How often and how recently the user picked a **Result** or **Command**, as one number that grows with each pick and fades with time. It lifts what the user picks most in **Root Search**.
_Avoid_: Popularity, usage count, history

**Favorite**:
A **Result** the user chose to keep at the top of **Root Search** when nothing is typed, in the order they chose. Any **Result** of **Root Search** can be one except a **Fallback Command**, an answer worked out from what was typed, or a **Result** inside a **View**.
_Avoid_: Pin, star, bookmark

**Earlier Search**:
What the user typed in **Root Search** before picking something. Up on the top row brings back the newest, then older ones.
_Avoid_: History, recent search (**Recent** is a list of picks)

**Fallback Command**:
A **Command** offered at the bottom of **Root Search** that acts on whatever was typed, such as "Search Google for …".
_Avoid_: Default action, catch-all

**Keyword**:
A short word typed at the start of **Root Search** that jumps straight to a **Command**, such as `clip` for clipboard history.
_Avoid_: Alias, trigger, prefix

**Argument**:
A value the user types or chooses for a **Command** before it runs, such as the 40 in "Set Volume 40". A **Command** that opens a **View** has none: its **View** asks for what it needs.
_Avoid_: Parameter, input, option

**Selected Text**:
The text highlighted in the app the user was in before the launcher, read only when a **Command** that uses it runs.
_Avoid_: Selection (the highlighted **Result** is the selected one), highlighted text

**Hotkey**:
A key combination that works anywhere in Windows. The launcher has one, which opens **Root Search**, and any **Command** may have its own, which runs it or opens its **View** without going through **Root Search**.
_Avoid_: Shortcut (the keys for an **Action** inside the launcher), keybinding

**Bang**:
A `!`-prefixed shortcut in **Root Search** that sends the rest of the query to a URL, such as `!yt lofi` searching YouTube. It is distinct from a **Keyword**, which opens a **Command**.
_Avoid_: Search shortcut, web keyword, search engine

**Quicklink**:
A named shortcut the user saves to a folder, a file or a web address, found by its name in **Root Search** and opened from there. Unlike a **Bang**, it takes nothing typed after it.
_Avoid_: Bookmark, alias

**App**:
Anything listed in the Windows Start menu's "All apps" (desktop programs and Store apps alike), under the name and icon Windows shows there, plus any program the user pinned to the taskbar or put a shortcut to on the Desktop.
_Avoid_: Program, application, shortcut

**Reminder**:
Something the user has to do, with perhaps a due day and a priority. It only waits in its list: unlike a **Countdown Timer**, it never alerts.
_Avoid_: To-do, task

**Note**:
Text the user wrote to find and read again. Its first line is its title, and a `#word` in it is a tag. Unlike a **Snippet**, it isn't for pasting.
_Avoid_: Document, memo

**Snippet**:
A saved piece of text the user finds in the launcher and pastes into the app they were using.
_Avoid_: Template, text expansion, macro

**Picked Color**:
A colour the user took from a pixel on the screen with "Pick Color". The last 100 are kept to copy or paste again.
_Avoid_: Swatch, sample, palette (a **Theme** has colours of its own)

**HUD**:
A small message that floats near the bottom of the screen for a moment after the launcher hides, or when an **Action** finishes in the background, saying what was done or went wrong, such as "Copied to Clipboard". A **Toast** that turns into its outcome after the launcher has closed becomes one.
_Avoid_: Toast (that is shown inside the launcher), notification, popup

**Toast**:
A small message inside the launcher saying that something is under way, is done or went wrong, such as "Creating issue…". One that says something is under way stays until it changes or nothing is left that could change it; the others go with the next key or click.
_Avoid_: HUD (that shows after the launcher hides), notification, alert

**Countdown Timer**:
A countdown the user starts with `timer 5m tea`, which tells them with a Windows notification when it ends. Running ones show above **Favorites** when the launcher opens.
_Avoid_: Timer on its own in code (the **Launcher Core**'s `Timer` is the **Shell**'s clock for deadlines and alarms), alarm, stopwatch

**Alarm**:
A time a **Plugin** asks the **Launcher Core** to call it back at, even while the launcher is hidden, such as when a **Countdown Timer** ends.
_Avoid_: Schedule, cron

**Window Management**:
**Commands** that move or resize the window the user was in before opening the launcher, such as Left Half or Maximize.
_Avoid_: Snapping, tiling

**Action Panel**:
The searchable list of every **Action** available on the selected **Result**. A **Command**'s **Hotkey** is recorded there too.
_Avoid_: Context menu, action menu

**Theme**:
A set of design tokens, plus a choice among named layout variants, that restyles every **View**.
_Avoid_: Skin, style

**Store**:
Where the user finds **Plugins** and **Themes** made by others and installs them, without leaving the launcher.
_Avoid_: Marketplace, gallery, registry

**Catalogue**:
The signed list of everything in the **Store**, which the launcher downloads to show it. It also names what was removed or blocked, and why.
_Avoid_: Index, feed, manifest (that is a **Plugin**'s)

**Blocked Plugin**:
A **Plugin** the **Store** turned off on everyone's PC because it's harmful. One that is only removed from the **Store** keeps working.
_Avoid_: Banned, blacklisted

**Settings**:
The **Views** inside the launcher where the user changes the launcher's **Hotkey**, the **Theme**, which **Plugins** and **Commands** are on, **Keywords**, **Commands**' **Hotkeys** and each **Plugin**'s own values. A sidebar of categories (General, Themes, each **Plugin**, Advanced, About) sits beside the selected category's page, whose controls save as they change (ADR-0010).
_Avoid_: preferences, settings window, and "Settings page" for the whole of Settings (a page is one category's)

**Setup**:
What ilao shows at its first start until the user finishes or skips it: pages for the **Hotkey**, the **Theme** and starting at login, then a short practice on the launcher itself, where nothing is opened. The "Set Up ilao" **Command** shows it again.
_Avoid_: Onboarding, wizard, tour

### Inside the launcher

**Launcher Core**:
The part of the launcher that holds all of its behavior and has no window of its own. It turns **Inputs** into a new **Screen Model** and **Effects**.
_Avoid_: Engine, backend, app state

**Shell**:
The part of the launcher that faces the person and Windows: the launcher window and its web page, plus the **Windows Adapters** that report **Inputs** and carry out **Effects**. It holds no launcher behavior. Not to be confused with the Windows shell.
_Avoid_: UI layer, wrapper

**Screen Model**:
Everything the launcher should show at a given moment, such as whether it is open, the stack of **Views**, the current **View**'s **Results** and selection, the **Action Panel** and any toast. The **Shell** draws it exactly as given.
_Avoid_: Screen (alone), UI state, view model

**Input**:
Something that happened which the **Launcher Core** reacts to, as reported by the **Shell** (or, for a **Plugin**'s late answer, the Plugin Host), such as the hotkey, a key press, the query changing, focus moving to another app or a timer running out.
_Avoid_: Event, message, Command (that is a different thing)

**Effect**:
Something the **Launcher Core** asks the **Shell** to do in the outside world, such as show or hide the launcher, paste, or quit.
_Avoid_: Side effect, Action (that is a different thing)

**Windows Adapter**:
A piece of the launcher that talks to Windows on its behalf, such as the hotkey, the app catalog, the file index or the clipboard watcher. The **Launcher Core** never talks to Windows itself.
_Avoid_: Driver, service, integration
