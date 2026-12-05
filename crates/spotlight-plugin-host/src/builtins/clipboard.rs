use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU32, Ordering},
};

use serde::{Deserialize, Serialize};
use spotlight_core::{
    ClipboardContent, Copied, Detail, Icon, Layout, MetadataEntry, Symbol, Timestamp,
    protocol::{
        ActionRun, ActionSpec, Answer, CommandSpec, Manifest, Permission, Plugin, Request, ResultSpec, ViewAnswer,
        ViewQuery, ViewSpec,
    },
};

use crate::storage::Store;

pub const ID: &str = "clipboard-history";
const COMMAND: &str = "clipboard-history";
const KEY: &str = "entries";
const PASTE: &str = "paste";
const COPY: &str = "copy";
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
    copied_at: u64,
    #[serde(flatten)]
    stored: Stored,
}

pub struct ClipboardHistoryPlugin {
    entries: Vec<Entry>,
    next_id: u64,
    store: Store,
    folder: Folder,
}

// Without a data folder (as in tests) images still need a file the Shell can paste and draw,
// so they go to a scratch folder that is removed with the Plugin.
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
    pub fn new(data_folder: Option<PathBuf>) -> Self {
        let store = Store::open(data_folder.as_ref().map(|folder| folder.join("history.json")));
        let folder = match data_folder {
            Some(folder) => Folder::Data(folder),
            None => {
                static SCRATCH: AtomicU32 = AtomicU32::new(0);
                let n = SCRATCH.fetch_add(1, Ordering::Relaxed);
                Folder::Scratch(std::env::temp_dir().join(format!("spotlight-clipboard-{}-{n}", std::process::id())))
            }
        };
        let entries: Vec<Entry> = store.get(KEY).and_then(|json| serde_json::from_str(&json).ok()).unwrap_or_default();
        let next_id = entries.iter().map(|e| e.id + 1).max().unwrap_or(0);
        let mut plugin = Self { entries, next_id, store, folder };
        let images = plugin.image_path("");
        plugin.entries.retain(|e| match &e.stored {
            Stored::Image { file, .. } => images.join(file).exists(),
            _ => true,
        });
        plugin
    }

    // Pasting an image from history puts it back on the clipboard, and the watcher reports
    // it as a new copy. Matching the bytes moves the kept image up instead of saving it twice.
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
            eprintln!("could not save Clipboard History: {e}");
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
                let path = self.image_path(file).display().to_string();
                let size = format!("{width} × {height}");
                (
                    format!("Image ({size})"),
                    Icon::Image { path: path.clone() },
                    Detail {
                        markdown: format!("![Image](<{path}>)"),
                        metadata: vec![meta("Type", "Image"), meta("Size", &size)],
                    },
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
            actions: vec![ActionSpec::new(PASTE, "Paste"), ActionSpec::new(COPY, "Copy to Clipboard")],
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
            commands: vec![CommandSpec::new(COMMAND, "Clipboard History").view("clip")],
            permissions: vec![Permission::ClipboardRead, Permission::ClipboardWrite, Permission::Paste],
            ..Manifest::default()
        }
    }

    fn clipboard_changed(&mut self, copied: &Copied, at: Timestamp) {
        if let Copied::Image { png, width, height } = copied
            && let Some(index) = self.kept_image(png, *width, *height)
        {
            let mut entry = self.entries.remove(index);
            entry.copied_at = at.0;
            self.entries.insert(0, entry);
            self.save();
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
                    eprintln!("could not keep a copied image: {e}");
                    return;
                }
                Stored::Image { file, width: *width, height: *height }
            }
        };
        self.next_id += 1;
        // Copying the same thing again moves it to the top rather than repeating it.
        self.entries.retain(|e| e.stored != stored);
        self.entries.insert(0, Entry { id, copied_at: at.0, stored });
        self.save();
    }

    fn view_results(&mut self, query: &ViewQuery) -> ViewAnswer {
        let words: Vec<String> = query.text.split_whitespace().map(str::to_lowercase).collect();
        let results = self
            .entries
            .iter()
            .filter(|e| words.is_empty() || matches(&e.stored, &words))
            .map(|e| self.result(e))
            .collect();
        ViewAnswer::Now(ViewSpec { results, filtering: false, layout: Layout::List { detail_pane: true } })
    }

    fn run_action(&mut self, run: &ActionRun) -> Answer {
        let Some(entry) = self.entries.iter().find(|e| e.id.to_string() == run.result_id) else {
            return Answer::Now(vec![]);
        };
        let content = self.content(&entry.stored);
        Answer::Now(match run.action_id.as_str() {
            PASTE => vec![Request::PasteContent { content }],
            COPY => vec![Request::CopyContent { content }],
            _ => vec![],
        })
    }
}

// Images have no words to match, so a search leaves them out.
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

// A fence longer than any run of backticks in the text, so the text shows exactly as copied.
fn as_code(text: &str) -> String {
    let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0).max(2);
    let fence = "`".repeat(longest + 1);
    format!("{fence}\n{text}\n{fence}")
}

fn meta(label: &str, text: &str) -> MetadataEntry {
    MetadataEntry { label: label.into(), text: text.into() }
}
