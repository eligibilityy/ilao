use ilao_core::{
    AppFolder, Symbol,
    protocol::{Answer, CommandRun, CommandSpec, Manifest, Plugin, Request},
};

pub struct LauncherPlugin;

impl Plugin for LauncherPlugin {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: "ilao".into(),
            name: "ilao".into(),
            commands: vec![
                CommandSpec::new("quit", "Quit ilao")
                    .with_icon(Symbol::Power)
                    .described("Closes ilao until you start it again."),
                CommandSpec::new("set-up", "Set Up ilao")
                    .with_icon(Symbol::Play)
                    .described("Shows the setup from ilao's first start again."),
                CommandSpec::new("check-for-updates", "Check for Updates")
                    .with_icon(Symbol::Restart)
                    .described("Looks for a new version of ilao, and installs it if you choose to."),
                CommandSpec::new("open-themes-folder", "Open Themes Folder")
                    .with_icon(Symbol::Folder)
                    .described("Shows the folder your Theme files live in."),
                CommandSpec::new("open-plugins-folder", "Open Plugins Folder")
                    .with_icon(Symbol::Folder)
                    .described("Shows the folder installed Plugins live in."),
            ],
            ..Manifest::default()
        }
        .described("ilao's own Commands.")
        .with_icon_and_color(Symbol::Search, "#5b8def")
    }

    fn run_command(&mut self, run: &CommandRun) -> Answer {
        Answer::Now(match run.command_id.as_str() {
            "quit" => vec![Request::QuitLauncher],
            "set-up" => vec![Request::SetUp],
            "check-for-updates" => vec![Request::CheckForUpdates],
            "open-themes-folder" => vec![Request::OpenFolder { folder: AppFolder::Themes }],
            "open-plugins-folder" => vec![Request::OpenFolder { folder: AppFolder::Plugins }],
            _ => vec![],
        })
    }
}
