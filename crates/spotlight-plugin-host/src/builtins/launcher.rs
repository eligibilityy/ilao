use spotlight_core::{
    AppFolder,
    protocol::{Answer, CommandRun, CommandSpec, Manifest, Plugin, Request},
};

pub struct LauncherPlugin;

impl Plugin for LauncherPlugin {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: "spotlight".into(),
            name: "Spotlight".into(),
            commands: vec![
                CommandSpec::new("quit", "Quit Spotlight"),
                CommandSpec::new("open-themes-folder", "Open Themes Folder"),
                CommandSpec::new("open-plugins-folder", "Open Plugins Folder"),
            ],
            ..Manifest::default()
        }
    }

    fn run_command(&mut self, run: &CommandRun) -> Answer {
        Answer::Now(match run.command_id.as_str() {
            "quit" => vec![Request::QuitLauncher],
            "open-themes-folder" => vec![Request::OpenFolder { folder: AppFolder::Themes }],
            "open-plugins-folder" => vec![Request::OpenFolder { folder: AppFolder::Plugins }],
            _ => vec![],
        })
    }
}
