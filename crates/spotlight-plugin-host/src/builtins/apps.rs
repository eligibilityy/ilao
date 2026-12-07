use spotlight_core::{
    Icon, Shortcut, Symbol,
    protocol::{
        ActionRun, ActionSpec, Answer, Manifest, Plugin, Ranking, Request, ResultSpec, RootSearchAnswer,
        RootSearchQuery,
    },
};

use crate::{App, AppCatalog};

pub struct AppsPlugin {
    pub catalog: Box<dyn AppCatalog>,
}

impl Plugin for AppsPlugin {
    fn manifest(&self) -> Manifest {
        Manifest { id: "apps".into(), name: "Apps".into(), commands: vec![], root_search: true, ..Manifest::default() }
            .with_icon_and_color(Symbol::Window, "#0090ff")
    }

    fn root_search(&mut self, _query: &RootSearchQuery) -> RootSearchAnswer {
        let apps = self
            .catalog
            .apps()
            .into_iter()
            .map(|app| ResultSpec {
                icon: Some(Icon::App { id: app.id.clone() }),
                actions: actions(&app),
                completion: None,
                detail: None,
                id: app.id,
                title: app.name,
                subtitle: "App".into(),
                ranking: Ranking::ByTitle,
                search_terms: vec![],
                answer: false,
            })
            .collect();
        RootSearchAnswer::Now(apps)
    }

    fn run_action(&mut self, run: &ActionRun) -> Answer {
        let id = run.result_id.clone();
        let path = || self.catalog.apps().into_iter().find(|app| app.id == run.result_id).and_then(|app| app.path);
        Answer::Now(match run.action_id.as_str() {
            OPEN => vec![Request::LaunchApp { id }],
            RUN_AS_ADMINISTRATOR => vec![Request::LaunchAppAsAdministrator { id }],
            OPEN_FILE_LOCATION => path().map(|path| Request::ShowInExplorer { path }).into_iter().collect(),
            COPY_PATH => path().map(|text| Request::CopyToClipboard { text }).into_iter().collect(),
            _ => vec![],
        })
    }
}

const OPEN: &str = "open";
const RUN_AS_ADMINISTRATOR: &str = "run-as-administrator";
const OPEN_FILE_LOCATION: &str = "open-file-location";
const COPY_PATH: &str = "copy-path";

fn actions(app: &App) -> Vec<ActionSpec> {
    let open = ActionSpec::new(OPEN, "Open").with_icon(Icon::symbol(Symbol::Window));
    if app.path.is_none() {
        return vec![open];
    }
    vec![
        open,
        ActionSpec::new(RUN_AS_ADMINISTRATOR, "Run as Administrator").with_icon(Icon::symbol(Symbol::Shield)),
        ActionSpec::new(OPEN_FILE_LOCATION, "Open File Location")
            .with_icon(Icon::symbol(Symbol::Folder))
            .with_shortcut(Shortcut::ctrl_shift("F")),
        ActionSpec::new(COPY_PATH, "Copy Path")
            .with_icon(Icon::symbol(Symbol::Copy))
            .with_shortcut(Shortcut::ctrl_shift("C")),
    ]
}
