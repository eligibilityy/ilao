use std::{
    fs, io,
    path::{Path, PathBuf},
    time::Duration,
};

use notify_debouncer_mini::{
    DebounceEventResult, Debouncer, new_debouncer,
    notify::{RecommendedWatcher, RecursiveMode},
};
use spotlight_core::protocol;

// The dev command writes a Plugin's manifest and bundle one after the other.
const QUIET_FOR: Duration = Duration::from_millis(100);

/// Makes the folder if it's missing, with the published Manifest schema in it.
pub fn set_up(folder: &Path) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    let schema = folder.join(protocol::MANIFEST_SCHEMA_FILE_NAME);
    if fs::read_to_string(&schema).ok().as_deref() != Some(protocol::MANIFEST_SCHEMA) {
        fs::write(schema, protocol::MANIFEST_SCHEMA)?;
    }
    Ok(())
}

/// Calls `changed` after files anywhere in the plugins folder are saved.
pub fn watch(
    folder: PathBuf,
    mut changed: impl FnMut() + Send + 'static,
) -> notify_debouncer_mini::notify::Result<Debouncer<RecommendedWatcher>> {
    let mut debouncer = new_debouncer(QUIET_FOR, move |events: DebounceEventResult| match events {
        Ok(_) => changed(),
        Err(e) => eprintln!("watching the plugins folder: {e}"),
    })?;
    debouncer.watcher().watch(&folder, RecursiveMode::Recursive)?;
    Ok(debouncer)
}

#[cfg(test)]
mod tests {
    use std::{fs, sync::mpsc};

    use super::*;

    #[test]
    fn saving_a_bundle_in_a_plugin_folder_is_reported_within_a_second() {
        let folder = std::env::temp_dir().join(format!("spotlight-test-plugins-watch-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(folder.join("greeter")).unwrap();
        let (sender, received) = mpsc::channel();
        let _watcher = watch(folder.clone(), move || {
            let _ = sender.send(());
        })
        .unwrap();

        fs::write(folder.join("greeter").join("index.js"), "export default {};").unwrap();

        received.recv_timeout(Duration::from_secs(1)).expect("reported within a second");
        let _ = fs::remove_dir_all(&folder);
    }
}
