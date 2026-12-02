//! The "Spotlight" Built-in Plugin: Commands about the launcher itself.

use spotlight_core::protocol::{CommandSpec, Manifest, Plugin, Request};

pub struct LauncherPlugin;

impl Plugin for LauncherPlugin {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: "spotlight".into(),
            name: "Spotlight".into(),
            commands: vec![CommandSpec { id: "quit".into(), title: "Quit Spotlight".into() }],
            root_search: false,
        }
    }

    fn run_command(&mut self, command_id: &str) -> Vec<Request> {
        match command_id {
            "quit" => vec![Request::QuitLauncher],
            _ => vec![],
        }
    }
}
