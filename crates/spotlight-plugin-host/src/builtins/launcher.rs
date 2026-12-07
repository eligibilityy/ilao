use spotlight_core::{
    AppFolder, Symbol,
    protocol::{Answer, CommandRun, CommandSpec, Manifest, Plugin, Request},
};

pub struct LauncherPlugin;

impl Plugin for LauncherPlugin {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: "spotlight".into(),
            name: "Spotlight".into(),
            commands: vec![
                CommandSpec::new("quit", "Quit Spotlight")
                    .with_icon(Symbol::Power)
                    .described("Closes Spotlight until you start it again."),
                CommandSpec::new("open-themes-folder", "Open Themes Folder")
                    .with_icon(Symbol::Folder)
                    .described("Shows the folder your Theme files live in."),
                CommandSpec::new("open-plugins-folder", "Open Plugins Folder")
                    .with_icon(Symbol::Folder)
                    .described("Shows the folder installed Plugins live in."),
            ],
            ..Manifest::default()
        }
        .described("Spotlight's own Commands.")
        .with_icon_and_color(Symbol::Search, "#5b8def")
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
