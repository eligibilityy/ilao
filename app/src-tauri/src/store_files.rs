use std::{fs, io, path::Path};

use ilao_core::{CATALOGUE_URL, Input};
use ilao_plugin_host::{HttpRequest, Network, Web};
use tauri::AppHandle;

use crate::{dispatch_on_main_thread, settings_file};

const FOLDER_NAME: &str = "store";
pub const CATALOGUE: &str = "catalogue.json";
pub const INSTALLED: &str = "installed.json";

pub fn read(app_data: &Path) -> Input {
    let file = |name: &str| fs::read_to_string(app_data.join(FOLDER_NAME).join(name)).ok();
    Input::StoreFiles { installed: file(INSTALLED), catalogue: file(CATALOGUE) }
}

pub fn save(app_data: &Path, name: &str, text: &str) {
    if let Err(e) = try_save(&app_data.join(FOLDER_NAME), name, text) {
        log::warn!("could not save the Store's {name}: {e}");
    }
}

fn try_save(folder: &Path, name: &str, text: &str) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    settings_file::save(&folder.join(name), text)
}

pub fn fetch(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let text = match Web::default().send(&HttpRequest::get(CATALOGUE_URL)) {
            Ok(response) if response.status == 200 => Some(response.body),
            Ok(response) => {
                log::warn!("could not fetch the Store: {}", response.status);
                None
            }
            Err(e) => {
                log::warn!("could not fetch the Store: {e}");
                None
            }
        };
        dispatch_on_main_thread(&app, Input::CatalogueFetched(text));
    });
}
