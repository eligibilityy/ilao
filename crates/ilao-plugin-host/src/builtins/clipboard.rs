use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU32, Ordering},
    time::Duration,
};

use ilao_core::{
    ClipboardContent, Copied, Detail, Icon, Input, Layout, MetadataEntry, Shortcut, Symbol, Timestamp,
    protocol::{
        ActionRun, ActionSpec, Answer, CommandRun, CommandSpec, Confirmation, Manifest, Permission, Plugin, Request,
        ResultSpec, SettingKind, SettingSpec, SettingValue, SettingValues, ViewAnswer, ViewQuery, ViewSpec,
    },
};
use serde::{Deserialize, Serialize};

use crate::{storage::Store, typescript::Deliver};

pub const ID: &str = "clipboard-history";
const COMMAND: &str = "clipboard-history";
const PAUSE_COMMAND: &str = "pause-clipboard-history";
const KEY: &str = "entries";
const PAUSED_KEY: &str = "paused";
const PASTE: &str = "paste";
const COPY: &str = "copy";
const DELETE: &str = "delete";
const NOTHING_KEPT: &str = "nothing-kept";
const CLEAR: &str = "clear";
const DAY: Duration = Duration::from_secs(24 * 60 * 60);
const DEFAULT_RETENTION_DAYS: f64 = 30.0;
const MOST_RETENTION_DAYS: f64 = 3650.0;
const LONGEST_TITLE: usize = 200;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum Stored {
    Text { text: String },
    Image { file: String, width: u32, height: u32 },
    Files { paths: Vec<String> },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    id: u64,
    copied_at: Timestamp,
    #[serde(flatten)]
    stored: Stored,
}

pub struct ClipboardHistoryPlugin {
    entries: Vec<Entry>,
    next_id: u64,
    store: Store,
    folder: Folder,
    retention: Duration,
    paused: bool,
    deliver: Deliver,
    open_view: Option<ViewQuery>,
}

const RETENTION_DAYS: &str = "retentionDays";

enum Folder {
    Data(PathBuf),
    Scratch(PathBuf),
}

impl Folder {
    fn path(&self) -> &Path {
        match self {
            Folder::Data(path) | Folder::Scratch(path) => path,
        }
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        if let Folder::Scratch(path) = self {
            let _ = fs::remove_dir_all(path);
        }
    }
}

impl ClipboardHistoryPlugin {
    pub fn new(data_folder: Option<PathBuf>, deliver: Deliver) -> Self {
        let retention = DAY.mul_f64(DEFAULT_RETENTION_DAYS);
        let store = Store::open(data_folder.as_ref().map(|folder| folder.join("history.json")));
        let folder = match data_folder {
            Some(folder) => Folder::Data(folder),
            None => {
                static SCRATCH: AtomicU32 = AtomicU32::new(0);
                let n = SCRATCH.fetch_add(1, Ordering::Relaxed);
                Folder::Scratch(std::env::temp_dir().join(format!("ilao-clipboard-{}-{n}", std::process::id())))
            }
        };
        let entries: Vec<Entry> = store.get(KEY).and_then(|json| serde_json::from_str(&json).ok()).unwrap_or_default();
        let next_id = entries.iter().map(|e| e.id + 1).max().unwrap_or(0);
        let paused = store.get(PAUSED_KEY).is_some_and(|json| json == "true");
        let mut plugin = Self { entries, next_id, store, folder, retention, paused, deliver, open_view: None };
        let images = plugin.image_path("");
        plugin.entries.retain(|e| match &e.stored {
            Stored::Image { file, .. } => images.join(file).exists(),
            _ => true,
        });
        plugin
    }

    fn kept_image(&self, png: &[u8], width: u32, height: u32) -> Option<usize> {
        self.entries.iter().position(|e| match &e.stored {
            Stored::Image { file, width: w, height: h } => {
                (*w, *h) == (width, height) && fs::read(self.image_path(file)).is_ok_and(|kept| kept == png)
            }
            _ => false,
        })
    }

    fn image_path(&self, file: &str) -> PathBuf {
        self.folder.path().join("images").join(file)
    }

    fn save(&mut self) {
        let json = serde_json::to_string(&self.entries).expect("entries serialize");
        if let Err(e) = self.store.set(KEY.into(), &json) {
            log::warn!("could not save Clipboard History: {e}");
        }
    }

    fn keep_only(&mut self, keep: impl Fn(&Entry) -> bool) {
        let (kept, removed): (Vec<Entry>, Vec<Entry>) = std::mem::take(&mut self.entries).into_iter().partition(keep);
        self.entries = kept;
        if removed.is_empty() {
            return;
        }
        for entry in removed {
            if let Stored::Image { file, .. } = entry.stored {
                let _ = fs::remove_file(self.image_path(&file));
            }
        }
        self.save();
    }

    fn forget_older_than_retention(&mut self, now: Timestamp) {
        let retention = self.retention;
        self.keep_only(|e| now.since(e.copied_at) <= retention);
    }

    fn view(&self, text: &str) -> ViewSpec {
        let words: Vec<String> = text.split_whitespace().map(str::to_lowercase).collect();
        if self.entries.is_empty() && words.is_empty() {
            let (title, subtitle) = match self.paused {
                true => ("Clipboard History is paused", "Run Resume Clipboard History to keep what you copy"),
                false => ("Nothing copied yet", "What you copy shows up here"),
            };
            return ViewSpec::searched(vec![ResultSpec {
                subtitle: subtitle.into(),
                ..ResultSpec::new(NOTHING_KEPT, title)
            }]);
        }
        let results = self
            .entries
            .iter()
            .filter(|e| words.is_empty() || matches(&e.stored, &words))
            .map(|e| self.result(e))
            .collect();
        ViewSpec { results, layout: Layout::List { detail_pane: true }, ..ViewSpec::default() }
    }

    fn refresh_open_view(&self) {
        if let Some(query) = &self.open_view {
            (self.deliver)(Input::ViewResults { plugin: ID.into(), query: query.id, list: self.view(&query.text) });
        }
    }

    fn content(&self, stored: &Stored) -> ClipboardContent {
        match stored {
            Stored::Text { text } => ClipboardContent::Text { text: text.clone() },
            Stored::Image { file, .. } => ClipboardContent::Image { path: self.image_path(file).display().to_string() },
            Stored::Files { paths } => ClipboardContent::Files { paths: paths.clone() },
        }
    }

    fn result(&self, entry: &Entry) -> ResultSpec {
        let (title, icon, detail) = match &entry.stored {
            Stored::Text { text } => (
                title_of(text),
                Icon::symbol(Symbol::Text),
                Detail {
                    markdown: as_code(text),
                    metadata: vec![meta("Type", "Text"), meta("Characters", &text.chars().count().to_string())],
                },
            ),
            Stored::Image { file, width, height } => {
                let file = self.image_path(file);
                let path = file.display().to_string();
                let dimensions = format!("{width} × {height}");
                let mut metadata = vec![meta("Type", "Image"), meta("Dimensions", &dimensions)];
                if let Ok(stored) = fs::metadata(&file) {
                    metadata.push(meta("File size", &file_size(stored.len())));
                }
                (
                    format!("Image ({dimensions})"),
                    Icon::Image { path: path.clone() },
                    Detail { markdown: format!("![Image](<{path}>)"), metadata },
                )
            }
            Stored::Files { paths } => (
                paths.iter().map(|p| file_name(p)).collect::<Vec<_>>().join(", "),
                Icon::File { path: paths.first().cloned().unwrap_or_default() },
                Detail {
                    markdown: paths.iter().map(|p| format!("- `{p}`")).collect::<Vec<_>>().join("\n"),
                    metadata: vec![meta("Type", "Files"), meta("Count", &paths.len().to_string())],
                },
            ),
        };
        ResultSpec {
            icon: Some(icon),
            actions: vec![
                ActionSpec::new(PASTE, "Paste").with_icon(Symbol::ClipboardPaste),
                ActionSpec::new(COPY, "Copy to Clipboard").with_icon(Symbol::Copy),
                ActionSpec::new(DELETE, "Delete from History")
                    .with_icon(Symbol::Trash)
                    .with_shortcut(Shortcut::ctrl_shift("X"))
                    .in_group(1)
                    .destructive(),
                ActionSpec {
                    confirm: Some(Confirmation {
                        title: "Clear Clipboard History?".into(),
                        message: Some("Everything you've copied is removed from the history.".into()),
                        confirm_title: "Clear".into(),
                    }),
                    ..ActionSpec::new(CLEAR, "Clear History").with_icon(Symbol::ListX).in_group(1).destructive()
                },
            ],
            detail: Some(detail),
            ..ResultSpec::new(&entry.id.to_string(), &title)
        }
    }
}

impl Plugin for ClipboardHistoryPlugin {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: ID.into(),
            name: "Clipboard History".into(),
            commands: vec![
                CommandSpec::new(COMMAND, "Clipboard History")
                    .view("clip")
                    .described("Lists what you copied, to copy or paste it again."),
                CommandSpec::new(
                    PAUSE_COMMAND,
                    if self.paused { "Resume Clipboard History" } else { "Pause Clipboard History" },
                )
                .described("Stops or starts keeping what you copy."),
            ],
            permissions: vec![Permission::ClipboardRead, Permission::ClipboardWrite, Permission::Paste],
            settings: vec![SettingSpec {
                id: RETENTION_DAYS.into(),
                title: "Keep Copies For (Days)".into(),
                kind: SettingKind::Number { min: Some(1.0), max: Some(MOST_RETENTION_DAYS) },
                description: None,
                default: Some(SettingValue::Number(DEFAULT_RETENTION_DAYS)),
                required: false,
            }],
            ..Manifest::default()
        }
        .described("Keeps what you copy, so you can paste it again later.")
        .with_icon_and_color(Symbol::Clipboard, "#8e4ec6")
    }

    fn run_command(&mut self, run: &CommandRun) -> Answer {
        if run.command_id == PAUSE_COMMAND {
            self.paused = !self.paused;
            if let Err(e) = self.store.set(PAUSED_KEY.into(), &self.paused.to_string()) {
                log::warn!("could not save whether Clipboard History is paused: {e}");
            }
        }
        Answer::Now(vec![])
    }

    fn clipboard_changed(&mut self, copied: &Copied, at: Timestamp) {
        self.forget_older_than_retention(at);
        if self.paused {
            return;
        }
        if let Copied::Image { png, width, height } = copied
            && let Some(index) = self.kept_image(png, *width, *height)
        {
            let mut entry = self.entries.remove(index);
            entry.copied_at = at;
            self.entries.insert(0, entry);
            self.save();
            self.refresh_open_view();
            return;
        }
        let id = self.next_id;
        let stored = match copied {
            Copied::Text { text } => Stored::Text { text: text.clone() },
            Copied::Files { paths } => Stored::Files { paths: paths.clone() },
            Copied::Image { png, width, height } => {
                let file = format!("{id}.png");
                let path = self.image_path(&file);
                let written = fs::create_dir_all(path.parent().expect("images have a folder"))
                    .and_then(|()| fs::write(&path, png));
                if let Err(e) = written {
                    log::warn!("could not keep a copied image: {e}");
                    return;
                }
                Stored::Image { file, width: *width, height: *height }
            }
        };
        self.next_id += 1;
        self.entries.retain(|e| e.stored != stored);
        self.entries.insert(0, Entry { id, copied_at: at, stored });
        self.save();
        self.refresh_open_view();
    }

    fn settings_changed(&mut self, values: &SettingValues) {
        if let Some(SettingValue::Number(days)) = values.get(RETENTION_DAYS) {
            self.retention = DAY.mul_f64(*days);
        }
    }

    fn view_results(&mut self, query: &ViewQuery) -> ViewAnswer {
        self.forget_older_than_retention(query.at);
        self.open_view = Some(query.clone());
        ViewAnswer::Now(self.view(&query.text))
    }

    fn close_view(&mut self, _still_open: usize) {
        self.open_view = None;
    }

    fn run_action(&mut self, run: &ActionRun) -> Answer {
        let selected = self.entries.iter().find(|e| e.id.to_string() == run.result_id);
        let content = selected.map(|e| self.content(&e.stored));
        Answer::Now(match (run.action_id.as_str(), content) {
            (PASTE, Some(content)) => vec![Request::PasteContent { content }],
            (COPY, Some(content)) => vec![Request::CopyContent { content }],
            (DELETE, _) => {
                self.keep_only(|e| e.id.to_string() != run.result_id);
                self.refresh_open_view();
                vec![]
            }
            (CLEAR, _) => {
                self.keep_only(|_| false);
                self.refresh_open_view();
                vec![]
            }
            _ => vec![],
        })
    }
}

fn matches(stored: &Stored, words: &[String]) -> bool {
    let haystack = match stored {
        Stored::Text { text } => text.to_lowercase(),
        Stored::Files { paths } => paths.join("\n").to_lowercase(),
        Stored::Image { .. } => return false,
    };
    words.iter().all(|w| haystack.contains(w.as_str()))
}

fn title_of(text: &str) -> String {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    line.chars().take(LONGEST_TITLE).collect()
}

fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

fn as_code(text: &str) -> String {
    let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0).max(2);
    let fence = "`".repeat(longest + 1);
    format!("{fence}\n{text}\n{fence}")
}

pub(super) fn file_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut size = bytes as f64;
    let mut unit = 0;
    while (size * 10.0).round() / 10.0 >= 1024.0 && unit < UNITS.len() - 1 {
        size /= 1024.0;
        unit += 1;
    }
    match unit {
        0 => format!("{bytes} B"),
        _ => format!("{} {}", format!("{size:.1}").trim_end_matches(".0"), UNITS[unit]),
    }
}

pub(super) fn meta(label: &str, text: &str) -> MetadataEntry {
    MetadataEntry { label: label.into(), text: text.into() }
}
