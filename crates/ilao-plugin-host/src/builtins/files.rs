mod opened;

use std::{
    cmp::Reverse,
    path::PathBuf,
    sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    time::Duration,
};

use ilao_core::{
    Icon, Input, Shortcut, Symbol, Timestamp,
    protocol::{
        ActionRun, ActionSpec, Answer, CommandSpec, Manifest, Plugin, QueryId, Ranking, Request, ResultSpec,
        RootSearchAnswer, RootSearchQuery, SettingKind, SettingSpec, SettingValue, SettingValues, ViewAnswer,
        ViewQuery, ViewSpec,
    },
};
use opened::OpenedFiles;

use crate::{FileIndex, FileScope, Fit, Found, FoundFile, Words, typescript::Deliver};

pub const ID: &str = "files";
const SEARCH_FILES: &str = "search-files";
const LIMIT: usize = 50;
const OPENED_LIMIT: usize = 20;
const ROOT_SEARCH_LIMIT: usize = 3;
const ROOT_SEARCH_FROM: usize = 3;
const OPENED_OFTEN: f64 = 1.5;
const SHOW_AGAIN_AFTER: Duration = Duration::from_millis(400);

const IN_ROOT_SEARCH: &str = "root-search";
const ALSO_SEARCH: &str = "also-search";
const NEVER_SEARCH: &str = "never-search";

const OPEN: &str = "open";
const REVEAL: &str = "reveal";
const COPY_PATH: &str = "copy-path";
const OPEN_WITH: &str = "open-with";

pub struct FileSearchPlugin {
    asks: Sender<Ask>,
    in_root_search: bool,
}

#[derive(Clone)]
struct Typed {
    query: QueryId,
    text: String,
    at: Timestamp,
}

enum Ask {
    View(Typed),
    Root(Typed),
    Closed,
    Opened(String, Timestamp),
    Scope(FileScope),
    TurnedOn(bool),
}

impl FileSearchPlugin {
    pub fn new(index: Box<dyn FileIndex>, folder: Option<PathBuf>, deliver: Deliver) -> Self {
        let (asks, inbox) = channel();
        std::thread::Builder::new()
            .name("file search".into())
            .spawn(move || Searcher::new(index, folder, deliver).serve(&inbox))
            .expect("the file search thread starts");
        Self { asks, in_root_search: true }
    }
}

struct Searcher {
    index: Box<dyn FileIndex>,
    opened: OpenedFiles,
    deliver: Deliver,
    scope: FileScope,
    on: Option<bool>,
    view: Option<Typed>,
    still_reading: bool,
}

impl Searcher {
    fn new(index: Box<dyn FileIndex>, folder: Option<PathBuf>, deliver: Deliver) -> Self {
        let opened = OpenedFiles::kept_in(folder);
        Self { index, opened, deliver, scope: FileScope::default(), on: None, view: None, still_reading: false }
    }

    fn serve(mut self, inbox: &Receiver<Ask>) {
        loop {
            let ask = if self.view.is_some() && self.still_reading {
                inbox.recv_timeout(SHOW_AGAIN_AFTER)
            } else {
                inbox.recv().map_err(|_| RecvTimeoutError::Disconnected)
            };
            match ask {
                Ok(ask) => self.take_in(std::iter::once(ask).chain(inbox.try_iter()).collect()),
                Err(RecvTimeoutError::Timeout) => self.show_view(),
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    fn take_in(&mut self, asks: Vec<Ask>) {
        let covered = self.covers();
        let (mut view_asked, mut root) = (false, None);
        for ask in asks {
            match ask {
                Ask::View(typed) => {
                    self.view = Some(typed);
                    view_asked = true;
                }
                Ask::Root(typed) => root = Some(typed),
                Ask::Closed => {
                    self.view = None;
                    view_asked = false;
                }
                Ask::Opened(path, at) => self.opened.opened(path, at),
                Ask::Scope(scope) => self.scope = scope,
                Ask::TurnedOn(on) => self.on = Some(on),
            }
        }
        if view_asked || root.is_some() {
            self.on.get_or_insert(true);
        }
        if self.covers() != covered {
            self.index.cover(self.covers());
        }
        if let Some(Typed { query, text, at }) = root {
            let found = self.search(&text, ROOT_SEARCH_LIMIT, at);
            let last = |file| ResultSpec { ranking: Ranking::Last, ..file_result(file) };
            let results = found.files.into_iter().map(last).collect();
            (self.deliver)(Input::RootSearchResults { plugin: ID.into(), query, results });
        }
        if view_asked {
            self.show_view();
        }
    }

    fn covers(&self) -> Option<FileScope> {
        self.on.unwrap_or_default().then(|| self.scope.clone())
    }

    fn search(&mut self, text: &str, limit: usize, now: Timestamp) -> Found {
        let Some(words) = Words::typed(text) else { return Found::default() };
        let Found { mut files, still_reading } = self.index.search(&words, limit);
        let opened = self.opened.with_name(|name| words.fit(name).is_some());
        for file in self.index.look_up(&opened) {
            if !files.iter().any(|f| f.path == file.path) {
                files.push(file);
            }
        }
        files.sort_by_cached_key(|file| {
            let score = self.opened.score(&file.path, now);
            let fit = words.fit(&file.name().to_lowercase()).unwrap_or(Fit::Anywhere);
            let fit = match fit {
                Fit::Anywhere if score >= OPENED_OFTEN => Fit::StartsOfWords,
                Fit::StartsOfWords if score >= OPENED_OFTEN => Fit::StartOfName,
                fit => fit,
            };
            (fit, Reverse((score * 1000.0) as u64), Reverse(file.changed))
        });
        files.truncate(limit);
        Found { files, still_reading }
    }

    fn show_view(&mut self) {
        let Some(Typed { query, text, at }) = self.view.clone() else { return };
        let list = if Words::typed(&text).is_none() { self.recent() } else { self.found(&text, at) };
        (self.deliver)(Input::ViewResults { plugin: ID.into(), query, list });
    }

    fn found(&mut self, text: &str, at: Timestamp) -> ViewSpec {
        let Found { files, still_reading } = self.search(text, LIMIT, at);
        self.still_reading = still_reading;
        let results = if still_reading { titled(SO_FAR, files) } else { files.into_iter().map(file_result).collect() };
        ViewSpec {
            loading: Some(still_reading && !results.is_empty()),
            empty: still_reading.then(reading),
            ..ViewSpec::searched(results)
        }
    }

    fn recent(&mut self) -> ViewSpec {
        let opened = self.index.look_up(&self.opened.newest_first(OPENED_LIMIT));
        let Found { mut files, still_reading } = self.index.recently_changed(LIMIT);
        self.still_reading = still_reading;
        files.retain(|file| !opened.iter().any(|shown| shown.path == file.path));
        let mut results = titled("Opened", opened);
        results.extend(titled(if still_reading { SO_FAR } else { "Recently Changed" }, files));
        results.truncate(LIMIT);
        ViewSpec {
            loading: Some(still_reading && !results.is_empty()),
            empty: Some(if still_reading { reading() } else { hint() }),
            ..ViewSpec::searched(results)
        }
    }
}

const SO_FAR: &str = "Found so far, still reading your files";

fn titled(section: &str, files: Vec<FoundFile>) -> Vec<ResultSpec> {
    files.into_iter().map(|file| ResultSpec { section: Some(section.into()), ..file_result(file) }).collect()
}

impl Plugin for FileSearchPlugin {
    fn manifest(&self) -> Manifest {
        let folders = |id: &str, title: &str, example: &str, description: &str| SettingSpec {
            id: id.into(),
            title: title.into(),
            kind: SettingKind::Text { placeholder: Some(example.into()) },
            description: Some(description.into()),
            default: None,
            required: false,
        };
        Manifest {
            id: ID.into(),
            name: "File Search".into(),
            commands: vec![
                CommandSpec::new(SEARCH_FILES, "Search Files").view("f").described("Finds files and folders by name."),
            ],
            root_search: true,
            settings: vec![
                SettingSpec {
                    id: IN_ROOT_SEARCH.into(),
                    title: "Root Search".into(),
                    kind: SettingKind::Checkbox { label: Some("Show files in Root Search".into()) },
                    description: None,
                    default: Some(SettingValue::Checked(true)),
                    required: false,
                },
                folders(
                    ALSO_SEARCH,
                    "Also Search",
                    r"E:\Photos; C:\Work",
                    "More folders to search, with ; between them. Hidden folders and USB drives work too.",
                ),
                folders(NEVER_SEARCH, "Never Search", r"D:\Games", "Folders to leave out, with ; between them."),
            ],
            ..Manifest::default()
        }
        .described("Searches the files on this PC.")
        .with_icon_and_color(Symbol::File, "#3e63dd")
    }

    fn turned_on(&mut self, on: bool) {
        let _ = self.asks.send(Ask::TurnedOn(on));
    }

    fn settings_changed(&mut self, values: &SettingValues) {
        let text = |id: &str| match values.get(id) {
            Some(SettingValue::Text(text)) => text.as_str(),
            _ => "",
        };
        let _ = self.asks.send(Ask::Scope(FileScope::new(text(ALSO_SEARCH), text(NEVER_SEARCH))));
        if let Some(SettingValue::Checked(on)) = values.get(IN_ROOT_SEARCH) {
            self.in_root_search = *on;
        }
    }

    fn root_search(&mut self, query: &RootSearchQuery) -> RootSearchAnswer {
        let text = query.text.trim();
        if !self.in_root_search || text.chars().count() < ROOT_SEARCH_FROM {
            return RootSearchAnswer::Now(vec![]);
        }
        let _ = self.asks.send(Ask::Root(Typed { query: query.id, text: text.into(), at: query.at }));
        RootSearchAnswer::Later
    }

    fn view_results(&mut self, query: &ViewQuery) -> ViewAnswer {
        let _ = self.asks.send(Ask::View(Typed { query: query.id, text: query.text.clone(), at: query.at }));
        ViewAnswer::Later
    }

    fn close_view(&mut self, _still_open: usize) {
        let _ = self.asks.send(Ask::Closed);
    }

    fn run_action(&mut self, run: &ActionRun) -> Answer {
        let path = run.result_id.clone();
        if matches!(run.action_id.as_str(), OPEN | OPEN_WITH) {
            let _ = self.asks.send(Ask::Opened(path.clone(), run.at));
        }
        Answer::Now(match run.action_id.as_str() {
            OPEN => vec![Request::Open { target: path }],
            REVEAL => vec![Request::ShowInExplorer { path }],
            COPY_PATH => vec![Request::CopyToClipboard { text: path }],
            OPEN_WITH => vec![Request::OpenWith { path }],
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
            ActionSpec::new(OPEN_WITH, "Open With…")
                .with_icon(Symbol::ExternalLink)
                .with_shortcut(Shortcut::ctrl_shift("O")),
            ActionSpec::new(COPY_PATH, "Copy Path")
                .with_icon(Symbol::Copy)
                .with_shortcut(Shortcut::ctrl_shift("C"))
                .in_group(1),
        ],
        ..ResultSpec::new(&file.path, name)
    }
}

fn hint() -> ResultSpec {
    ResultSpec { icon: Some(Icon::symbol(Symbol::File)), ..ResultSpec::new("hint", "Type to search files by name") }
}

fn reading() -> ResultSpec {
    ResultSpec {
        subtitle: "What's found shows up here as ilao goes".into(),
        icon: Some(Icon::symbol(Symbol::File)),
        ..ResultSpec::new("reading", "Still reading your files")
    }
}
