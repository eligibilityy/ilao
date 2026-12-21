use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Path, PathBuf},
    time::Duration,
};

use ilao_core::theme;
use notify_debouncer_mini::{
    DebounceEventResult, Debouncer, new_debouncer,
    notify::{RecommendedWatcher, RecursiveMode},
};

use crate::busy_file::read_when_free;

pub const FOLDER_NAME: &str = "themes";

const QUIET_FOR: Duration = Duration::from_millis(100);

pub fn set_up(folder: &Path) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    let schema = folder.join(theme::SCHEMA_FILE_NAME);
    if fs::read_to_string(&schema).ok().as_deref() != Some(theme::SCHEMA) {
        fs::write(schema, theme::SCHEMA)?;
    }
    for (name, text) in theme::SHIPPED {
        let path = folder.join(name);
        if !path.exists() {
            fs::write(path, text)?;
        }
    }
    add_new(folder, &added_file(folder))
}

fn added_file(folder: &Path) -> PathBuf {
    let name = folder.file_name().unwrap_or_default().to_string_lossy();
    folder.with_file_name(format!("{name}-added.json"))
}

fn add_new(folder: &Path, added_file: &Path) -> io::Result<()> {
    let mut added: BTreeSet<String> = match fs::read(added_file) {
        Ok(saved) => serde_json::from_slice(&saved).unwrap_or_default(),
        Err(e) if e.kind() == io::ErrorKind::NotFound => BTreeSet::new(),
        Err(e) => return Err(e),
    };
    let before = added.len();
    for (name, text) in theme::EXTRA {
        if !added.insert(name.into()) {
            continue;
        }
        let path = folder.join(name);
        if !path.exists() {
            fs::write(path, text)?;
        }
    }
    if added.len() == before {
        return Ok(());
    }
    fs::write(added_file, serde_json::to_string_pretty(&added)?)
}

pub fn read(folder: &Path) -> BTreeMap<String, String> {
    let mut themes = BTreeMap::new();
    let Ok(entries) = fs::read_dir(folder) else { return themes };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if !name.ends_with(".json") || name == theme::SCHEMA_FILE_NAME {
            continue;
        }
        if let Some(text) = read_file(&entry.path()) {
            themes.insert(name, text);
        }
    }
    themes
}

fn read_file(path: &Path) -> Option<String> {
    match read_when_free(path) {
        Ok(bytes) => Some(String::from_utf8_lossy(&bytes).into_owned()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => {
            log::warn!("could not read {}: {e}", path.display());
            None
        }
    }
}

pub fn watch(
    folder: PathBuf,
    changed: impl Fn(BTreeMap<String, String>) + Send + 'static,
) -> notify_debouncer_mini::notify::Result<Debouncer<RecommendedWatcher>> {
    let watched = folder.clone();
    let mut debouncer = new_debouncer(QUIET_FOR, move |events: DebounceEventResult| match events {
        Ok(_) => changed(read(&folder)),
        Err(e) => log::warn!("watching the themes folder: {e}"),
    })?;
    debouncer.watcher().watch(&watched, RecursiveMode::NonRecursive)?;
    Ok(debouncer)
}

#[cfg(test)]
mod tests {
    use std::{sync::mpsc, time::Instant};

    use super::*;

    fn folder(test: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("ilao-test-themes-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let _ = fs::remove_file(added_file(&folder));
        folder
    }

    #[test]
    fn setting_up_writes_the_schema_and_shipped_themes_but_keeps_edited_ones() {
        let folder = folder("set-up");
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("dark.json"), "my own dark").unwrap();
        fs::write(folder.join(theme::SCHEMA_FILE_NAME), "an old schema").unwrap();

        set_up(&folder).unwrap();

        assert_eq!(fs::read_to_string(folder.join(theme::SCHEMA_FILE_NAME)).unwrap(), theme::SCHEMA);
        assert_eq!(fs::read_to_string(folder.join("dark.json")).unwrap(), "my own dark");
        let found = read(&folder);
        assert_eq!(found.len(), theme::SHIPPED.len() + theme::EXTRA.len(), "the schema isn't a Theme");
    }

    #[test]
    fn a_deleted_theme_stays_deleted_except_light_and_dark() {
        let folder = folder("deleted");
        set_up(&folder).unwrap();
        fs::write(folder.join("nord.json"), "my own nord").unwrap();
        for name in ["gruvbox-dark.json", "dark.json"] {
            fs::remove_file(folder.join(name)).unwrap();
        }

        set_up(&folder).unwrap();

        let found = read(&folder);
        assert!(!found.contains_key("gruvbox-dark.json"));
        assert!(found.contains_key("dark.json"));
        assert_eq!(found["nord.json"], "my own nord");
    }

    #[test]
    fn saving_a_theme_is_reported_within_a_second() {
        let folder = folder("watch");
        fs::create_dir_all(&folder).unwrap();
        let (sender, received) = mpsc::channel();
        let _watcher = watch(folder.clone(), move |files| {
            let _ = sender.send(files);
        })
        .unwrap();

        let saved = Instant::now();
        fs::write(folder.join("Mine.json"), "{}").unwrap();

        let files = received.recv_timeout(Duration::from_secs(1)).expect("reported within a second");
        assert_eq!(files.get("mine.json").map(String::as_str), Some("{}"));
        assert!(saved.elapsed() < Duration::from_secs(1));
    }
}
