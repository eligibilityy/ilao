use std::{
    fs, io,
    path::{Path, PathBuf},
    time::Duration,
};

use ilao_core::{Input, settings};
use notify_debouncer_mini::{
    DebounceEventResult, DebouncedEventBatch, Debouncer, new_debouncer,
    notify::{RecommendedWatcher, RecursiveMode},
};

use crate::busy_file::read_when_free;

pub const FILE_NAME: &str = "settings.json";

const QUIET_FOR: Duration = Duration::from_millis(100);

pub fn set_up(folder: &Path) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    let schema = folder.join(settings::SCHEMA_FILE_NAME);
    if fs::read_to_string(&schema).ok().as_deref() != Some(settings::SCHEMA) {
        fs::write(schema, settings::SCHEMA)?;
    }
    Ok(())
}

pub fn read(path: &Path) -> Input {
    match read_when_free(path) {
        Ok(bytes) => Input::SettingsFile(Some(String::from_utf8_lossy(&bytes).into_owned())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Input::SettingsFile(None),
        Err(e) => Input::SettingsUnreadable(format!("{}: {e}", path.display())),
    }
}

pub fn save(path: &Path, text: &str) -> io::Result<()> {
    let unfinished = path.with_extension("json.new");
    fs::write(&unfinished, text)?;
    fs::rename(&unfinished, path)
}

pub fn watch(
    path: PathBuf,
    changed: impl Fn(Input) + Send + 'static,
) -> notify_debouncer_mini::notify::Result<Debouncer<RecommendedWatcher>> {
    let folder = path.parent().expect("the settings file is in a folder").to_path_buf();
    let mut debouncer = new_debouncer(QUIET_FOR, move |events: DebounceEventResult| match events {
        Ok(DebouncedEventBatch::Events(events)) if events.iter().all(|e| e.path.file_name() != path.file_name()) => {}
        Ok(_) => changed(read(&path)),
        Err(e) => log::warn!("watching the settings file: {e}"),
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
        let folder = std::env::temp_dir().join(format!("ilao-test-settings-watch-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let path = folder.join(FILE_NAME);
        let (sender, received) = mpsc::channel();
        let _watcher = watch(path.clone(), move |input| {
            let _ = sender.send(input);
        })
        .unwrap();

        fs::write(folder.join("frecency.json"), "{}").unwrap();
        assert!(received.recv_timeout(Duration::from_millis(500)).is_err(), "another file isn't reported");
        save(&path, r#"{ "theme": "dark" }"#).unwrap();

        let input = received.recv_timeout(Duration::from_secs(1)).expect("reported within a second");
        assert_eq!(input, Input::SettingsFile(Some(r#"{ "theme": "dark" }"#.into())));
        let _ = fs::remove_dir_all(&folder);
    }
}
