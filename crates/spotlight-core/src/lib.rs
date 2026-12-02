//! The Launcher Core: all launcher behavior, with no UI, no Tauri and no Windows APIs.
//!
//! Input events go in ([`Launcher::handle`]), and the core answers with [`Effect`]s for
//! the Shell to carry out. [`Launcher::screen`] is the screen model the UI draws.
//! The core never reads the clock itself; anything time-based arrives as an input.
//!
//! The screen model and `Input` are also TypeScript types for the web UI:
//! `cargo test -p spotlight-core` regenerates them in `app/src/bindings/` (ts-rs).

pub mod protocol;
#[cfg(feature = "testing")]
pub mod testing;

use protocol::{Plugin, Request};
use serde::{Deserialize, Serialize};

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
    /// Exit the launcher process.
    Quit,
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
    /// What was run from Root Search, most recent first; shown when the query is empty.
    recent: Vec<RootResult>,
}

/// How many recently used Results an empty Root Search shows.
const RECENT_LIMIT: usize = 8;

impl Launcher {
    pub fn new(plugins: Vec<Box<dyn Plugin>>) -> Self {
        Self { plugins, visible: false, query: String::new(), query_revision: 0, results: vec![], selected: 0, recent: vec![] }
    }

    pub fn handle(&mut self, input: Input) -> Vec<Effect> {
        match input {
            Input::Hotkey if self.visible => self.hide(),
            Input::Hotkey => self.show(),
            Input::QueryChanged(text) => {
                self.query = text;
                self.search();
                vec![]
            }
            Input::Key(Key::Enter) => self.run_selected(),
            Input::Key(Key::Escape) => self.hide(),
            Input::Key(Key::Up) => {
                self.selected = self.selected.saturating_sub(1);
                vec![]
            }
            Input::Key(Key::Down) => {
                self.selected = (self.selected + 1).min(self.results.len().saturating_sub(1));
                vec![]
            }
            Input::FocusLost if self.visible => self.hide(),
            Input::FocusLost => vec![],
            Input::TrayQuit => vec![Effect::Quit],
            Input::LaunchedAgain => self.show(),
        }
    }

    fn show(&mut self) -> Vec<Effect> {
        self.visible = true;
        self.search(); // Apps may have been installed since it was last open
        vec![Effect::Show]
    }

    fn hide(&mut self) -> Vec<Effect> {
        self.visible = false;
        vec![Effect::Hide { give_focus_back: true }]
    }

    pub fn screen(&self) -> ScreenModel {
        ScreenModel {
            visible: self.visible,
            view: View::RootSearch(self.root_search()),
        }
    }

    fn run_selected(&mut self) -> Vec<Effect> {
        let Some(selected) = self.results.get(self.selected).cloned() else { return vec![] };
        self.remember(&selected);
        self.set_query(String::new());
        let requests = match &selected.source {
            Source::Command { plugin, command_id } => self.plugins[*plugin].run_command(command_id),
            Source::PluginResult { plugin, result_id } => self.plugins[*plugin].run_result(result_id),
        };
        let mut effects = vec![];
        for request in requests {
            match request {
                Request::QuitLauncher => effects.push(Effect::Quit),
                Request::LaunchApp { id } => {
                    self.visible = false;
                    effects.push(Effect::LaunchApp { id });
                    effects.push(Effect::Hide { give_focus_back: false });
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
    fn set_query(&mut self, query: String) {
        self.query = query;
        self.query_revision = self.query_revision.wrapping_add(1);
        self.search();
    }

    /// Recompute the Root Search Results for the current query: every Command, plus
    /// the Results of Plugins that opt in, that match the query, best match first.
    /// An empty query shows what was used recently instead.
    fn search(&mut self) {
        self.selected = 0;
        if self.query.is_empty() {
            self.results = self.recent.clone();
            return;
        }
        let mut results = vec![];
        for (plugin, p) in self.plugins.iter_mut().enumerate() {
            let m = p.manifest();
            for c in m.commands {
                results.push(RootResult {
                    row: ResultRow { id: format!("{}/{}", m.id, c.id), title: c.title, subtitle: m.name.clone(), icon: None },
                    source: Source::Command { plugin, command_id: c.id },
                });
            }
            if m.root_search {
                for r in p.root_search(&self.query) {
                    results.push(RootResult {
                        row: ResultRow {
                            id: format!("{}/{}", m.id, r.id),
                            title: r.title,
                            subtitle: r.subtitle,
                            icon: r.icon,
                        },
                        source: Source::PluginResult { plugin, result_id: r.id },
                    });
                }
            }
        }
        self.results = rank(&self.query, results);
    }
}

/// Fuzzy-match `query` against each Result's title and keep the matches, best first.
///
/// Typing a title's initials beats any other match (`vsc` puts Visual Studio Code
/// above VSCodium), as long as the query is at least two letters. Then the fuzzy
/// score decides; ties go to the shorter title, then alphabetical order, so the
/// order is stable.
fn rank(query: &str, results: Vec<RootResult>) -> Vec<RootResult> {
    use nucleo_matcher::{
        Config, Matcher, Utf32Str,
        pattern::{CaseMatching, Normalization, Pattern},
    };
    let pattern = Pattern::parse(query, CaseMatching::Ignore, Normalization::Smart);
    let mut matcher = Matcher::new(Config::DEFAULT);
    let mut buf = vec![];
    let typed: String = query.chars().filter(|c| !c.is_whitespace()).flat_map(char::to_lowercase).collect();
    let mut scored: Vec<(bool, u32, RootResult)> = results
        .into_iter()
        .filter_map(|r| {
            let score = pattern.score(Utf32Str::new(&r.row.title, &mut buf), &mut matcher)?;
            let by_initials = typed.chars().count() >= 2 && initials(&r.row.title).starts_with(&typed);
            Some((by_initials, score, r))
        })
        .collect();
    // Rust lesson: tuples and bools compare field by field (`true > false`), so
    // `b.cmp(a)` on the first two fields sorts initials first, then highest score.
    scored.sort_by(|(ia, a, ra), (ib, b, rb)| {
        (ib, b)
            .cmp(&(ia, a))
            .then(ra.row.title.len().cmp(&rb.row.title.len()))
            .then(ra.row.title.cmp(&rb.row.title))
    });
    scored.into_iter().map(|(_, _, r)| r).collect()
}

/// The first letter of each word, lowercased: "Visual Studio Code - Insiders" → "vsci".
fn initials(title: &str) -> String {
    title
        .split(|c: char| !c.is_alphanumeric())
        .filter_map(|word| word.chars().next())
        .flat_map(char::to_lowercase)
        .collect()
}

/// A Root Search Result plus what running it means.
#[derive(Clone)]
struct RootResult {
    row: ResultRow,
    source: Source,
}

/// Where a Root Search Result came from, so Enter can run it.
#[derive(Clone)]
enum Source {
    Command { plugin: usize, command_id: String },
    PluginResult { plugin: usize, result_id: String },
}
