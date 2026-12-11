use std::{fs, path::Path};

use crate::{frecency_file, settings_file};

const FILE_NAME: &str = "setup";
const STARTED: &str = "started";
const DONE: &str = "done";

/// Whether to show the setup: at the first start, and again until it is finished or skipped.
pub fn needed(app_data: &Path) -> bool {
    match fs::read_to_string(app_data.join(FILE_NAME)) {
        Ok(progress) => progress == STARTED,
        Err(_) => {
            let used_before = [settings_file::FILE_NAME, frecency_file::FILE_NAME];
            !used_before.iter().any(|name| app_data.join(name).exists())
        }
    }
}

pub fn started(app_data: &Path) {
    write(app_data, STARTED);
}

pub fn done(app_data: &Path) {
    write(app_data, DONE);
}

fn write(app_data: &Path, progress: &str) {
    if let Err(e) = fs::create_dir_all(app_data).and_then(|()| fs::write(app_data.join(FILE_NAME), progress)) {
        log::warn!("could not save how far the setup is: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(test: &str) -> std::path::PathBuf {
        let folder = std::env::temp_dir().join(format!("ilao-test-setup-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn it_is_needed_until_it_is_done_even_after_settings_were_saved() {
        let app_data = folder("new");
        assert!(needed(&app_data));

        started(&app_data);
        fs::write(app_data.join("settings.json"), "{}").unwrap();
        assert!(needed(&app_data), "ilao was closed halfway");

        done(&app_data);
        assert!(!needed(&app_data));
    }

    #[test]
    fn someone_who_already_uses_ilao_isnt_shown_it() {
        for file in ["settings.json", "frecency.json"] {
            let app_data = folder(file);
            fs::create_dir_all(&app_data).unwrap();
            fs::write(app_data.join(file), "{}").unwrap();
            assert!(!needed(&app_data), "{file}");
        }
    }
}
