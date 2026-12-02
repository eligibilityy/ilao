//! The Plugin Protocol: the one contract between the launcher and every Plugin
//! (ADR-0002). Built-in Plugins written in Rust implement [`Plugin`] directly;
//! TypeScript Plugins will speak the same protocol through the QuickJS Plugin Host.

/// A Plugin, as the launcher sees it.
pub trait Plugin: Send {
    fn manifest(&self) -> Manifest;

    /// The person ran one of this Plugin's Commands. The Plugin answers with what it
    /// wants the launcher to do.
    /// The person ran one of this Plugin's Commands.
    fn run_command(&mut self, _command_id: &str) -> Vec<Request> {
        vec![]
    }

    /// Candidate Results for a Root Search query. Only called for Plugins whose
    /// [`Manifest::root_search`] is set. The launcher matches and ranks them, so a
    /// Plugin may return every candidate it has.
    fn root_search(&mut self, _query: &str) -> Vec<ResultSpec> {
        vec![]
    }

    /// The person ran one of this Plugin's Results (its primary Action).
    fn run_result(&mut self, _result_id: &str) -> Vec<Request> {
        vec![]
    }
}

/// A Result as a Plugin describes it. Plain data.
#[derive(Debug, Clone, PartialEq)]
pub struct ResultSpec {
    /// Unique within the Plugin.
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub icon: Option<crate::Icon>,
}

/// Something a Plugin asks the launcher to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    /// Quit the whole launcher.
    QuitLauncher,
    /// Launch an App (by its id from the app catalog) and get out of its way.
    LaunchApp { id: String },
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
