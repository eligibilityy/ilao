//! The Plugin Protocol: the one contract between the launcher and every Plugin
//! (ADR-0002). Built-in Plugins written in Rust implement [`Plugin`] directly;
//! TypeScript Plugins will speak the same protocol through the QuickJS Plugin Host.

use std::time::Duration;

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

    /// The person ran one of this Plugin's Results (its primary Action).
    fn run_result(&mut self, _result_id: &str) -> Vec<Request> {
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
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ResultSpec {
    /// Unique within the Plugin.
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub icon: Option<crate::Icon>,
    pub ranking: Ranking,
}

/// How Root Search places a Plugin's Result.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Ranking {
    /// A candidate: shown only if its title matches the query, ranked by how well.
    #[default]
    ByTitle,
    /// The Plugin worked this Result out from the query itself (a calculation), so
    /// matching the title makes no sense: it goes first.
    Top,
}

/// Something a Plugin asks the launcher to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    /// Quit the whole launcher.
    QuitLauncher,
    /// Launch an App (by its id from the app catalog) and get out of its way.
    LaunchApp { id: String },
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
