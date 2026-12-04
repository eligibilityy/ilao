use spotlight_core::protocol::{Answer, CommandRun, CommandSpec, Manifest, Plugin, Request};

pub struct LauncherPlugin;

impl Plugin for LauncherPlugin {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: "spotlight".into(),
            name: "Spotlight".into(),
            commands: vec![CommandSpec::new("quit", "Quit Spotlight")],
            ..Manifest::default()
        }
    }

    fn run_command(&mut self, run: &CommandRun) -> Answer {
        Answer::Now(match run.command_id.as_str() {
            "quit" => vec![Request::QuitLauncher],
            _ => vec![],
        })
    }
}
