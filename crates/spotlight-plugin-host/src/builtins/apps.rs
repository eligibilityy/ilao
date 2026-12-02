//! The "Apps" Built-in Plugin: every App in the Start menu's All apps, in Root Search.

use spotlight_core::{
    Icon,
    protocol::{Manifest, Plugin, Ranking, Request, ResultSpec, RootSearchAnswer, RootSearchQuery},
};

use crate::AppCatalog;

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
                id: app.id,
                title: app.name,
                subtitle: "App".into(),
                ranking: Ranking::ByTitle,
            })
            .collect();
        RootSearchAnswer::Now(apps)
    }

    fn run_result(&mut self, result_id: &str) -> Vec<Request> {
        vec![Request::LaunchApp { id: result_id.into() }]
    }
}
