mod builtins;

pub use builtins::files::FileSearchPlugin;
pub mod typescript;

use std::{fs, path::Path};

use spotlight_core::protocol::{Manifest, Plugin};
use typescript::{Deliver, TypeScriptPlugin};

include!(concat!(env!("OUT_DIR"), "/builtin_typescript.rs"));

pub const API_VERSION: u32 = 1;

pub fn builtin_plugins(
    catalog: Box<dyn AppCatalog>,
    files: Box<dyn FileIndex>,
    deliver: Deliver,
) -> Vec<Box<dyn Plugin>> {
    load_plugins(catalog, files, None, deliver).plugins
}

pub struct Loaded {
    pub plugins: Vec<Box<dyn Plugin>>,
    pub problems: Vec<String>,
}

pub fn load_plugins(
    catalog: Box<dyn AppCatalog>,
    files: Box<dyn FileIndex>,
    folder: Option<&Path>,
    deliver: Deliver,
) -> Loaded {
    let mut problems = vec![];
    let from_folder = folder.map(|folder| read_folder(folder, &mut problems)).unwrap_or_default();
    let replaced = |id: &str| from_folder.iter().any(|(m, _)| m.id == id);

    let mut plugins = rust_plugins(catalog);
    plugins.push(Box::new(FileSearchPlugin::new(files, deliver.clone())));
    plugins.retain(|p| !replaced(&p.manifest().id));
    let builtin = BUILTIN_TYPESCRIPT.iter().map(|(manifest, source)| {
        let manifest: Manifest = serde_json::from_str(manifest).expect("a Built-in Plugin's manifest is valid");
        (manifest, source.to_string())
    });
    let typescript: Vec<(Manifest, String)> =
        builtin.filter(|(m, _)| !replaced(&m.id)).chain(from_folder.iter().cloned()).collect();

    for (manifest, source) in typescript {
        let holder = plugins.iter().map(|p| p.manifest()).find(|m| m.bangs);
        if let Some(holder) = holder.filter(|_| manifest.bangs) {
            problems.push(format!("{} wasn't loaded, because {} already handles Bangs.", manifest.name, holder.name));
            continue;
        }
        plugins.push(Box::new(TypeScriptPlugin::new(manifest, source, deliver.clone())));
    }
    Loaded { plugins, problems }
}

fn read_folder(folder: &Path, problems: &mut Vec<String>) -> Vec<(Manifest, String)> {
    let Ok(entries) = fs::read_dir(folder) else { return vec![] };
    let mut plugins: Vec<_> = entries.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    plugins.sort();
    plugins
        .into_iter()
        .filter_map(|plugin| {
            let name = plugin.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let read = || -> Result<(Manifest, String), String> {
                let manifest = fs::read_to_string(plugin.join("manifest.json")).map_err(|e| e.to_string())?;
                let manifest: Manifest = serde_json::from_str(&manifest).map_err(|e| e.to_string())?;
                let source = fs::read_to_string(plugin.join("index.js")).map_err(|e| e.to_string())?;
                Ok((manifest, source))
            };
            match read() {
                Ok((manifest, _)) if manifest.api_version != API_VERSION => {
                    problems.push(format!(
                        "{} needs Spotlight's Plugin API version {}, and this Spotlight has version {API_VERSION}.",
                        manifest.name, manifest.api_version
                    ));
                    None
                }
                Ok(plugin) => Some(plugin),
                Err(e) => {
                    problems.push(format!("{name}: {e}"));
                    None
                }
            }
        })
        .collect()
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
