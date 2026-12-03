//! The Launcher Core: all launcher behavior, with no UI, no Tauri and no Windows APIs.
//!
//! Input events go in ([`Launcher::handle`]), and the core answers with [`Effect`]s for
//! the Shell to carry out. [`Launcher::screen`] is the screen model the UI draws.
//! The core never reads the clock itself: every Input comes with the time it happened.
//!
//! The screen model and `Input` are also TypeScript types for the web UI:
//! `cargo test -p spotlight-core` regenerates them in `app/src/bindings/` (ts-rs).

mod actions;
mod frecency;
mod mouse;
pub mod protocol;
mod ranking;
mod search;
#[cfg(feature = "testing")]
pub mod testing;

use std::{collections::HashMap, time::Duration};

pub use frecency::Frecency;
use protocol::{ActionSpec, Plugin, QueryId, Ranking, ResultSpec};
use serde::{Deserialize, Serialize};

/// How long Plugins have to answer a Root Search query before the Results that are
/// in are shown. Answers after it are late and go below the selection. A keystroke
/// has 16 ms to reach the screen; this leaves the rest for ranking, the trip to the
/// page and drawing.
pub const ROOT_SEARCH_DEADLINE: Duration = Duration::from_millis(8);

/// A moment in time, as milliseconds since 1970 began (UTC), like JavaScript's
/// `Date.now()`. The Shell reads the clock; the core is only ever told the time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Timestamp(pub u64);

impl Timestamp {
    /// How long after `earlier` this is (zero if it isn't after it).
    pub fn since(self, earlier: Timestamp) -> Duration {
        Duration::from_millis(self.0.saturating_sub(earlier.0))
    }

    /// The moment `by` after this one.
    pub fn plus(self, by: Duration) -> Timestamp {
        Timestamp(self.0 + by.as_millis() as u64)
    }
}

/// Something the person did, as the Shell reports it.
///
/// Arrives from the web UI as JSON, e.g. `{ "type": "queryChanged", "value": "qu" }`.
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
pub enum Input {
    /// The global hotkey was pressed.
    Hotkey,
    /// The search box's text is now this.
    QueryChanged(String),
    Key(Key),
    /// A key pressed with Ctrl or Alt, such as Ctrl+Enter.
    Shortcut(Shortcut),
    /// The Action Panel's search box's text is now this.
    ActionFilterChanged(String),
    /// The mouse moved onto something (not merely scrolled under a still pointer).
    PointedAt(Target),
    Clicked(Target),
    RightClicked(Target),
    /// The launcher window lost focus (the person clicked or switched elsewhere).
    FocusLost,
    /// The person chose Quit in the tray icon's menu.
    TrayQuit,
    /// Spotlight was started again while already running (from the Start menu, say).
    /// Unlike the hotkey this never hides: it brings the launcher up and focuses it.
    LaunchedAgain,
    /// A Plugin that said it would answer a Root Search query later has answered.
    /// Reported by the Plugin Host, never the page (hence not in the page's type).
    #[serde(skip)]
    RootSearchResults {
        plugin: String,
        query: QueryId,
        results: Vec<ResultSpec>,
    },
    /// A timer the core asked for ([`Effect::StartTimer`]) has run out. From the
    /// Shell, never the page.
    #[serde(skip)]
    TimerFired(Timer),
}

/// Something on screen the mouse can point at or click.
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(tag = "type", content = "index", rename_all = "camelCase")]
pub enum Target {
    /// A Result, by its place in Root Search's list.
    Result(usize),
    /// An Action, by its place in the Action Panel's list.
    Action(usize),
    /// The footer's name for what Enter does.
    PrimaryAction,
    /// The footer's Actions hint.
    ActionsButton,
    /// Anywhere else in the launcher.
    Elsewhere,
}

/// What a timer is for, so the core knows what to do when it runs out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Timer {
    /// Plugins' time to answer this Root Search query is up.
    RootSearchDeadline(QueryId),
}

/// Keys the launcher reacts to (everything else is typing, reported as `QueryChanged`).
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Key {
    Enter,
    Escape,
    Up,
    Down,
}

/// A key pressed together with modifiers, such as Ctrl+K. `key` is the key's name as
/// the keyboard gives it, with letters in capitals: "K", "7", "Enter".
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Shortcut {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub key: String,
}

impl Shortcut {
    /// `key` alone.
    pub fn plain(key: &str) -> Self {
        Self { ctrl: false, shift: false, alt: false, key: key.into() }
    }

    /// Ctrl plus `key`.
    pub fn ctrl(key: &str) -> Self {
        Self { ctrl: true, ..Self::plain(key) }
    }

    /// Ctrl+Shift plus `key`.
    pub fn ctrl_shift(key: &str) -> Self {
        Self { shift: true, ..Self::ctrl(key) }
    }
}

/// Something the Shell must do in the outside world.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Bring the launcher window on screen and focus the search box.
    Show,
    /// Take the launcher window off screen. With `give_focus_back`, the app the person
    /// was using gets focus again; without it, focus is left to whatever comes next
    /// (an App just launched, say).
    Hide { give_focus_back: bool },
    /// Start an App, by its id from the app catalog.
    LaunchApp { id: String },
    /// Start an App with administrator rights, by its id from the app catalog.
    LaunchAppAsAdministrator { id: String },
    /// Open a File Explorer window on the folder `path` is in, with it selected.
    ShowInExplorer { path: String },
    /// Put this text on the clipboard.
    CopyToClipboard { text: String },
    /// Exit the launcher process.
    Quit,
    /// Report [`Input::TimerFired`] with `timer` once `after` has passed.
    StartTimer { timer: Timer, after: Duration },
    /// Keep this in app data, and give it back to [`Launcher::new`] next time.
    SaveFrecency(Frecency),
}

/// The Screen Model: what the UI should draw right now.
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenModel {
    pub visible: bool,
    pub view: View,
    /// The Action Panel, when it's open (over the View).
    pub action_panel: Option<ActionPanel>,
    /// The keys that open and close the Action Panel, for the hint in the footer.
    pub action_panel_shortcut: Shortcut,
}

/// The selected Result's Actions, to pick one by name (Ctrl+K).
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionPanel {
    /// What's typed in the panel's own search box.
    pub filter: String,
    /// The Actions matching `filter`, primary first.
    pub actions: Vec<ActionRow>,
    /// Index into `actions` of the Action that Enter runs.
    pub selected: Option<usize>,
}

/// One Action in the Action Panel.
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ActionRow {
    /// Unique within the panel.
    pub id: String,
    pub title: String,
    pub icon: Option<Icon>,
    /// The keys that run it without the panel: Enter for the primary Action,
    /// Ctrl+Enter for the secondary one.
    pub shortcut: Option<Shortcut>,
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum View {
    RootSearch(RootSearch),
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RootSearch {
    pub query: String,
    /// Changes only when the launcher itself sets `query` (clearing it after a Result
    /// runs, say), never when it is echoing what was typed. The search box adopts
    /// `query` when this changes, so fast typing is never overwritten by a late echo.
    pub query_revision: u32,
    pub results: Vec<ResultRow>,
    /// Index into `results` of the Result that Enter runs.
    pub selected: Option<usize>,
    /// What Enter does to the selected Result, such as "Open".
    pub primary_action: Option<String>,
}

/// One Result in a list View.
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ResultRow {
    /// Stable within the View, e.g. "spotlight/quit".
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub icon: Option<Icon>,
    /// Worked out from the query itself (a calculation), so it's drawn as an answer
    /// to the question typed rather than as one more thing that matched.
    pub answer: bool,
}

/// Which icon to draw for a Result. A reference, not image data: the Shell loads
/// the image on demand, so the Screen Model stays small.
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Icon {
    /// The icon Windows shows for an App, by its id from the app catalog.
    App { id: String },
    /// One of the launcher's own small pictures.
    Symbol { symbol: Symbol },
}

impl Icon {
    pub fn symbol(symbol: Symbol) -> Self {
        Icon::Symbol { symbol }
    }
}

/// The launcher's own small pictures, for Actions. Drawn from Windows' icon font, so
/// they match the rest of Windows.
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Symbol {
    /// Open in a new window.
    Window,
    /// Administrator rights.
    Shield,
    Folder,
    Copy,
}

impl ScreenModel {
    /// The Root Search view. Panics if another View is showing (useful in tests).
    pub fn root_search(&self) -> &RootSearch {
        match &self.view {
            View::RootSearch(r) => r,
        }
    }
}

pub struct Launcher {
    plugins: Vec<Box<dyn Plugin>>,
    visible: bool,
    query: String,
    query_revision: u32,
    /// Root Search Results for `query`, best first.
    results: Vec<RootResult>,
    /// Index into `results` of the selected Result (meaningless when there are none).
    selected: usize,
    /// Each Result picked from Root Search, as it looked then. An empty Root Search
    /// doesn't wait for Plugins that answer later, so their Results show like this.
    last_seen: HashMap<String, RootResult>,
    /// The id the next Root Search query gets.
    next_query: u32,
    /// The current query, while some Plugin still owes it an answer.
    pending: Option<search::Pending>,
    /// How often and how recently each Result was picked.
    frecency: Frecency,
    /// When the Input being handled happened.
    now: Timestamp,
    /// The Action Panel, while it's open.
    action_panel: Option<actions::OpenActionPanel>,
}

/// How many remembered Results an empty Root Search shows.
const EMPTY_ROOT_SEARCH_LIMIT: usize = 8;

impl Launcher {
    /// A launcher with these Plugins, remembering what was saved last time it ran
    /// ([`Effect::SaveFrecency`]).
    pub fn new(plugins: Vec<Box<dyn Plugin>>, frecency: Frecency) -> Self {
        Self {
            plugins,
            visible: false,
            query: String::new(),
            query_revision: 0,
            results: vec![],
            selected: 0,
            last_seen: HashMap::new(),
            next_query: 0,
            pending: None,
            frecency,
            now: Timestamp(0),
            action_panel: None,
        }
    }

    /// React to `input`, which happened at `now`.
    pub fn handle(&mut self, input: Input, now: Timestamp) -> Vec<Effect> {
        self.now = now;
        if let Input::Key(_) | Input::Shortcut(_) = input {
            // A key acts on what the query will show, not on what was left on screen
            // while Plugins were still answering.
            self.stop_waiting();
        }
        match input {
            Input::Hotkey if self.visible => self.hide(true),
            Input::Hotkey => self.show(),
            Input::QueryChanged(text) => {
                self.action_panel = None; // its Result may not be shown any more
                self.query = text;
                self.selected = 0;
                self.search()
            }
            Input::Key(key) if self.action_panel.is_some() => self.action_panel_key(key),
            Input::PointedAt(target) => {
                self.pointed_at(target);
                vec![]
            }
            Input::Clicked(target) => self.clicked(target),
            Input::RightClicked(target) => self.right_clicked(target),
            Input::ActionFilterChanged(text) => {
                self.filter_actions(text);
                vec![]
            }
            Input::Key(Key::Enter) => self.run_acted_on(PRIMARY),
            Input::Shortcut(shortcut) => self.shortcut_pressed(&shortcut),
            Input::Key(Key::Escape) => self.hide(true),
            Input::Key(Key::Up) => {
                self.selected = self.selected.saturating_sub(1);
                vec![]
            }
            Input::Key(Key::Down) => {
                self.selected = (self.selected + 1).min(self.results.len().saturating_sub(1));
                vec![]
            }
            Input::FocusLost if self.visible => self.hide(true),
            Input::FocusLost => vec![],
            Input::TrayQuit => vec![Effect::Quit],
            Input::LaunchedAgain => self.show(),
            Input::RootSearchResults { plugin, query, results } => {
                self.answer_arrived(&plugin, query, results);
                vec![]
            }
            Input::TimerFired(Timer::RootSearchDeadline(query)) => {
                self.deadline_passed(query);
                vec![]
            }
        }
    }

    fn show(&mut self) -> Vec<Effect> {
        self.visible = true;
        let mut effects = vec![Effect::Show];
        effects.extend(self.search()); // Apps may have been installed or removed since it was last open
        effects
    }

    /// Hide the launcher. Focus goes back to the app the person was using, unless
    /// something else should have it (an App just launched).
    fn hide(&mut self, give_focus_back: bool) -> Vec<Effect> {
        self.visible = false;
        self.action_panel = None;
        self.cancel_pending(); // nobody is looking: Plugins can stop working on it
        vec![Effect::Hide { give_focus_back }]
    }

    pub fn screen(&self) -> ScreenModel {
        ScreenModel {
            visible: self.visible,
            view: View::RootSearch(self.root_search()),
            action_panel: self.action_panel_screen(),
            action_panel_shortcut: actions::action_panel_shortcut(),
        }
    }

    fn root_search(&self) -> RootSearch {
        let results: Vec<ResultRow> = self.results.iter().map(|r| r.row.clone()).collect();
        let selected = (!results.is_empty()).then_some(self.selected);
        let primary_action =
            self.results.get(self.selected).and_then(|r| r.actions.get(PRIMARY)).map(|a| a.title.clone());
        RootSearch { query: self.query.clone(), query_revision: self.query_revision, results, selected, primary_action }
    }

    /// Count `result` as picked, for frecency and the empty Root Search.
    fn remember(&mut self, result: &RootResult) {
        self.frecency.pick(&result.row.id, self.now);
        self.last_seen.insert(result.row.id.clone(), result.clone());
        // Rust lesson: the closure reads `self.frecency` while `retain` changes
        // `self.last_seen`; the borrow checker allows it because they're different fields.
        self.last_seen.retain(|id, _| self.frecency.remembers(id));
    }

    /// The launcher itself changes the query (as opposed to echoing typing).
    fn set_query(&mut self, query: String) -> Vec<Effect> {
        self.query = query;
        self.query_revision = self.query_revision.wrapping_add(1);
        self.selected = 0;
        self.search()
    }
}

/// A Root Search Result plus what running it means.
#[derive(Clone)]
struct RootResult {
    row: ResultRow,
    source: Source,
    ranking: Ranking,
    /// Primary first, then secondary, then the rest.
    actions: Vec<ActionSpec>,
}

/// Where the primary and secondary Actions are in a Result's Actions.
const PRIMARY: usize = 0;
const SECONDARY: usize = 1;

/// Where a Root Search Result came from, so Enter can run it.
#[derive(Clone)]
enum Source {
    Command { plugin: usize, command_id: String },
    PluginResult { plugin: usize, result_id: String },
}
