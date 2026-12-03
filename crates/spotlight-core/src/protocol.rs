use std::time::Duration;

use crate::{Icon, Shortcut};

pub trait Plugin: Send {
    fn manifest(&self) -> Manifest;

    fn run_command(&mut self, _command_id: &str) -> Vec<Request> {
        vec![]
    }

    fn root_search(&mut self, _query: &RootSearchQuery) -> RootSearchAnswer {
        RootSearchAnswer::Now(vec![])
    }

    fn cancel_root_search(&mut self, _query: QueryId) {}

    fn run_action(&mut self, _result_id: &str, _action_id: &str) -> Vec<Request> {
        vec![]
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RootSearchQuery {
    pub id: QueryId,
    pub text: String,
    pub deadline: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueryId(pub u32);

#[derive(Debug, Clone, PartialEq)]
pub enum RootSearchAnswer {
    Now(Vec<ResultSpec>),
    Later,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResultSpec {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub icon: Option<Icon>,
    pub ranking: Ranking,
    pub actions: Vec<ActionSpec>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActionSpec {
    pub id: String,
    pub title: String,
    pub icon: Option<Icon>,
    /// Ignored on the first two Actions. The launcher keeps Ctrl+K and the text-editing
    /// chords (Ctrl with A, C, V, X, Y, Z, Backspace, Delete, arrows, Home, End, and
    /// Ctrl+Shift+Z) for itself.
    pub shortcut: Option<Shortcut>,
}

impl ActionSpec {
    pub fn new(id: &str, title: &str) -> Self {
        Self { id: id.into(), title: title.into(), icon: None, shortcut: None }
    }

    pub fn with_icon(self, icon: Icon) -> Self {
        Self { icon: Some(icon), ..self }
    }

    pub fn with_shortcut(self, shortcut: Shortcut) -> Self {
        Self { shortcut: Some(shortcut), ..self }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Ranking {
    #[default]
    ByTitle,
    FromQuery,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    QuitLauncher,
    LaunchApp { id: String },
    LaunchAppAsAdministrator { id: String },
    ShowInExplorer { path: String },
    CopyToClipboard { text: String },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub commands: Vec<CommandSpec>,
    pub root_search: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CommandSpec {
    pub id: String,
    pub title: String,
}
