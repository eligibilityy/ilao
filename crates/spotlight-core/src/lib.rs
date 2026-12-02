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
}

/// Something the Shell must do in the outside world.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Bring the launcher window on screen and focus the search box.
    Show,
    /// Take the launcher window off screen and give focus back to the previous app.
    Hide,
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
pub struct RootSearch {
    pub query: String,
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
}

impl Launcher {
    pub fn new(plugins: Vec<Box<dyn Plugin>>) -> Self {
        Self { plugins, visible: false, query: String::new() }
    }

    pub fn handle(&mut self, input: Input) -> Vec<Effect> {
        match input {
            Input::Hotkey if self.visible => self.hide(),
            Input::Hotkey => self.show(),
            Input::QueryChanged(text) => {
                self.query = text;
                vec![]
            }
            Input::Key(Key::Enter) => self.run_selected(),
            Input::Key(Key::Escape) => self.hide(),
            Input::FocusLost if self.visible => self.hide(),
            Input::FocusLost => vec![],
            Input::TrayQuit => vec![Effect::Quit],
            Input::LaunchedAgain => self.show(),
        }
    }

    fn show(&mut self) -> Vec<Effect> {
        self.visible = true;
        vec![Effect::Show]
    }

    fn hide(&mut self) -> Vec<Effect> {
        self.visible = false;
        vec![Effect::Hide]
    }

    pub fn screen(&self) -> ScreenModel {
        ScreenModel {
            visible: self.visible,
            view: View::RootSearch(self.root_search()),
        }
    }

    fn run_selected(&mut self) -> Vec<Effect> {
        let Some(selected) = self.selected_result() else { return vec![] };
        let requests = self.plugins[selected.plugin].run_command(&selected.command_id);
        requests
            .into_iter()
            .map(|r| match r {
                Request::QuitLauncher => Effect::Quit,
            })
            .collect()
    }

    fn root_search(&self) -> RootSearch {
        let results: Vec<ResultRow> = self.root_results().into_iter().map(|r| r.row).collect();
        let selected = (!results.is_empty()).then_some(0);
        RootSearch { query: self.query.clone(), results, selected }
    }

    /// The Result Enter would run: for now always the first.
    fn selected_result(&self) -> Option<RootResult> {
        self.root_results().into_iter().next()
    }

    /// Commands whose title contains the query, ignoring case, with where they came from.
    fn root_results(&self) -> Vec<RootResult> {
        let needle = self.query.to_lowercase();
        let mut results = vec![];
        for (plugin, p) in self.plugins.iter().enumerate() {
            let m = p.manifest();
            for c in m.commands {
                if c.title.to_lowercase().contains(&needle) {
                    results.push(RootResult {
                        plugin,
                        row: ResultRow { id: format!("{}/{}", m.id, c.id), title: c.title, subtitle: m.name.clone() },
                        command_id: c.id,
                    });
                }
            }
        }
        results
    }
}

/// A Root Search Result plus what running it means.
struct RootResult {
    plugin: usize,
    command_id: String,
    row: ResultRow,
}
