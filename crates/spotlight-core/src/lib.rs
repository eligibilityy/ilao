//! The Launcher Core: all launcher behavior, with no UI, no Tauri and no Windows APIs.
//!
//! Input events go in ([`Launcher::handle`]), and the core answers with [`Effect`]s for
//! the Shell to carry out. [`Launcher::screen`] is the screen model the UI draws.
//! The core never reads the clock itself; anything time-based arrives as an input.
//!
//! The screen model and `Input` are also TypeScript types for the web UI:
//! `cargo test -p spotlight-core` regenerates them in `app/src/bindings/` (ts-rs).

pub mod protocol;
mod ranking;
mod search;
#[cfg(feature = "testing")]
pub mod testing;

use std::time::Duration;

use protocol::{Plugin, QueryId, Ranking, Request, ResultSpec};
use serde::{Deserialize, Serialize};

/// How long Plugins have to answer a Root Search query before the Results that are
/// in are shown. Answers after it are late and go below the selection. A keystroke
/// has 16 ms to reach the screen; this leaves the rest for ranking, the trip to the
/// page and drawing.
pub const ROOT_SEARCH_DEADLINE: Duration = Duration::from_millis(8);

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
    /// Put this text on the clipboard.
    CopyToClipboard { text: String },
    /// Exit the launcher process.
    Quit,
    /// Report [`Input::TimerFired`] with `timer` once `after` has passed.
    StartTimer { timer: Timer, after: Duration },
}

/// The Screen Model: what the UI should draw right now.
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenModel {
    pub visible: bool,
    pub view: View,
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
}

/// Which icon to draw for a Result. A reference, not image data: the Shell loads
/// the image on demand, so the Screen Model stays small.
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Icon {
    /// The icon Windows shows for an App, by its id from the app catalog.
    App { id: String },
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
    /// What was run from Root Search, most recent first, as last seen; shown when
    /// the query is empty.
    recent: Vec<RootResult>,
    /// The id the next Root Search query gets.
    next_query: u32,
    /// The current query, while some Plugin still owes it an answer.
    pending: Option<search::Pending>,
}

/// How many recently used Results an empty Root Search shows.
const RECENT_LIMIT: usize = 8;

impl Launcher {
    pub fn new(plugins: Vec<Box<dyn Plugin>>) -> Self {
        Self {
            plugins,
            visible: false,
            query: String::new(),
            query_revision: 0,
            results: vec![],
            selected: 0,
            recent: vec![],
            next_query: 0,
            pending: None,
        }
    }

    pub fn handle(&mut self, input: Input) -> Vec<Effect> {
        if let Input::Key(_) = input {
            // A key acts on what the query will show, not on what was left on screen
            // while Plugins were still answering.
            self.stop_waiting();
        }
        match input {
            Input::Hotkey if self.visible => self.hide(true),
            Input::Hotkey => self.show(),
            Input::QueryChanged(text) => {
                self.query = text;
                self.selected = 0;
                self.search()
            }
            Input::Key(Key::Enter) => self.run_selected(),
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
        self.cancel_pending(); // nobody is looking: Plugins can stop working on it
        vec![Effect::Hide { give_focus_back }]
    }

    pub fn screen(&self) -> ScreenModel {
        ScreenModel { visible: self.visible, view: View::RootSearch(self.root_search()) }
    }

    fn run_selected(&mut self) -> Vec<Effect> {
        let Some(selected) = self.results.get(self.selected).cloned() else { return vec![] };
        self.remember(&selected);
        let mut effects = self.set_query(String::new());
        let requests = match &selected.source {
            Source::Command { plugin, command_id } => self.plugins[*plugin].run_command(command_id),
            Source::PluginResult { plugin, result_id } => self.plugins[*plugin].run_result(result_id),
        };
        for request in requests {
            match request {
                Request::QuitLauncher => effects.push(Effect::Quit),
                Request::LaunchApp { id } => {
                    effects.push(Effect::LaunchApp { id });
                    effects.extend(self.hide(false));
                }
                Request::CopyToClipboard { text } => {
                    effects.push(Effect::CopyToClipboard { text });
                    effects.extend(self.hide(true)); // so the answer can be pasted at once
                }
            }
        }
        effects
    }

    fn root_search(&self) -> RootSearch {
        let results: Vec<ResultRow> = self.results.iter().map(|r| r.row.clone()).collect();
        let selected = (!results.is_empty()).then_some(self.selected);
        RootSearch { query: self.query.clone(), query_revision: self.query_revision, results, selected }
    }

    /// Put `result` at the top of the recently used list.
    fn remember(&mut self, result: &RootResult) {
        self.recent.retain(|r| r.row.id != result.row.id);
        self.recent.insert(0, result.clone());
        self.recent.truncate(RECENT_LIMIT);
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
}

/// Where a Root Search Result came from, so Enter can run it.
#[derive(Clone)]
enum Source {
    Command { plugin: usize, command_id: String },
    PluginResult { plugin: usize, result_id: String },
}
