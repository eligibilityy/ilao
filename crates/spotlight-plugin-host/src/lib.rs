mod builtins;
mod storage;

pub use builtins::files::FileSearchPlugin;
pub mod typescript;

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use spotlight_core::{
    Reload,
    protocol::{Manifest, Plugin},
};
use typescript::{Deliver, Options, TypeScriptPlugin};

include!(concat!(env!("OUT_DIR"), "/builtin_typescript.rs"));

pub const API_VERSION: u32 = 1;

pub fn builtin_plugins(
    catalog: Box<dyn AppCatalog>,
    files: Box<dyn FileIndex>,
    deliver: Deliver,
) -> Vec<Box<dyn Plugin>> {
    load_plugins(catalog, files, &Folders::default(), deliver).plugins
}

// Each Plugin keeps its storage in `data/<id>` and its cache in `cache/<id>`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Folders {
    pub plugins: Option<PathBuf>,
    pub data: Option<PathBuf>,
    pub cache: Option<PathBuf>,
    pub settings_file: Option<PathBuf>,
}

pub struct Loaded {
    pub plugins: Vec<Box<dyn Plugin>>,
    pub problems: Vec<String>,
    pub reloader: Reloader,
}

pub fn load_plugins(
    catalog: Box<dyn AppCatalog>,
    files: Box<dyn FileIndex>,
    folders: &Folders,
    deliver: Deliver,
) -> Loaded {
    let mut problems = vec![];
    let mut last_read = BTreeMap::new();
    let from_folder =
        folders.plugins.as_deref().map(|f| read_folder(f, &mut last_read, &mut problems)).unwrap_or_default();
    let replaced = |id: &str| from_folder.iter().any(|(m, _)| m.id == id);

    let mut plugins = rust_plugins(catalog);
    plugins.push(Box::new(FileSearchPlugin::new(files, deliver.clone())));
    let clipboard_folder = folders.data.as_ref().map(|data| data.join(builtins::clipboard::ID));
    let settings = folders.settings_file.as_deref().map(|path| read_settings(path, &mut problems)).unwrap_or_default();
    let clipboard_settings = settings.get("plugins").and_then(|plugins| plugins.get(builtins::clipboard::ID));
    let retention = builtins::clipboard::retention(clipboard_settings).unwrap_or_else(|problem| {
        problems.push(problem);
        builtins::clipboard::retention(None).expect("the default retention")
    });
    plugins.push(Box::new(builtins::clipboard::ClipboardHistoryPlugin::new(
        clipboard_folder,
        retention,
        deliver.clone(),
    )));
    plugins.retain(|p| !replaced(&p.manifest().id));
    let builtin = BUILTIN_TYPESCRIPT.iter().map(|(manifest, source)| {
        let manifest: Manifest = serde_json::from_str(manifest).expect("a Built-in Plugin's manifest is valid");
        (manifest, source.to_string())
    });
    let typescript: Vec<(Manifest, String)> =
        builtin.filter(|(m, _)| !replaced(&m.id)).chain(from_folder.iter().cloned()).collect();

    for (manifest, source) in typescript {
        let manifests: Vec<Manifest> = plugins.iter().map(|p| p.manifest()).collect();
        if let Some(problem) = bangs_taken(&manifests, &manifest) {
            problems.push(problem);
            continue;
        }
        let options = options_for(folders, &manifest.id);
        plugins.push(Box::new(TypeScriptPlugin::with_options(manifest, source, deliver.clone(), options)));
    }
    let manifests = plugins.iter().map(|p| p.manifest()).collect();
    let reloader = Reloader { folders: folders.clone(), deliver, last_read, manifests };
    Loaded { plugins, problems, reloader }
}

fn options_for(folders: &Folders, id: &str) -> Options {
    Options {
        data_folder: folders.data.as_ref().map(|data| data.join(id)),
        cache_folder: folders.cache.as_ref().map(|cache| cache.join(id)),
        ..Options::default()
    }
}

/// Reads Plugins again from the plugins folder when their files change.
pub struct Reloader {
    folders: Folders,
    deliver: Deliver,
    last_read: BTreeMap<PathBuf, PluginFiles>,
    // Every Plugin's Manifest, so a reloaded one is held to the same rules as at startup.
    manifests: Vec<Manifest>,
}

impl Reloader {
    /// Each Plugin whose manifest or bundle changed since it was last read, loaded again.
    pub fn changed(&mut self) -> Vec<Reload> {
        let Some(root) = self.folders.plugins.clone() else { return vec![] };
        let mut reloads = vec![];
        for folder in plugin_folders(&root) {
            let files = PluginFiles::read(&folder);
            if self.last_read.get(&folder) == Some(&files) {
                continue;
            }
            self.last_read.insert(folder.clone(), files.clone());
            reloads.push(self.reload(&folder, files));
        }
        reloads
    }

    fn reload(&mut self, folder: &Path, files: PluginFiles) -> Reload {
        let (manifest, source) = match files.plugin(&folder_name(folder)) {
            Ok(plugin) => plugin,
            Err((plugin, problem)) => return Reload::Failed { plugin, problem },
        };
        let id = Some(manifest.id.clone());
        if let Some(problem) = bangs_taken(&self.manifests, &manifest) {
            return Reload::Failed { plugin: id, problem };
        }
        let options = options_for(&self.folders, &manifest.id);
        match TypeScriptPlugin::loaded(manifest.clone(), source, self.deliver.clone(), options) {
            Ok(plugin) => {
                self.manifests.retain(|m| m.id != manifest.id);
                self.manifests.push(manifest);
                Reload::Loaded(Box::new(plugin))
            }
            Err(failure) => {
                Reload::Failed { plugin: id, problem: format!("{}: {}", manifest.name, failure.describe()) }
            }
        }
    }
}

// A Plugin folder's files as they were last read, so an unchanged Plugin isn't reloaded.
#[derive(Debug, Clone, PartialEq)]
struct PluginFiles {
    manifest: Result<String, String>,
    source: Result<String, String>,
}

impl PluginFiles {
    fn read(folder: &Path) -> Self {
        let read = |file: &str| fs::read_to_string(folder.join(file)).map_err(|e| e.to_string());
        Self { manifest: read("manifest.json"), source: read("index.js") }
    }

    // A problem names the Plugin's id when its Manifest could be read.
    fn plugin(self, name: &str) -> Result<(Manifest, String), (Option<String>, String)> {
        let manifest = self.manifest.map_err(|e| (None, format!("{name}: {e}")))?;
        let manifest: Manifest = serde_json::from_str(&manifest).map_err(|e| (None, format!("{name}: {e}")))?;
        let id = Some(manifest.id.clone());
        if !is_plain_name(&manifest.id) {
            return Err((
                id,
                format!(
                    "{name}: its id \"{}\" can only use letters, digits, '.', '-' and '_', and can't start with '.'.",
                    manifest.id
                ),
            ));
        }
        if manifest.api_version != API_VERSION {
            return Err((
                id,
                format!(
                    "{} needs Spotlight's Plugin API version {}, and this Spotlight has version {API_VERSION}.",
                    manifest.name, manifest.api_version
                ),
            ));
        }
        let source = self.source.map_err(|e| (id, format!("{name}: {e}")))?;
        Ok((manifest, source))
    }
}

// Only one Plugin may handle Bangs. One replacing itself still may.
fn bangs_taken(loaded: &[Manifest], manifest: &Manifest) -> Option<String> {
    let holder = loaded.iter().find(|m| m.bangs && m.id != manifest.id).filter(|_| manifest.bangs)?;
    Some(format!("{} wasn't loaded, because {} already handles Bangs.", manifest.name, holder.name))
}

fn plugin_folders(root: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(root) else { return vec![] };
    let mut folders: Vec<_> = entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    folders.sort();
    folders
}

fn folder_name(folder: &Path) -> String {
    folder.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn read_folder(
    root: &Path,
    last_read: &mut BTreeMap<PathBuf, PluginFiles>,
    problems: &mut Vec<String>,
) -> Vec<(Manifest, String)> {
    plugin_folders(root)
        .into_iter()
        .filter_map(|folder| {
            let files = PluginFiles::read(&folder);
            last_read.insert(folder.clone(), files.clone());
            files.plugin(&folder_name(&folder)).map_err(|(_, problem)| problems.push(problem)).ok()
        })
        .collect()
}

// A Plugin's id names its storage folders.
fn is_plain_name(id: &str) -> bool {
    !id.is_empty() && !id.starts_with('.') && id.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
}

pub fn rust_plugins(catalog: Box<dyn AppCatalog>) -> Vec<Box<dyn Plugin>> {
    vec![
        Box::new(builtins::launcher::LauncherPlugin),
        Box::new(builtins::apps::AppsPlugin { catalog }),
        Box::new(builtins::calculator::CalculatorPlugin),
    ]
}

#[derive(Debug, Clone, PartialEq)]
pub struct FoundFile {
    pub path: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndexUnavailable;

pub trait FileIndex: Send {
    fn search(&self, query: &str, limit: usize) -> Result<Vec<FoundFile>, IndexUnavailable>;
}

#[derive(Debug, Clone, PartialEq)]
pub struct App {
    pub id: String,
    pub name: String,
    pub path: Option<String>,
}

pub trait AppCatalog: Send {
    fn apps(&self) -> Vec<App>;
}

fn read_settings(path: &Path, problems: &mut Vec<String>) -> serde_json::Value {
    let json = match fs::read_to_string(path) {
        Ok(json) => json,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return serde_json::Value::Null,
        Err(e) => {
            problems.push(format!("couldn't read {}, so the default settings are used: {e}", path.display()));
            return serde_json::Value::Null;
        }
    };
    serde_json::from_str(&json).unwrap_or_else(|e| {
        problems.push(format!("{} isn't valid JSON, so the default settings are used: {e}", path.display()));
        serde_json::Value::Null
    })
}
