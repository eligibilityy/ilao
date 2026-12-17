use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        mpsc::{Receiver, Sender, TryRecvError, channel},
    },
    time::{Duration, Instant, UNIX_EPOCH},
};

use ilao_core::{
    ClipboardContent, Detail, Icon, Input, Layout, Shortcut, Symbol,
    protocol::{
        ActionRun, ActionSpec, Answer, CommandSpec, Manifest, Plugin, QueryId, Request, ResultSpec, SettingKind,
        SettingSpec, SettingValue, SettingValues, ViewAnswer, ViewQuery, ViewSpec,
    },
};
use serde::{Deserialize, Serialize};

use super::clipboard::{file_size, meta};
use crate::{Desktop, NoText, storage::Store, typescript::Deliver};

pub const ID: &str = "screenshots";
const SEARCH: &str = "search-screenshots";
const FOLDER: &str = "folder";
const KEY: &str = "texts";
const MOST_SHOWN: usize = 200;
const PICTURES: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "bmp"];
const SHOW_AGAIN_AFTER: Duration = Duration::from_millis(250);
const SAVE_AFTER: usize = 25;

const PASTE: &str = "paste";
const COPY: &str = "copy";
const COPY_TEXT: &str = "copy-text";
const OPEN: &str = "open";
const REVEAL: &str = "reveal";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct ReadText {
    changed_at: u64,
    size: u64,
    text: String,
}

impl ReadText {
    fn is_of(&self, screenshot: &Screenshot) -> bool {
        (self.changed_at, self.size) == (screenshot.changed_at, screenshot.size)
    }
}

type Texts = Arc<Mutex<BTreeMap<PathBuf, ReadText>>>;

struct Screenshot {
    path: PathBuf,
    changed_at: u64,
    size: u64,
}

impl Screenshot {
    fn name(&self) -> String {
        self.path.file_stem().unwrap_or_default().to_string_lossy().into_owned()
    }
}

enum Ask {
    Show(QueryId, String),
    Closed,
    Folder(Option<PathBuf>),
}

pub struct ScreenshotsPlugin {
    asks: Sender<Ask>,
    texts: Texts,
}

impl ScreenshotsPlugin {
    pub fn new(desktop: Arc<dyn Desktop>, cache_folder: Option<PathBuf>, deliver: Deliver) -> Self {
        let (asks, inbox) = channel();
        let texts = Texts::default();
        let shared = texts.clone();
        std::thread::Builder::new()
            .name("screenshots".into())
            .spawn(move || Reader::new(desktop, cache_folder, deliver, shared).serve(&inbox))
            .expect("the screenshots thread starts");
        Self { asks, texts }
    }
}

struct Reader {
    desktop: Arc<dyn Desktop>,
    deliver: Deliver,
    store: Store,
    texts: Texts,
    unsaved: usize,
    folder: Option<PathBuf>,
    screenshots: Vec<Screenshot>,
    unread: Vec<usize>,
    in_the_cloud: BTreeSet<PathBuf>,
    can_read: bool,
    open_view: Option<(QueryId, String)>,
    shown_at: Instant,
}

impl Reader {
    fn new(desktop: Arc<dyn Desktop>, cache_folder: Option<PathBuf>, deliver: Deliver, texts: Texts) -> Self {
        let store = Store::open(cache_folder.map(|folder| folder.join("texts.json")));
        if let Some(read) = store.get(KEY).and_then(|json| serde_json::from_str(&json).ok()) {
            *texts.lock().unwrap() = read;
        }
        Self {
            desktop,
            deliver,
            store,
            texts,
            unsaved: 0,
            folder: None,
            screenshots: vec![],
            unread: vec![],
            in_the_cloud: BTreeSet::new(),
            can_read: true,
            open_view: None,
            shown_at: Instant::now(),
        }
    }

    fn serve(mut self, inbox: &Receiver<Ask>) {
        loop {
            let ask = if self.unread.is_empty() {
                self.save();
                inbox.recv().map_err(|_| TryRecvError::Disconnected)
            } else {
                inbox.try_recv()
            };
            match ask {
                Ok(ask) => {
                    let asks: Vec<Ask> = std::iter::once(ask).chain(inbox.try_iter()).collect();
                    self.take_in(asks);
                }
                Err(TryRecvError::Empty) => self.read_next(),
                Err(TryRecvError::Disconnected) => return self.save(),
            }
        }
    }

    fn take_in(&mut self, asks: Vec<Ask>) {
        let mut asked = false;
        for ask in asks {
            match ask {
                Ask::Show(query, text) => {
                    if self.open_view.is_none() {
                        self.can_read = true;
                        self.in_the_cloud.clear();
                    }
                    self.open_view = Some((query, text));
                    asked = true;
                }
                Ask::Closed => self.open_view = None,
                Ask::Folder(folder) => self.folder = folder,
            }
        }
        if asked {
            self.look_in_folder();
            self.show();
        }
    }

    fn screenshots_folder(&self) -> Option<PathBuf> {
        self.folder.clone().or_else(|| self.desktop.screenshots_folder())
    }

    fn look_in_folder(&mut self) {
        self.screenshots.clear();
        if let Some(folder) = self.screenshots_folder() {
            add_pictures_in(&folder, &mut self.screenshots);
        }
        self.screenshots.sort_by(|a, b| b.changed_at.cmp(&a.changed_at).then_with(|| b.path.cmp(&a.path)));
        let mut texts = self.texts.lock().unwrap();
        let before = texts.len();
        let found: BTreeSet<&PathBuf> = self.screenshots.iter().map(|s| &s.path).collect();
        texts.retain(|path, _| found.contains(path));
        self.unsaved += before - texts.len();
        let unread = |s: &Screenshot| {
            !texts.get(&s.path).is_some_and(|read| read.is_of(s)) && !self.in_the_cloud.contains(&s.path)
        };
        let unread = self.screenshots.iter().enumerate().rev().filter(|(_, s)| unread(s)).map(|(i, _)| i);
        self.unread = if self.can_read { unread.collect() } else { vec![] };
    }

    fn read_next(&mut self) {
        let Some(next) = self.unread.pop() else { return };
        let Screenshot { path, changed_at, size } = &self.screenshots[next];
        let text = match self.desktop.text_in_picture(path) {
            Ok(text) => Some(text),
            Err(NoText::Unreadable) => Some(String::new()),
            Err(NoText::NotOnThisPc) => {
                self.in_the_cloud.insert(path.clone());
                None
            }
            Err(NoText::NoReader) => {
                self.can_read = false;
                self.unread.clear();
                None
            }
        };
        if let Some(text) = text {
            let read = ReadText { changed_at: *changed_at, size: *size, text };
            self.texts.lock().unwrap().insert(path.clone(), read);
            self.unsaved += 1;
        }
        if self.unsaved >= SAVE_AFTER {
            self.save();
        }
        if self.unread.is_empty() || self.shown_at.elapsed() >= SHOW_AGAIN_AFTER {
            self.show();
        }
    }

    fn save(&mut self) {
        if std::mem::take(&mut self.unsaved) == 0 {
            return;
        }
        let json = serde_json::to_string(&*self.texts.lock().unwrap()).expect("texts serialize");
        if let Err(e) = self.store.set(KEY.into(), &json) {
            log::warn!("could not save the text read in screenshots: {e}");
        }
    }

    fn show(&mut self) {
        let Some((query, text)) = &self.open_view else { return };
        let list = self.view(text);
        self.shown_at = Instant::now();
        (self.deliver)(Input::ViewResults { plugin: ID.into(), query: *query, list });
    }

    fn view(&self, typed: &str) -> ViewSpec {
        let words: Vec<String> = typed.split_whitespace().map(str::to_lowercase).collect();
        let texts = self.texts.lock().unwrap();
        let text_of = |s: &Screenshot| texts.get(&s.path).map_or("", |read| read.text.as_str());
        let matches = |s: &&Screenshot| {
            let searched = format!("{}\n{}", s.name(), text_of(s)).to_lowercase();
            words.iter().all(|word| searched.contains(word))
        };
        let found = self.screenshots.iter().filter(matches).take(MOST_SHOWN);
        ViewSpec {
            results: found.map(|s| result(s, text_of(s))).collect(),
            layout: Layout::List { detail_pane: true },
            loading: Some(!words.is_empty() && !self.unread.is_empty()),
            empty: self.empty(&words),
            placeholder: Some("Search the text in your screenshots…".into()),
            ..ViewSpec::default()
        }
    }

    fn empty(&self, words: &[String]) -> Option<ResultSpec> {
        let (title, subtitle) = match self.screenshots_folder() {
            None => ("No Screenshots folder", "Set one in Settings, under Screenshots".into()),
            Some(folder) if self.screenshots.is_empty() => {
                ("No screenshots yet", format!("The ones saved in {} show up here", folder.display()))
            }
            Some(_) if !words.is_empty() && !self.can_read => (
                "No screenshot has that in its name",
                "Windows needs a language with text recognition before ilao can search the text inside".into(),
            ),
            Some(_) => return None,
        };
        Some(ResultSpec { subtitle, icon: Some(Icon::symbol(Symbol::Screenshot)), ..ResultSpec::new("empty", title) })
    }
}

fn add_pictures_in(folder: &Path, found: &mut Vec<Screenshot>) {
    let Ok(entries) = fs::read_dir(folder) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(about) = entry.metadata() else { continue };
        if about.is_dir() {
            add_pictures_in(&path, found);
        } else if about.is_file() && is_picture(&path) {
            let changed = about.modified().ok().and_then(|at| at.duration_since(UNIX_EPOCH).ok()).unwrap_or_default();
            found.push(Screenshot { path, changed_at: changed.as_millis() as u64, size: about.len() });
        }
    }
}

fn is_picture(path: &Path) -> bool {
    let extension = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    PICTURES.contains(&extension.as_str())
}

fn result(screenshot: &Screenshot, text: &str) -> ResultSpec {
    let path = screenshot.path.display().to_string();
    let mut actions = vec![
        ActionSpec::new(PASTE, "Paste").with_icon(Symbol::ClipboardPaste),
        ActionSpec::new(COPY, "Copy to Clipboard").with_icon(Symbol::Copy),
    ];
    if !text.trim().is_empty() {
        let copy_text = ActionSpec::new(COPY_TEXT, "Copy Text").with_icon(Symbol::Text);
        actions.push(copy_text.with_shortcut(Shortcut::ctrl_shift("C")));
    }
    actions.extend([
        ActionSpec::new(OPEN, "Open").with_icon(Symbol::ExternalLink).with_shortcut(Shortcut::ctrl("O")),
        ActionSpec::new(REVEAL, "Reveal in Explorer").with_icon(Symbol::Folder),
    ]);
    ResultSpec {
        icon: Some(Icon::Image { path: path.clone() }),
        actions,
        detail: Some(Detail {
            markdown: format!("![Screenshot](<{path}>)"),
            metadata: vec![meta("Name", &screenshot.name()), meta("File size", &file_size(screenshot.size))],
        }),
        ..ResultSpec::new(&path, &screenshot.name())
    }
}

impl Plugin for ScreenshotsPlugin {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: ID.into(),
            name: "Screenshots".into(),
            commands: vec![
                CommandSpec::new(SEARCH, "Search Screenshots")
                    .view("ss")
                    .described("Finds a screenshot by the text inside it."),
            ],
            settings: vec![SettingSpec {
                id: FOLDER.into(),
                title: "Folder".into(),
                kind: SettingKind::Text { placeholder: Some("Windows' Screenshots folder".into()) },
                description: Some("Where your screenshots are saved. Folders inside it count too.".into()),
                default: None,
                required: false,
            }],
            ..Manifest::default()
        }
        .described("Finds your screenshots by the text inside them, read on this PC.")
        .with_icon_and_color(Symbol::Screenshot, "#0091ff")
    }

    fn settings_changed(&mut self, values: &SettingValues) {
        let folder = match values.get(FOLDER) {
            Some(SettingValue::Text(folder)) => Some(folder.trim().trim_matches('"')).filter(|f| !f.is_empty()),
            _ => None,
        };
        let _ = self.asks.send(Ask::Folder(folder.map(PathBuf::from)));
    }

    fn view_results(&mut self, query: &ViewQuery) -> ViewAnswer {
        let _ = self.asks.send(Ask::Show(query.id, query.text.clone()));
        ViewAnswer::Later
    }

    fn close_view(&mut self, _still_open: usize) {
        let _ = self.asks.send(Ask::Closed);
    }

    fn run_action(&mut self, run: &ActionRun) -> Answer {
        let path = run.result_id.clone();
        Answer::Now(match run.action_id.as_str() {
            PASTE => vec![Request::PasteContent { content: content(path) }],
            COPY => vec![Request::CopyContent { content: content(path) }],
            COPY_TEXT => {
                let texts = self.texts.lock().unwrap();
                let read = texts.get(Path::new(&path));
                read.map(|read| Request::CopyToClipboard { text: read.text.clone() }).into_iter().collect()
            }
            OPEN => vec![Request::Open { target: path }],
            REVEAL => vec![Request::ShowInExplorer { path }],
            _ => vec![],
        })
    }
}

fn content(path: String) -> ClipboardContent {
    if path.to_lowercase().ends_with(".png") {
        ClipboardContent::Image { path }
    } else {
        ClipboardContent::Files { paths: vec![path] }
    }
}
