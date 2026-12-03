//! The "Apps" Built-in Plugin: every App in the Start menu's All apps, in Root Search.

use spotlight_core::{
    Icon, Shortcut, Symbol,
    protocol::{ActionSpec, Manifest, Plugin, Ranking, Request, ResultSpec, RootSearchAnswer, RootSearchQuery},
};

use crate::{App, AppCatalog};

pub struct AppsPlugin {
    pub catalog: Box<dyn AppCatalog>,
}

impl Plugin for AppsPlugin {
    fn manifest(&self) -> Manifest {
        Manifest { id: "apps".into(), name: "Apps".into(), commands: vec![], root_search: true }
    }

    /// Every App; the launcher does the matching. Asked each time, so Apps installed
    /// while the launcher runs show up.
    fn root_search(&mut self, _query: &RootSearchQuery) -> RootSearchAnswer {
        let apps = self
            .catalog
            .apps()
            .into_iter()
            .map(|app| ResultSpec {
                icon: Some(Icon::App { id: app.id.clone() }),
                actions: actions(&app),
                id: app.id,
                title: app.name,
                subtitle: "App".into(),
                ranking: Ranking::ByTitle,
            })
            .collect();
        RootSearchAnswer::Now(apps)
    }

    fn run_action(&mut self, result_id: &str, action_id: &str) -> Vec<Request> {
        let id = result_id.to_string();
        let path = || self.catalog.apps().into_iter().find(|app| app.id == result_id).and_then(|app| app.path);
        match action_id {
            OPEN => vec![Request::LaunchApp { id }],
            RUN_AS_ADMINISTRATOR => vec![Request::LaunchAppAsAdministrator { id }],
            OPEN_FILE_LOCATION => path().map(|path| Request::ShowInExplorer { path }).into_iter().collect(),
            COPY_PATH => path().map(|text| Request::CopyToClipboard { text }).into_iter().collect(),
            _ => vec![],
        }
    }
}

// The Apps' Actions, by id.
const OPEN: &str = "open";
const RUN_AS_ADMINISTRATOR: &str = "run-as-administrator";
const OPEN_FILE_LOCATION: &str = "open-file-location";
const COPY_PATH: &str = "copy-path";

/// What the person can do with an App. Windows only says where desktop Apps live, and
/// only those can run as administrator, so a Store app can only be opened (as in the
/// Start menu).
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
