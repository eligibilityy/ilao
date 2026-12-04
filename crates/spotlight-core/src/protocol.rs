use std::time::Duration;

use serde::{Deserialize, Serialize};

pub const MANIFEST_SCHEMA: &str = include_str!("../plugins/manifest.schema.json");
pub const MANIFEST_SCHEMA_FILE_NAME: &str = "manifest.schema.json";

use crate::{Icon, Shortcut};

pub trait Plugin: Send {
    fn manifest(&self) -> Manifest;

    fn run_command(&mut self, _run: &CommandRun) -> Answer {
        Answer::Now(vec![])
    }

    fn root_search(&mut self, _query: &RootSearchQuery) -> RootSearchAnswer {
        RootSearchAnswer::Now(vec![])
    }

    fn cancel_root_search(&mut self, _query: QueryId) {}

    fn run_action(&mut self, _run: &ActionRun) -> Answer {
        Answer::Now(vec![])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunId(pub u32);

#[derive(Debug, Clone, PartialEq)]
pub struct CommandRun {
    pub id: RunId,
    pub command_id: String,
    pub query: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActionRun {
    pub id: RunId,
    pub result_id: String,
    pub action_id: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Answer {
    Now(Vec<Request>),
    Later,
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

#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "../../../packages/api/src/bindings/"))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultSpec {
    pub id: String,
    pub title: String,
    #[serde(default)]
    #[cfg_attr(test, ts(as = "Option<String>", optional))]
    pub subtitle: String,
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
    pub icon: Option<Icon>,
    #[serde(default)]
    #[cfg_attr(test, ts(as = "Option<Ranking>", optional))]
    pub ranking: Ranking,
    #[serde(default)]
    #[cfg_attr(test, ts(as = "Option<Vec<ActionSpec>>", optional))]
    pub actions: Vec<ActionSpec>,
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
    pub completion: Option<String>,
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "../../../packages/api/src/bindings/"))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionSpec {
    pub id: String,
    pub title: String,
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
    pub icon: Option<Icon>,
    /// Ignored on the first two Actions. The launcher keeps Ctrl+K and the text-editing
    /// chords (Ctrl with A, C, V, X, Y, Z, Backspace, Delete, arrows, Home, End, and
    /// Ctrl+Shift+Z) for itself.
    #[serde(default)]
    #[cfg_attr(test, ts(optional))]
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

#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "../../../packages/api/src/bindings/"))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Ranking {
    #[default]
    ByTitle,
    FromQuery,
}

/// Why a Plugin couldn't answer. The launcher puts the Plugin's name in front of it.
#[derive(Debug, Clone, PartialEq)]
pub enum PluginFailure {
    /// An uncaught error, written as JavaScript shows it, such as `TypeError: x is undefined`.
    Threw(String),
    /// It ran longer than its time limit and was stopped.
    TookTooLong(Duration),
    /// It went over its memory cap, in bytes, and was stopped.
    TooMuchMemory(usize),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    QuitLauncher,
    LaunchApp { id: String },
    LaunchAppAsAdministrator { id: String },
    ShowInExplorer { path: String },
    CopyToClipboard { text: String },
    Open { target: String },
    SetQuery { text: String },
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "../../../packages/api/src/bindings/"))]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Manifest {
    #[serde(rename = "$schema", default)]
    #[cfg_attr(test, ts(optional))]
    pub schema: Option<String>,
    pub id: String,
    pub name: String,
    pub api_version: u32,
    #[serde(default)]
    #[cfg_attr(test, ts(as = "Option<Vec<CommandSpec>>", optional))]
    pub commands: Vec<CommandSpec>,
    #[serde(default)]
    #[cfg_attr(test, ts(as = "Option<bool>", optional))]
    pub root_search: bool,
    #[serde(default)]
    #[cfg_attr(test, ts(as = "Option<bool>", optional))]
    pub bangs: bool,
    #[serde(default)]
    #[cfg_attr(test, ts(as = "Option<Vec<FallbackSpec>>", optional))]
    pub fallbacks: Vec<FallbackSpec>,
    #[serde(default)]
    #[cfg_attr(test, ts(as = "Option<Vec<Permission>>", optional))]
    pub permissions: Vec<Permission>,
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "../../../packages/api/src/bindings/"))]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommandSpec {
    pub id: String,
    pub title: String,
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "../../../packages/api/src/bindings/"))]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FallbackSpec {
    pub id: String,
    pub title: String,
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export, export_to = "../../../packages/api/src/bindings/"))]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Permission {
    Network,
    ClipboardRead,
    ClipboardWrite,
    Paste,
    Open,
    RunProcess,
    System,
}

impl Permission {
    pub fn name(self) -> &'static str {
        match self {
            Permission::Network => "network",
            Permission::ClipboardRead => "clipboard-read",
            Permission::ClipboardWrite => "clipboard-write",
            Permission::Paste => "paste",
            Permission::Open => "open",
            Permission::RunProcess => "run-process",
            Permission::System => "system",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_published_manifest_schema_matches_the_manifest_type() {
        let schema = serde_json::to_string_pretty(&schemars::schema_for!(Manifest)).unwrap() + "\n";
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/plugins/manifest.schema.json");
        if schema != MANIFEST_SCHEMA.replace("\r\n", "\n") {
            std::fs::write(path, &schema).unwrap();
            panic!("plugins/manifest.schema.json was out of date and has been rewritten. Run the tests again.");
        }
    }

    #[test]
    fn the_bangs_manifest_is_valid() {
        let manifest: Manifest = serde_json::from_str(include_str!("../../../plugins/bangs/manifest.json")).unwrap();
        assert!(manifest.bangs);
    }
}
