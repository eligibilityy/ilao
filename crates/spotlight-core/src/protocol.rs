//! The Plugin Protocol: the one contract between the launcher and every Plugin
//! (ADR-0002). Built-in Plugins written in Rust implement [`Plugin`] directly;
//! TypeScript Plugins will speak the same protocol through the QuickJS Plugin Host.

use std::time::Duration;

use crate::{Icon, Shortcut};

/// A Plugin, as the launcher sees it.
pub trait Plugin: Send {
    fn manifest(&self) -> Manifest;

    /// The person ran one of this Plugin's Commands. The Plugin answers with what it
    /// wants the launcher to do.
    fn run_command(&mut self, _command_id: &str) -> Vec<Request> {
        vec![]
    }

    /// Candidate Results for a Root Search query. Only called for Plugins whose
    /// [`Manifest::root_search`] is set. The launcher matches and ranks them, so a
    /// Plugin may return every candidate it has.
    ///
    /// A Plugin that can answer at once does; one that can't says it will answer
    /// later, and its Results come back to the launcher tagged with the query's id.
    /// Answers after the query's deadline are shown below the selection.
    fn root_search(&mut self, _query: &RootSearchQuery) -> RootSearchAnswer {
        RootSearchAnswer::Now(vec![])
    }

    /// A newer query replaced this one: stop working on it. Any answer to it is
    /// ignored anyway.
    fn cancel_root_search(&mut self, _query: QueryId) {}

    /// The person ran one of the Actions of one of this Plugin's Results.
    fn run_action(&mut self, _result_id: &str, _action_id: &str) -> Vec<Request> {
        vec![]
    }
}

/// One Root Search query, as a Plugin receives it.
#[derive(Debug, Clone, PartialEq)]
pub struct RootSearchQuery {
    pub id: QueryId,
    pub text: String,
    /// How long the Plugin has before its answer counts as late.
    pub deadline: Duration,
}

/// Identifies one Root Search query, so a late answer can be matched to it (or
/// ignored, if a newer query replaced it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueryId(pub u32);

/// A Plugin's answer to a Root Search query.
#[derive(Debug, Clone, PartialEq)]
pub enum RootSearchAnswer {
    /// Here are my Results.
    Now(Vec<ResultSpec>),
    /// I'll send them later, tagged with the query's id.
    Later,
}

/// A Result as a Plugin describes it. Plain data.
#[derive(Debug, Clone, PartialEq)]
pub struct ResultSpec {
    /// Unique within the Plugin.
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub icon: Option<Icon>,
    pub ranking: Ranking,
    /// What the person can do with it. The first is its primary Action (Enter), the
    /// second its secondary Action (Ctrl+Enter); the Action Panel lists them all.
    pub actions: Vec<ActionSpec>,
}

/// Something the person can do with a Result, as a Plugin describes it.
#[derive(Debug, Clone, PartialEq)]
pub struct ActionSpec {
    /// Unique within the Result; handed back to [`Plugin::run_action`].
    pub id: String,
    pub title: String,
    pub icon: Option<Icon>,
    /// Runs it straight away, without opening the Action Panel. Ignored on the first
    /// two Actions (Enter and Ctrl+Enter run those), and taken by the launcher if it
    /// is Ctrl+K or a key that edits text in the search box (Ctrl+A, C, V, X, Y, Z,
    /// Ctrl+Shift+Z, Ctrl with Backspace, Delete, the arrows, Home or End).
    pub shortcut: Option<Shortcut>,
}

impl ActionSpec {
    pub fn new(id: &str, title: &str) -> Self {
        Self { id: id.into(), title: title.into(), icon: None, shortcut: None }
    }

    /// Rust lesson: a method that takes `self` by value and returns it changed lets
    /// calls chain, like a TypeScript builder: `ActionSpec::new(..).with_icon(..)`.
    pub fn with_icon(self, icon: Icon) -> Self {
        Self { icon: Some(icon), ..self }
    }

    pub fn with_shortcut(self, shortcut: Shortcut) -> Self {
        Self { shortcut: Some(shortcut), ..self }
    }
}

/// How Root Search places a Plugin's Result.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Ranking {
    /// A candidate: shown only if its title matches the query, ranked by how well.
    #[default]
    ByTitle,
    /// The Plugin worked this Result out from the query itself (a calculation), so
    /// matching the title makes no sense: it goes first.
    FromQuery,
}

/// Something a Plugin asks the launcher to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    /// Quit the whole launcher.
    QuitLauncher,
    /// Launch an App (by its id from the app catalog) and get out of its way.
    LaunchApp { id: String },
    /// The same, with administrator rights (Windows asks the person first).
    LaunchAppAsAdministrator { id: String },
    /// Open the folder a file is in, with the file selected.
    ShowInExplorer { path: String },
    /// Copy this text and give focus back, so the person can paste it right away.
    CopyToClipboard { text: String },
}

/// Everything the launcher needs to know about a Plugin up front. Plain data.
#[derive(Debug, Clone, PartialEq)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub commands: Vec<CommandSpec>,
    /// Whether this Plugin adds Results to Root Search.
    pub root_search: bool,
}

/// One Command a Plugin offers.
#[derive(Debug, Clone, PartialEq)]
pub struct CommandSpec {
    pub id: String,
    pub title: String,
}
