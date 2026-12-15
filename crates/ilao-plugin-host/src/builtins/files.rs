use std::sync::mpsc::{Receiver, Sender, channel};

use ilao_core::{
    Icon, Input, Shortcut, Symbol,
    protocol::{
        ActionRun, ActionSpec, Answer, CommandSpec, Manifest, Plugin, QueryId, Ranking, Request, ResultSpec,
        RootSearchAnswer, RootSearchQuery, SettingKind, SettingSpec, SettingValue, SettingValues, ViewAnswer,
        ViewQuery, ViewSpec,
    },
};

use crate::{FileIndex, FoundFile, typescript::Deliver};

const ID: &str = "files";
const SEARCH_FILES: &str = "search-files";
const LIMIT: usize = 50;
const ROOT_SEARCH_LIMIT: usize = 3;
const ROOT_SEARCH_FROM: usize = 3;
const IN_ROOT_SEARCH: &str = "root-search";
const INSTALL_EVERYTHING: &str = "install-everything";
const EVERYTHING_SITE: &str = "https://www.voidtools.com/";

const OPEN: &str = "open";
const REVEAL: &str = "reveal";
const COPY_PATH: &str = "copy-path";
const OPEN_WITH: &str = "open-with";

pub struct FileSearchPlugin {
    searches: Sender<Search>,
    in_root_search: bool,
}

enum Search {
    View(QueryId, String),
    Root(QueryId, String),
}

impl FileSearchPlugin {
    pub fn new(index: Box<dyn FileIndex>, deliver: Deliver) -> Self {
        let (searches, inbox) = channel();
        std::thread::Builder::new()
            .name("file search".into())
            .spawn(move || serve(index.as_ref(), &inbox, &deliver))
            .expect("the file search thread starts");
        Self { searches, in_root_search: true }
    }
}

fn serve(index: &dyn FileIndex, inbox: &Receiver<Search>, deliver: &Deliver) {
    while let Ok(search) = inbox.recv() {
        let (mut view, mut root) = (None, None);
        for search in std::iter::once(search).chain(inbox.try_iter()) {
            match search {
                Search::View(query, text) => view = Some((query, text)),
                Search::Root(query, text) => root = Some((query, text)),
            }
        }
        if let Some((query, text)) = root {
            let files = index.search(&text, ROOT_SEARCH_LIMIT).unwrap_or_default();
            let results = files.into_iter().map(|f| ResultSpec { ranking: Ranking::Last, ..file_result(f) }).collect();
            deliver(Input::RootSearchResults { plugin: ID.into(), query, results });
        }
        if let Some((query, text)) = view {
            let results = match index.search(&text, LIMIT) {
                Ok(files) => files.into_iter().map(file_result).collect(),
                Err(_) => vec![install_everything()],
            };
            deliver(Input::ViewResults { plugin: ID.into(), query, list: ViewSpec::searched(results) });
        }
    }
}

impl Plugin for FileSearchPlugin {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: ID.into(),
            name: "File Search".into(),
            commands: vec![
                CommandSpec::new(SEARCH_FILES, "Search Files")
                    .view("f")
                    .described("Finds files by name with Windows Search."),
            ],
            root_search: true,
            settings: vec![SettingSpec {
                id: IN_ROOT_SEARCH.into(),
                title: "Root Search".into(),
                kind: SettingKind::Checkbox { label: Some("Show files in Root Search".into()) },
                description: None,
                default: Some(SettingValue::Checked(true)),
                required: false,
            }],
            ..Manifest::default()
        }
        .described("Searches the files on this PC.")
        .with_icon_and_color(Symbol::File, "#3e63dd")
    }

    fn settings_changed(&mut self, values: &SettingValues) {
        if let Some(SettingValue::Checked(on)) = values.get(IN_ROOT_SEARCH) {
            self.in_root_search = *on;
        }
    }

    fn root_search(&mut self, query: &RootSearchQuery) -> RootSearchAnswer {
        let text = query.text.trim();
        if !self.in_root_search || text.chars().count() < ROOT_SEARCH_FROM {
            return RootSearchAnswer::Now(vec![]);
        }
        let _ = self.searches.send(Search::Root(query.id, text.into()));
        RootSearchAnswer::Later
    }

    fn view_results(&mut self, query: &ViewQuery) -> ViewAnswer {
        if query.text.trim().is_empty() {
            return ViewAnswer::Now(ViewSpec::searched(vec![hint()]));
        }
        let _ = self.searches.send(Search::View(query.id, query.text.clone()));
        ViewAnswer::Later
    }

    fn run_action(&mut self, run: &ActionRun) -> Answer {
        let path = run.result_id.clone();
        Answer::Now(match (run.result_id.as_str(), run.action_id.as_str()) {
            (INSTALL_EVERYTHING, _) => vec![Request::Open { target: EVERYTHING_SITE.into() }],
            (_, OPEN) => vec![Request::Open { target: path }],
            (_, REVEAL) => vec![Request::ShowInExplorer { path }],
            (_, COPY_PATH) => vec![Request::CopyToClipboard { text: path }],
            (_, OPEN_WITH) => vec![Request::OpenWith { path }],
            _ => vec![],
        })
    }
}

fn file_result(file: FoundFile) -> ResultSpec {
    let (folder, name) = file.path.rsplit_once('\\').unwrap_or(("", &file.path));
    ResultSpec {
        subtitle: folder.to_string(),
        icon: Some(Icon::File { path: file.path.clone() }),
        actions: vec![
            ActionSpec::new(OPEN, "Open").with_icon(Symbol::Window),
            ActionSpec::new(REVEAL, "Reveal in Explorer").with_icon(Symbol::Folder),
            ActionSpec::new(COPY_PATH, "Copy Path").with_icon(Symbol::Copy).with_shortcut(Shortcut::ctrl_shift("C")),
            ActionSpec::new(OPEN_WITH, "Open With…")
                .with_icon(Symbol::ExternalLink)
                .with_shortcut(Shortcut::ctrl_shift("O")),
        ],
        ..ResultSpec::new(&file.path, name)
    }
}

fn hint() -> ResultSpec {
    ResultSpec::new("hint", "Type to search files by name")
}

fn install_everything() -> ResultSpec {
    ResultSpec {
        subtitle: "File Search finds files through Everything, which isn't running".into(),
        icon: Some(Icon::symbol(Symbol::Globe)),
        actions: vec![ActionSpec::new(OPEN, "Open voidtools.com").with_icon(Symbol::Globe)],
        ..ResultSpec::new(INSTALL_EVERYTHING, "Install or start Everything")
    }
}
