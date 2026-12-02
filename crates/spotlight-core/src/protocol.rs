//! The Plugin Protocol: the one contract between the launcher and every Plugin
//! (ADR-0002). Built-in Plugins written in Rust implement [`Plugin`] directly;
//! TypeScript Plugins will speak the same protocol through the QuickJS Plugin Host.

/// A Plugin, as the launcher sees it.
pub trait Plugin: Send {
    fn manifest(&self) -> Manifest;

    /// The person ran one of this Plugin's Commands. The Plugin answers with what it
    /// wants the launcher to do.
    fn run_command(&mut self, command_id: &str) -> Vec<Request>;
}

/// Something a Plugin asks the launcher to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    /// Quit the whole launcher.
    QuitLauncher,
}

/// Everything the launcher needs to know about a Plugin up front. Plain data.
#[derive(Debug, Clone, PartialEq)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub commands: Vec<CommandSpec>,
}

/// One Command a Plugin offers.
#[derive(Debug, Clone, PartialEq)]
pub struct CommandSpec {
    pub id: String,
    pub title: String,
}
