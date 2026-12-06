use std::{
    fs, io,
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

use notify_debouncer_mini::{
    DebounceEventResult, DebouncedEventBatch, Debouncer, new_debouncer,
    notify::{RecommendedWatcher, RecursiveMode},
};
use spotlight_core::settings;

pub const FILE_NAME: &str = "settings.json";

// Editors save in bursts, writing a temporary file and then renaming it.
const QUIET_FOR: Duration = Duration::from_millis(100);

/// Writes the published schema beside the settings file, so an editor can check it.
pub fn set_up(folder: &Path) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    let schema = folder.join(settings::SCHEMA_FILE_NAME);
    if fs::read_to_string(&schema).ok().as_deref() != Some(settings::SCHEMA) {
        fs::write(schema, settings::SCHEMA)?;
    }
    Ok(())
}

/// The file's text, or None when there is none. An editor may hold the file for a moment after
/// saving, so this retries briefly.
pub fn read(path: &Path) -> Option<String> {
    for _ in 0..10 {
        match fs::read(path) {
            Ok(bytes) => return Some(String::from_utf8_lossy(&bytes).into_owned()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => return None,
            Err(_) => thread::sleep(Duration::from_millis(20)),
        }
    }
    eprintln!("could not read {}", path.display());
    None
}

/// Written whole and then renamed into place, so a crash never leaves half a file.
pub fn save(path: &Path, text: &str) -> io::Result<()> {
    let unfinished = path.with_extension("json.new");
    fs::write(&unfinished, text)?;
    fs::rename(&unfinished, path)
}

/// Calls `changed` with the file's text after it is saved, by the launcher or by hand.
pub fn watch(
    path: PathBuf,
    changed: impl Fn(Option<String>) + Send + 'static,
) -> notify_debouncer_mini::notify::Result<Debouncer<RecommendedWatcher>> {
    let folder = path.parent().expect("the settings file is in a folder").to_path_buf();
    let mut debouncer = new_debouncer(QUIET_FOR, move |events: DebounceEventResult| match events {
        // The folder holds other files the launcher saves often, such as frecency.
        Ok(DebouncedEventBatch::Events(events)) if events.iter().all(|e| e.path.file_name() != path.file_name()) => {}
        // Including a rescan, after which nothing can be assumed.
        Ok(_) => changed(read(&path)),
        Err(e) => eprintln!("watching the settings file: {e}"),
    })?;
    debouncer.watcher().watch(&folder, RecursiveMode::NonRecursive)?;
    Ok(debouncer)
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    #[test]
    fn saving_the_settings_file_is_reported_within_a_second_and_other_files_are_not() {
        let folder = std::env::temp_dir().join(format!("spotlight-test-settings-watch-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let path = folder.join(FILE_NAME);
        let (sender, received) = mpsc::channel();
        let _watcher = watch(path.clone(), move |text| {
            let _ = sender.send(text);
        })
        .unwrap();

        fs::write(folder.join("frecency.json"), "{}").unwrap();
        assert!(received.recv_timeout(Duration::from_millis(500)).is_err(), "another file isn't reported");
        save(&path, r#"{ "theme": "dark" }"#).unwrap();

        let text = received.recv_timeout(Duration::from_secs(1)).expect("reported within a second");
        assert_eq!(text.as_deref(), Some(r#"{ "theme": "dark" }"#));
        let _ = fs::remove_dir_all(&folder);
    }
}
