use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU32, Ordering},
    time::Duration,
};

use ilao_core::{
    ClipboardContent, Color, Copied, CopiedFrom, Detail, Icon, Input, Layout, MetadataEntry, Shortcut, Symbol,
    Timestamp,
    protocol::{
        ActionRun, ActionSpec, Answer, CommandRun, CommandSpec, Confirmation, DropdownItemSpec, DropdownSpec, Manifest,
        Permission, Plugin, Request, ResultSpec, SettingKind, SettingSpec, SettingValue, SettingValues, ViewAnswer,
        ViewQuery, ViewSpec,
    },
};
use serde::{Deserialize, Serialize};

use super::colors::{Format, written_color};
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
const OPEN: &str = "open";
const REVEAL: &str = "reveal";
const COPY_AS: &str = "copy-as-";
const ALL_TYPES: &str = "all";
const DAY: Duration = Duration::from_secs(24 * 60 * 60);
const DEFAULT_RETENTION_DAYS: f64 = 30.0;
const MOST_RETENTION_DAYS: f64 = 3650.0;
const LONGEST_TITLE: usize = 200;
const LONGEST_LINK: usize = 4096;
const LONGEST_EMAIL: usize = 254;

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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    from: Option<CopiedFrom>,
    #[serde(flatten)]
    stored: Stored,
}

#[derive(Debug, Clone, PartialEq)]
enum Kind {
    Text,
    Link { address: String },
    Email { address: String },
    Color(Color),
    Image,
    Files,
}

const TYPES: [(&str, &str); 6] = [
    ("text", "Text"),
    ("link", "Links"),
    ("email", "Emails"),
    ("color", "Colors"),
    ("image", "Images"),
    ("files", "Files"),
];

impl Kind {
    fn of(stored: &Stored) -> Self {
        let text = match stored {
            Stored::Text { text } => text.trim(),
            Stored::Image { .. } => return Kind::Image,
            Stored::Files { .. } => return Kind::Files,
        };
        if let Some(address) = link(text) {
            Kind::Link { address }
        } else if let Some(address) = email(text) {
            Kind::Email { address }
        } else {
            written_color(text).map_or(Kind::Text, Kind::Color)
        }
    }

    fn id(&self) -> &'static str {
        match self {
            Kind::Text => "text",
            Kind::Link { .. } => "link",
            Kind::Email { .. } => "email",
            Kind::Color(_) => "color",
            Kind::Image => "image",
            Kind::Files => "files",
        }
    }
}

fn link(text: &str) -> Option<String> {
    if text.len() > LONGEST_LINK || text.contains(char::is_whitespace) {
        return None;
    }
    let lower = text.to_ascii_lowercase();
    if lower.starts_with("www.") {
        return (!site_of(text).is_empty() && site_of(text).contains('.')).then(|| format!("https://{text}"));
    }
    let is_web = lower.starts_with("https://") || lower.starts_with("http://");
    (is_web && !site_of(text).is_empty()).then(|| text.to_string())
}

fn site_of(address: &str) -> &str {
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = host.rsplit('@').next().unwrap_or_default();
    host.get(..4).filter(|www| www.eq_ignore_ascii_case("www.")).map_or(host, |www| &host[www.len()..])
}

fn email(text: &str) -> Option<String> {
    let address = text.get(..7).filter(|s| s.eq_ignore_ascii_case("mailto:")).map_or(text, |s| &text[s.len()..]);
    let (name, domain) = address.split_once('@')?;
    let in_name = |c: char| c.is_ascii_alphanumeric() || "._%+-'".contains(c);
    let labels: Vec<&str> = domain.split('.').collect();
    let in_label = |c: char| c.is_ascii_alphanumeric() || c == '-';
    let ending = labels.last()?;
    let like_a_2x_image = matches!(labels[0], "1x" | "2x" | "3x" | "4x");
    let fits = address.len() <= LONGEST_EMAIL
        && !name.is_empty()
        && name.chars().all(in_name)
        && labels.len() > 1
        && labels.iter().all(|label| !label.is_empty() && label.chars().all(in_label))
        && ending.len() > 1
        && ending.chars().all(|c| c.is_ascii_alphabetic())
        && !like_a_2x_image;
    fits.then(|| address.to_string())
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
    shown_type: Option<String>,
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
        let mut plugin =
            Self { entries, next_id, store, folder, retention, paused, deliver, open_view: None, shown_type: None };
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
            let nothing = ResultSpec { subtitle: subtitle.into(), ..ResultSpec::new(NOTHING_KEPT, title) };
            return ViewSpec { dropdown: Some(self.types()), ..ViewSpec::searched(vec![nothing]) };
        }
        let results = self
            .entries
            .iter()
            .filter(|e| words.is_empty() || matches(e, &words))
            .map(|e| (e, Kind::of(&e.stored)))
            .filter(|(_, kind)| self.shown_type.as_deref().is_none_or(|shown| shown == kind.id()))
            .map(|(e, kind)| self.result(e, &kind))
            .collect();
        let shown = TYPES.iter().find(|(id, _)| Some(*id) == self.shown_type.as_deref());
        let empty = shown
            .filter(|_| words.is_empty())
            .map(|(_, title)| ResultSpec::new(NOTHING_KEPT, &format!("No {} copied", title.to_lowercase())));
        ViewSpec {
            results,
            layout: Layout::List { detail_pane: true },
            dropdown: Some(self.types()),
            empty,
            ..ViewSpec::default()
        }
    }

    fn types(&self) -> DropdownSpec {
        let item =
            |(value, title): (&str, &str)| DropdownItemSpec { value: value.into(), title: title.into(), section: None };
        DropdownSpec {
            items: std::iter::once((ALL_TYPES, "All Types")).chain(TYPES).map(item).collect(),
            value: self.shown_type.clone().unwrap_or_else(|| ALL_TYPES.into()),
        }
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

    fn type_request(&self, entry: &Entry, action: &str) -> Option<Request> {
        let kind = Kind::of(&entry.stored);
        if let (Kind::Color(color), Some(format)) = (&kind, action.strip_prefix(COPY_AS)) {
            return Some(Request::CopyToClipboard { text: Format::from_id(format)?.write(color) });
        }
        let first = match &entry.stored {
            Stored::Files { paths } => paths.first().cloned(),
            Stored::Image { file, .. } => Some(self.image_path(file).display().to_string()),
            Stored::Text { .. } => None,
        };
        match (action, kind) {
            (OPEN, Kind::Link { address }) => Some(Request::Open { target: address }),
            (OPEN, Kind::Email { address }) => Some(Request::Open { target: format!("mailto:{address}") }),
            (OPEN, _) => Some(Request::Open { target: first? }),
            (REVEAL, _) => Some(Request::ShowInExplorer { path: first? }),
            _ => None,
        }
    }

    fn result(&self, entry: &Entry, kind: &Kind) -> ResultSpec {
        let (title, icon, mut detail) = match &entry.stored {
            Stored::Text { text } => {
                let (icon, metadata) = match kind {
                    Kind::Link { address } => {
                        (Icon::symbol(Symbol::Link), vec![meta("Type", "Link"), meta("Site", site_of(address))])
                    }
                    Kind::Email { .. } => (Icon::symbol(Symbol::Mail), vec![meta("Type", "Email")]),
                    Kind::Color(color) => {
                        let icon = Icon::Color { color: color.clone() };
                        let mut metadata = vec![MetadataEntry { icon: Some(icon.clone()), ..meta("Type", "Color") }];
                        metadata.extend(Format::ALL.map(|f| meta(&f.id().to_uppercase(), &f.write(color))));
                        (icon, metadata)
                    }
                    _ => {
                        let characters = text.chars().count().to_string();
                        (Icon::symbol(Symbol::Text), vec![meta("Type", "Text"), meta("Characters", &characters)])
                    }
                };
                (title_of(text), icon, Detail { markdown: as_code(text), metadata })
            }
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
        if let Some(from) = &entry.from {
            let icon = Some(Icon::File { path: from.exe.clone() });
            detail.metadata.insert(0, MetadataEntry { icon, ..meta("Source", &from.app) });
        }
        let mut actions = vec![
            ActionSpec::new(PASTE, "Paste").with_icon(Symbol::ClipboardPaste),
            ActionSpec::new(COPY, "Copy to Clipboard").with_icon(Symbol::Copy),
        ];
        actions.extend(type_actions(&entry.stored, kind).into_iter().map(|action| action.in_group(1)));
        actions.extend([
            ActionSpec::new(DELETE, "Delete from History")
                .with_icon(Symbol::Trash)
                .with_shortcut(Shortcut::ctrl_shift("X"))
                .in_group(2)
                .destructive(),
            ActionSpec {
                confirm: Some(Confirmation {
                    title: "Clear Clipboard History?".into(),
                    message: Some("Everything you've copied is removed from the history.".into()),
                    confirm_title: "Clear".into(),
                }),
                ..ActionSpec::new(CLEAR, "Clear History").with_icon(Symbol::ListX).in_group(2).destructive()
            },
        ]);
        ResultSpec { icon: Some(icon), actions, detail: Some(detail), ..ResultSpec::new(&entry.id.to_string(), &title) }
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
            permissions: vec![
                Permission::ClipboardRead,
                Permission::ClipboardWrite,
                Permission::Paste,
                Permission::Open,
            ],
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

    fn clipboard_changed(&mut self, copied: &Copied, from: Option<&CopiedFrom>, at: Timestamp) {
        self.forget_older_than_retention(at);
        if self.paused {
            return;
        }
        if let Copied::Image { png, width, height } = copied
            && let Some(index) = self.kept_image(png, *width, *height)
        {
            let mut entry = self.entries.remove(index);
            entry.copied_at = at;
            entry.from = from.cloned().or(entry.from);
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
        let before = self.entries.iter().position(|e| e.stored == stored).map(|at| self.entries.remove(at));
        let from = from.cloned().or_else(|| before.and_then(|e| e.from));
        self.entries.insert(0, Entry { id, copied_at: at, from, stored });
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

    fn dropdown_changed(&mut self, value: &str) {
        self.shown_type = (value != ALL_TYPES).then(|| value.to_string());
        self.refresh_open_view();
    }

    fn close_view(&mut self, _still_open: usize) {
        self.open_view = None;
        self.shown_type = None;
    }

    fn run_action(&mut self, run: &ActionRun) -> Answer {
        let selected = self.entries.iter().find(|e| e.id.to_string() == run.result_id);
        let content = selected.map(|e| self.content(&e.stored));
        if let Some(entry) = selected
            && let Some(request) = self.type_request(entry, &run.action_id)
        {
            return Answer::Now(vec![request]);
        }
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

fn type_actions(stored: &Stored, kind: &Kind) -> Vec<ActionSpec> {
    let open =
        |title: &str, symbol: Symbol| ActionSpec::new(OPEN, title).with_icon(symbol).with_shortcut(Shortcut::ctrl("O"));
    match (kind, stored) {
        (Kind::Link { .. }, _) => vec![open("Open in Browser", Symbol::Globe)],
        (Kind::Email { .. }, _) => vec![open("Write Email", Symbol::Mail)],
        (Kind::Color(color), Stored::Text { text }) => {
            let others = Format::ALL.into_iter().filter(|f| !f.write(color).eq_ignore_ascii_case(text.trim()));
            let copy_as = |f: Format| {
                ActionSpec::new(&format!("{COPY_AS}{}", f.id()), &format!("Copy as {}", f.id().to_uppercase()))
                    .with_icon(Symbol::Copy)
            };
            others.map(copy_as).collect()
        }
        (Kind::Image, _) => vec![open("Open", Symbol::ExternalLink)],
        (_, Stored::Files { paths }) => {
            let alone = (paths.len() == 1).then(|| open("Open", Symbol::ExternalLink));
            let reveal = ActionSpec::new(REVEAL, "Reveal in Explorer").with_icon(Symbol::Folder);
            alone.into_iter().chain([reveal]).collect()
        }
        _ => vec![],
    }
}

fn matches(entry: &Entry, words: &[String]) -> bool {
    let content = match &entry.stored {
        Stored::Text { text } => text.to_lowercase(),
        Stored::Files { paths } => paths.join("\n").to_lowercase(),
        Stored::Image { .. } => String::new(),
    };
    let app = entry.from.as_ref().map(|from| from.app.to_lowercase()).unwrap_or_default();
    words.iter().all(|w| content.contains(w.as_str()) || app.contains(w.as_str()))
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
    MetadataEntry::new(label, text)
}
