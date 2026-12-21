mod builtins;
mod files;
mod network;
mod outbox;
pub mod packages;
mod storage;

pub use builtins::{calculator::CalculatorPlugin, files::FileSearchPlugin};
pub use files::{FileIndex, FileScope, Fit, Found, FoundFile, Words, best_first, is_inside};
pub use network::{GIVE_UP_AFTER, HttpRequest, HttpResponse, Network, Offline, Web};
pub mod typescript;

use std::{
    collections::BTreeMap,
    fs, io,
    path::{Component, Path, PathBuf},
    sync::Arc,
};

pub use ilao_core::Rect;
use ilao_core::{
    FileHashes, Icon, Reload,
    protocol::{Manifest, Plugin},
};
use typescript::{Deliver, Options, TypeScriptPlugin};

include!(concat!(env!("OUT_DIR"), "/builtin_typescript.rs"));

pub const API_VERSION: u32 = 1;

pub fn builtin_plugins(
    catalog: Box<dyn AppCatalog>,
    files: Box<dyn FileIndex>,
    desktop: Arc<dyn Desktop>,
    network: Arc<dyn Network>,
    deliver: Deliver,
) -> Vec<Box<dyn Plugin>> {
    load_plugins(catalog, files, desktop, network, &Folders::default(), deliver).plugins
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Folders {
    pub plugins: Option<PathBuf>,
    pub data: Option<PathBuf>,
    pub cache: Option<PathBuf>,
}

pub struct Loaded {
    pub plugins: Vec<Box<dyn Plugin>>,
    pub installed: Vec<Box<dyn Plugin>>,
    pub problems: Vec<String>,
    pub reloader: Reloader,
}

pub fn load_plugins(
    catalog: Box<dyn AppCatalog>,
    files: Box<dyn FileIndex>,
    desktop: Arc<dyn Desktop>,
    network: Arc<dyn Network>,
    folders: &Folders,
    deliver: Deliver,
) -> Loaded {
    let mut problems = vec![];
    let mut last_read = BTreeMap::new();
    let from_folder =
        folders.plugins.as_deref().map(|f| read_folder(f, &mut last_read, &mut problems)).unwrap_or_default();

    let calculator_folder = folders.cache.as_ref().map(|cache| cache.join("calculator"));
    let calculator =
        CalculatorPlugin::with_currency(network.clone(), calculator_folder, desktop.currency(), deliver.clone());
    let mut plugins = rust_plugins_with(catalog, calculator);
    let files_folder = folders.data.as_ref().map(|data| data.join(builtins::files::ID));
    plugins.push(Box::new(FileSearchPlugin::new(files, files_folder, deliver.clone())));
    let clipboard_folder = folders.data.as_ref().map(|data| data.join(builtins::clipboard::ID));
    plugins.push(Box::new(builtins::clipboard::ClipboardHistoryPlugin::new(clipboard_folder, deliver.clone())));
    let colors_folder = folders.data.as_ref().map(|data| data.join(builtins::colors::ID));
    plugins.push(Box::new(builtins::colors::ColorPickerPlugin::new(colors_folder)));
    let texts_folder = folders.cache.as_ref().map(|cache| cache.join(builtins::screenshots::ID));
    let screenshots = builtins::screenshots::ScreenshotsPlugin::new(desktop.clone(), texts_folder, deliver.clone());
    plugins.push(Box::new(screenshots));
    plugins.extend(desktop_plugins(desktop.clone()));
    for (manifest, source) in BUILTIN_TYPESCRIPT {
        let manifest: Manifest = serde_json::from_str(manifest).expect("a Built-in Plugin's manifest is valid");
        let options = options_for(folders, &network, &desktop, &manifest.id);
        let source = source.to_string();
        plugins.push(Box::new(TypeScriptPlugin::with_options(manifest, source, deliver.clone(), options)));
    }

    let builtin: Vec<Manifest> = plugins.iter().map(|p| p.manifest()).collect();
    let mut manifests = builtin.clone();
    manifests.retain(|m| !from_folder.iter().any(|(installed, ..)| installed.id == m.id));
    let mut installed: Vec<Box<dyn Plugin>> = vec![];
    for (manifest, source, files) in from_folder {
        if let Some(problem) = refused(&manifests, &manifest) {
            problems.push(problem);
            continue;
        }
        let options = options_for(folders, &network, &desktop, &manifest.id);
        manifests.push(manifest.clone());
        let plugin = TypeScriptPlugin::not_started(manifest, source, deliver.clone(), options);
        installed.push(Box::new(plugin.read_from(files)));
    }
    let reloader = Reloader { folders: folders.clone(), network, desktop, deliver, last_read, manifests, builtin };
    Loaded { plugins, installed, problems, reloader }
}

fn options_for(folders: &Folders, network: &Arc<dyn Network>, desktop: &Arc<dyn Desktop>, id: &str) -> Options {
    Options {
        network: network.clone(),
        desktop: Some(desktop.clone()),
        data_folder: folders.data.as_ref().map(|data| data.join(id)),
        cache_folder: folders.cache.as_ref().map(|cache| cache.join(id)),
        ..Options::default()
    }
}

pub struct Reloader {
    folders: Folders,
    network: Arc<dyn Network>,
    desktop: Arc<dyn Desktop>,
    deliver: Deliver,
    last_read: BTreeMap<PathBuf, PluginFiles>,
    manifests: Vec<Manifest>,
    builtin: Vec<Manifest>,
}

impl Reloader {
    pub fn changed(&mut self, may_run: impl Fn(&Manifest) -> bool) -> Vec<Reload> {
        let Some(root) = self.folders.plugins.clone() else { return vec![] };
        let Ok(folders) = plugin_folders(&root) else { return vec![] };
        let mut reloads = vec![];
        let gone: Vec<PathBuf> = self.last_read.keys().filter(|folder| !folders.contains(folder)).cloned().collect();
        for folder in gone {
            let Some(id) = self.last_read.remove(&folder).and_then(|files| files.id()) else { continue };
            self.last_read.retain(|_, files| files.id().as_ref() != Some(&id));
            self.forget(&id);
            reloads.push(Reload::Removed(id));
        }
        for folder in folders {
            let files = PluginFiles::read(&folder);
            if self.last_read.get(&folder) == Some(&files) {
                continue;
            }
            self.last_read.insert(folder.clone(), files.clone());
            reloads.push(self.reload(&folder, files, &may_run));
        }
        reloads
    }

    fn forget(&mut self, id: &str) {
        self.manifests.retain(|m| m.id != id);
        self.manifests.extend(self.builtin.iter().filter(|m| m.id == id).cloned());
    }

    fn reload(&mut self, folder: &Path, files: PluginFiles, may_run: &impl Fn(&Manifest) -> bool) -> Reload {
        let hashes = files.hashes();
        let (manifest, source) = match files.plugin(folder) {
            Ok(plugin) => plugin,
            Err((plugin, problem)) => return Reload::Failed { plugin, problem },
        };
        let id = Some(manifest.id.clone());
        if let Some(problem) = bangs_taken(&self.manifests, &manifest) {
            return Reload::Failed { plugin: id, problem };
        }
        let options = options_for(&self.folders, &self.network, &self.desktop, &manifest.id);
        let deliver = self.deliver.clone();
        let loaded = match may_run(&manifest) {
            true => TypeScriptPlugin::loaded(manifest.clone(), source, deliver, options),
            false => Ok(TypeScriptPlugin::not_started(manifest.clone(), source, deliver, options)),
        };
        match loaded {
            Ok(plugin) => {
                self.manifests.retain(|m| m.id != manifest.id);
                self.manifests.push(manifest);
                Reload::Loaded(Box::new(plugin.read_from(hashes)))
            }
            Err(failure) => {
                Reload::Failed { plugin: id, problem: format!("{}: {}", manifest.name, failure.describe()) }
            }
        }
    }
}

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

    fn id(&self) -> Option<String> {
        let manifest: Manifest = serde_json::from_str(self.manifest.as_ref().ok()?).ok()?;
        Some(manifest.id)
    }

    fn hashes(&self) -> FileHashes {
        let files = [("manifest.json", &self.manifest), ("index.js", &self.source)];
        let read = files.into_iter().filter_map(|(name, text)| Some((name, text.as_ref().ok()?)));
        read.map(|(name, text)| (name.into(), packages::sha256(text.as_bytes()))).collect()
    }

    fn plugin(self, folder: &Path) -> Result<(Manifest, String), (Option<String>, String)> {
        let name = folder_name(folder);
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
                    "{} needs ilao's Plugin API version {}, and this ilao has version {API_VERSION}.",
                    manifest.name, manifest.api_version
                ),
            ));
        }
        if let Some(problem) = manifest.problem() {
            return Err((id, format!("{name}: {problem}")));
        }
        let manifest = with_images_in(manifest, folder).map_err(|e| (id.clone(), format!("{name}: {e}")))?;
        let source = self.source.map_err(|e| (id, format!("{name}: {e}")))?;
        Ok((manifest, source))
    }
}

fn refused(loaded: &[Manifest], manifest: &Manifest) -> Option<String> {
    if manifest.id == ilao_core::SETTINGS_PLUGIN_ID {
        return Some(format!("{} wasn't loaded, because ilao's Settings already use its id.", manifest.name));
    }
    if let Some(other) = loaded.iter().find(|m| m.id == manifest.id) {
        return Some(format!("{} wasn't loaded, because {} has the same id.", manifest.name, other.name));
    }
    bangs_taken(loaded, manifest)
}

fn bangs_taken(loaded: &[Manifest], manifest: &Manifest) -> Option<String> {
    let holder = loaded.iter().find(|m| m.bangs && m.id != manifest.id).filter(|_| manifest.bangs)?;
    Some(format!("{} wasn't loaded, because {} already handles Bangs.", manifest.name, holder.name))
}

fn plugin_folders(root: &Path) -> io::Result<Vec<PathBuf>> {
    let mut folders: Vec<_> = fs::read_dir(root)?.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    folders.sort();
    Ok(folders)
}

fn folder_name(folder: &Path) -> String {
    folder.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn read_folder(
    root: &Path,
    last_read: &mut BTreeMap<PathBuf, PluginFiles>,
    problems: &mut Vec<String>,
) -> Vec<(Manifest, String, FileHashes)> {
    plugin_folders(root)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|folder| {
            let files = PluginFiles::read(&folder);
            last_read.insert(folder.clone(), files.clone());
            let hashes = files.hashes();
            let (manifest, source) = files.plugin(&folder).map_err(|(_, problem)| problems.push(problem)).ok()?;
            Some((manifest, source, hashes))
        })
        .collect()
}

fn with_images_in(mut manifest: Manifest, folder: &Path) -> Result<Manifest, String> {
    let icons = manifest.icon.iter_mut().chain(manifest.commands.iter_mut().filter_map(|c| c.icon.as_mut()));
    for icon in icons.chain(manifest.fallbacks.iter_mut().filter_map(|f| f.icon.as_mut())) {
        match icon {
            Icon::Image { path } => {
                let parts = Path::new(path.as_str()).components();
                let inside = !path.is_empty() && parts.into_iter().all(|c| matches!(c, Component::Normal(_)));
                if !inside {
                    return Err(format!("its icon \"{path}\" has to be a file in its own folder."));
                }
                *path = folder.join(path.as_str()).display().to_string();
            }
            Icon::Symbol { .. } | Icon::Emoji { .. } | Icon::Brand { .. } => {}
            Icon::App { .. } | Icon::File { .. } | Icon::Color { .. } | Icon::Letter { .. } | Icon::Theme { .. } => {
                return Err("its icons can be a symbol, an emoji, a brand, or an image in its own folder.".into());
            }
        }
    }
    Ok(manifest)
}

fn is_plain_name(id: &str) -> bool {
    !id.is_empty() && !id.starts_with('.') && id.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
}

pub fn rust_plugins(catalog: Box<dyn AppCatalog>) -> Vec<Box<dyn Plugin>> {
    rust_plugins_with(catalog, CalculatorPlugin::default())
}

fn rust_plugins_with(catalog: Box<dyn AppCatalog>, calculator: CalculatorPlugin) -> Vec<Box<dyn Plugin>> {
    vec![
        Box::new(builtins::launcher::LauncherPlugin),
        Box::new(builtins::apps::AppsPlugin { catalog }),
        Box::new(calculator),
        Box::new(builtins::timers::TimersPlugin::default()),
    ]
}

pub fn desktop_plugins(desktop: Arc<dyn Desktop>) -> Vec<Box<dyn Plugin>> {
    vec![
        Box::new(builtins::windows::SwitchWindowsPlugin { desktop: desktop.clone() }),
        Box::new(builtins::windows::WindowManagementPlugin::new(desktop.clone())),
        Box::new(builtins::windows::QuitAppsPlugin { desktop: desktop.clone() }),
        Box::new(builtins::windows::AppearancePlugin { desktop }),
    ]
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

#[derive(Debug, Clone, PartialEq)]
pub struct OpenWindow {
    pub id: u64,
    pub title: String,
    pub app: String,
    pub exe: Option<String>,
    pub process: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipboardBusy;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoText {
    Unreadable,
    NotNow,
    NoReader,
}

pub trait Desktop: Send + Sync {
    fn windows(&self) -> Vec<OpenWindow>;
    fn window_before_launcher(&self) -> Option<u64>;
    fn frame(&self, window: u64) -> Option<Rect>;
    fn work_areas(&self) -> Vec<Rect>;
    fn dark_mode(&self) -> bool;
    fn currency(&self) -> Option<String>;
    fn clipboard_text(&self) -> Result<Option<String>, ClipboardBusy>;
    fn screenshots_folder(&self) -> Option<PathBuf>;
    fn text_in_picture(&self, picture: &Path) -> Result<String, NoText>;
}
