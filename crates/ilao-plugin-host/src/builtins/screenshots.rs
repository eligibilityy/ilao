use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        mpsc::{Receiver, Sender, channel},
    },
    time::{Duration, Instant, UNIX_EPOCH},
};

use ilao_core::{
    ClipboardContent, Detail, Icon, Input, Layout, Shortcut, Symbol,
    protocol::{
        ActionRun, ActionSpec, Answer, CommandSpec, Manifest, Permission, Plugin, QueryId, Request, ResultSpec,
        SettingKind, SettingSpec, SettingValue, SettingValues, ViewAnswer, ViewQuery, ViewSpec,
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

#[derive(Clone, PartialEq)]
struct Screenshot {
    path: PathBuf,
    changed_at: u64,
    size: u64,
}

impl Screenshot {
    fn file_name(&self) -> String {
        self.path.file_name().unwrap_or_default().to_string_lossy().into_owned()
    }

    fn name(&self) -> String {
        self.path.file_stem().unwrap_or_default().to_string_lossy().into_owned()
    }
}

enum Ask {
    Show(QueryId, String),
    Closed,
    Folder(Option<PathBuf>),
    Read(Screenshot, Result<String, NoText>),
    Stop,
}

pub struct ScreenshotsPlugin {
    asks: Sender<Ask>,
    texts: Texts,
}

impl ScreenshotsPlugin {
    pub fn new(desktop: Arc<dyn Desktop>, cache_folder: Option<PathBuf>, deliver: Deliver) -> Self {
        let (asks, inbox) = channel();
        let (to_read, reading) = channel::<Screenshot>();
        let texts = Texts::default();
        let (shared, answers, windows) = (texts.clone(), asks.clone(), desktop.clone());
        spawn("reading screenshots", move || {
            for screenshot in reading {
                let text = windows.text_in_picture(&screenshot.path);
                if answers.send(Ask::Read(screenshot, text)).is_err() {
                    return;
                }
            }
        });
        spawn("screenshots", move || Searcher::new(desktop, cache_folder, deliver, shared, to_read).serve(&inbox));
        Self { asks, texts }
    }
}

impl Drop for ScreenshotsPlugin {
    fn drop(&mut self) {
        let _ = self.asks.send(Ask::Stop);
    }
}

fn spawn(name: &str, work: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new().name(name.into()).spawn(work).expect("a screenshots thread starts");
}

struct Searcher {
    desktop: Arc<dyn Desktop>,
    deliver: Deliver,
    store: Store,
    texts: Texts,
    unsaved: usize,
    folder: Option<PathBuf>,
    screenshots: Vec<Screenshot>,
    to_read: Sender<Screenshot>,
    unread: Vec<Screenshot>,
    reading: bool,
    skipped: BTreeSet<PathBuf>,
    can_read: bool,
    open_view: Option<(QueryId, String)>,
    shown_at: Instant,
}

impl Searcher {
    fn new(
        desktop: Arc<dyn Desktop>,
        cache_folder: Option<PathBuf>,
        deliver: Deliver,
        texts: Texts,
        to_read: Sender<Screenshot>,
    ) -> Self {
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
            to_read,
            unread: vec![],
            reading: false,
            skipped: BTreeSet::new(),
            can_read: true,
            open_view: None,
            shown_at: Instant::now(),
        }
    }

    fn serve(mut self, inbox: &Receiver<Ask>) {
        while let Ok(ask) = inbox.recv() {
            let was_reading = self.reading;
            let mut asked = false;
            let mut look_again = false;
            for ask in std::iter::once(ask).chain(inbox.try_iter()) {
                match ask {
                    Ask::Show(query, text) => {
                        let opened = self.open_view.is_none();
                        if opened {
                            self.can_read = true;
                            self.skipped.clear();
                        }
                        look_again |= opened || self.open_view.as_ref().is_some_and(|(_, before)| *before == text);
                        self.open_view = Some((query, text));
                        asked = true;
                    }
                    Ask::Closed => self.open_view = None,
                    Ask::Folder(folder) => {
                        look_again |= self.folder != folder;
                        self.folder = folder;
                    }
                    Ask::Read(screenshot, text) => self.keep(screenshot, text),
                    Ask::Stop => return self.save(),
                }
            }
            if look_again && self.open_view.is_some() {
                self.look_in_folder();
            }
            self.read_next();
            if !self.reading {
                self.save();
            }
            let news = was_reading && (!self.reading || self.shown_at.elapsed() >= SHOW_AGAIN_AFTER);
            if asked || news {
                self.show();
            }
        }
    }

    fn screenshots_folder(&self) -> Option<PathBuf> {
        self.folder.clone().or_else(|| self.desktop.screenshots_folder())
    }

    fn look_in_folder(&mut self) {
        self.screenshots.clear();
        let folder = self.screenshots_folder();
        let listed = folder.as_ref().is_some_and(|folder| add_pictures_in(folder, &mut self.screenshots));
        self.screenshots.sort_by(|a, b| b.changed_at.cmp(&a.changed_at).then_with(|| b.path.cmp(&a.path)));
        if let Some(folder) = folder.filter(|_| listed) {
            self.forget_deleted(&folder);
        }
        self.unread = if self.can_read { self.screenshots.iter().rev().cloned().collect() } else { vec![] };
    }

    fn forget_deleted(&mut self, folder: &Path) {
        let found: BTreeSet<&PathBuf> = self.screenshots.iter().map(|s| &s.path).collect();
        let mut texts = self.texts.lock().unwrap();
        let before = texts.len();
        let deleted = |path: &PathBuf| {
            path.starts_with(folder) && !found.contains(path) && matches!(path.try_exists(), Ok(false))
        };
        texts.retain(|path, _| !deleted(path));
        self.unsaved += before - texts.len();
    }

    fn is_unread(&self, screenshot: &Screenshot) -> bool {
        let read = self.texts.lock().unwrap().get(&screenshot.path).is_some_and(|read| read.is_of(screenshot));
        !read && !self.skipped.contains(&screenshot.path)
    }

    fn read_next(&mut self) {
        while !self.reading
            && let Some(next) = self.unread.pop()
        {
            self.reading = self.is_unread(&next) && self.to_read.send(next).is_ok();
        }
    }

    fn keep(&mut self, Screenshot { path, changed_at, size }: Screenshot, text: Result<String, NoText>) {
        self.reading = false;
        let text = match text {
            Ok(text) => text,
            Err(NoText::Unreadable) => String::new(),
            Err(NoText::NotNow) => {
                self.skipped.insert(path);
                return;
            }
            Err(NoText::NoReader) => {
                self.can_read = false;
                self.unread.clear();
                return;
            }
        };
        self.texts.lock().unwrap().insert(path, ReadText { changed_at, size, text });
        self.unsaved += 1;
        if self.unsaved >= SAVE_AFTER {
            self.save();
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
            let searched = format!("{}\n{}", s.file_name(), text_of(s)).to_lowercase();
            words.iter().all(|word| searched.contains(word))
        };
        let found = self.screenshots.iter().filter(matches).take(MOST_SHOWN);
        ViewSpec {
            results: found.map(|s| result(s, text_of(s))).collect(),
            layout: Layout::List { detail_pane: true },
            loading: Some(!words.is_empty() && self.reading),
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

fn add_pictures_in(folder: &Path, found: &mut Vec<Screenshot>) -> bool {
    let Ok(entries) = fs::read_dir(folder) else { return false };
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
    true
}

fn in_markdown(path: &str) -> String {
    path.replace('%', "%25").replace('`', "%60").replace('\\', "/").replace('&', "\\&")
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
        ActionSpec::new(OPEN, "Open").with_icon(Symbol::ExternalLink).with_shortcut(Shortcut::ctrl("O")).in_group(1),
        ActionSpec::new(REVEAL, "Reveal in Explorer").with_icon(Symbol::Folder).in_group(1),
    ]);
    ResultSpec {
        icon: Some(Icon::Image { path: path.clone() }),
        actions,
        detail: Some(Detail {
            markdown: format!("![Screenshot](<{}>)", in_markdown(&path)),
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
            permissions: vec![Permission::ClipboardWrite, Permission::Paste, Permission::Open],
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
