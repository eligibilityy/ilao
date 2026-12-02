//! The Launcher Core: all launcher behavior, with no UI, no Tauri and no Windows APIs.
//!
//! Input events go in ([`Launcher::handle`]), and the core answers with [`Effect`]s for
//! the Shell to carry out. [`Launcher::screen`] is the screen model the UI draws.
//! The core never reads the clock itself; anything time-based arrives as an input.

pub mod protocol;
#[cfg(feature = "testing")]
pub mod testing;

use protocol::{Plugin, Request};
use serde::{Deserialize, Serialize};

/// Something the person did, as the Shell reports it.
///
/// Arrives from the web UI as JSON, e.g. `{ "type": "queryChanged", "value": "qu" }`.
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
}

/// Keys the launcher reacts to (everything else is typing, reported as `QueryChanged`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Key {
    Enter,
    Escape,
}

/// Something the Shell must do in the outside world.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub enum Effect {
    /// Bring the launcher window on screen and focus the search box.
    Show,
    /// Take the launcher window off screen and give focus back to the previous app.
    Hide,
    /// Exit the launcher process.
    Quit,
}

/// What the UI should draw right now.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Screen {
    pub visible: bool,
    pub view: View,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum View {
    RootSearch(RootSearch),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RootSearch {
    pub query: String,
    pub results: Vec<ResultRow>,
}

/// One Result in a list View.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ResultRow {
    /// Stable within the View, e.g. "spotlight/quit".
    pub id: String,
    pub title: String,
    pub subtitle: String,
}

impl Screen {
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
            Input::Hotkey => {
                self.visible = true;
                vec![Effect::Show]
            }
            Input::QueryChanged(text) => {
                self.query = text;
                vec![]
            }
            Input::Key(Key::Enter) => self.run_selected(),
            Input::Key(Key::Escape) => self.hide(),
            Input::FocusLost if self.visible => self.hide(),
            Input::FocusLost => vec![],
        }
    }

    fn hide(&mut self) -> Vec<Effect> {
        self.visible = false;
        vec![Effect::Hide]
    }

    pub fn screen(&self) -> Screen {
        Screen {
            visible: self.visible,
            view: View::RootSearch(RootSearch { query: self.query.clone(), results: self.root_results() }),
        }
    }

    fn run_selected(&mut self) -> Vec<Effect> {
        let Some(entry) = self.root_entries().into_iter().next() else { return vec![] };
        let requests = self.plugins[entry.plugin].run_command(&entry.command_id);
        requests
            .into_iter()
            .map(|r| match r {
                Request::QuitLauncher => Effect::Quit,
            })
            .collect()
    }

    fn root_results(&self) -> Vec<ResultRow> {
        self.root_entries().into_iter().map(|e| e.row).collect()
    }

    /// Commands whose title contains the query, ignoring case, with where they came from.
    fn root_entries(&self) -> Vec<RootEntry> {
        let needle = self.query.to_lowercase();
        let mut entries = vec![];
        for (plugin, p) in self.plugins.iter().enumerate() {
            let m = p.manifest();
            for c in m.commands {
                if c.title.to_lowercase().contains(&needle) {
                    entries.push(RootEntry {
                        plugin,
                        row: ResultRow { id: format!("{}/{}", m.id, c.id), title: c.title, subtitle: m.name.clone() },
                        command_id: c.id,
                    });
                }
            }
        }
        entries
    }
}

/// A Root Search Result plus what running it means.
struct RootEntry {
    plugin: usize,
    command_id: String,
    row: ResultRow,
}
