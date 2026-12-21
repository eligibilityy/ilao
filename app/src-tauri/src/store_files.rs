use std::{
    fs, io,
    path::{Path, PathBuf},
    time::Duration,
};

use ilao_core::{CATALOGUE_URL, FileHashes, Input, PackedFile};
use ilao_plugin_host::{
    HttpRequest, Network, Web,
    packages::{download_file, download_plugin},
};
use tauri::{AppHandle, Manager};

use crate::{Shell, dispatch_on_main_thread, reload_on_main_thread, settings_file};

const FOLDER_NAME: &str = "store";
const DOWNLOADED: &str = "downloaded";
const ICONS: &str = "icons";

/// A Plugin that was just stopped may still be writing its storage.
const LAST_WRITES: Duration = Duration::from_millis(300);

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

fn base() -> &'static str {
    CATALOGUE_URL.rsplit_once('/').map_or(CATALOGUE_URL, |(base, _)| base)
}

fn downloaded(app_data: &Path, id: &str) -> PathBuf {
    app_data.join(FOLDER_NAME).join(DOWNLOADED).join(id)
}

pub fn download(app: &AppHandle, id: String, files: Vec<PackedFile>) {
    let app = app.clone();
    std::thread::spawn(move || {
        let folder = downloaded(&app.state::<Shell>().app_data, &id);
        let arrived = download_plugin(&Web::default(), base(), &files, &folder)
            .inspect_err(|e| log::warn!("could not download the Plugin {id}: {e}"))
            .is_ok();
        dispatch_on_main_thread(&app, Input::PluginDownloaded { id, arrived });
    });
}

pub fn place(app: &AppHandle, id: String, replacing: Option<FileHashes>) {
    let app = app.clone();
    std::thread::spawn(move || {
        let shell = app.state::<Shell>();
        let folder = downloaded(&shell.app_data, &id);
        let mut reloader = shell.reloader.lock().unwrap();
        let may_run = |manifest: &_| shell.launcher.lock().unwrap().may_run(manifest);
        match reloader.place(&id, &folder, replacing.as_ref(), may_run) {
            Ok(reloads) => reload_on_main_thread(&app, reloads),
            Err(why) => dispatch_on_main_thread(&app, Input::PluginNotPlaced { id, why }),
        }
    });
}

pub fn delete(app: &AppHandle, id: String, and_data: bool) {
    let app = app.clone();
    std::thread::spawn(move || {
        let shell = app.state::<Shell>();
        let mut reloader = shell.reloader.lock().unwrap();
        std::thread::sleep(LAST_WRITES);
        if let Err(left) = reloader.delete(&id, and_data) {
            dispatch_on_main_thread(&app, Input::NotDeleted { path: left.display().to_string() });
        }
    });
}

pub fn fetch_icons(app: &AppHandle, files: Vec<PackedFile>) {
    let app = app.clone();
    std::thread::spawn(move || {
        let folder = app.state::<Shell>().app_data.join(FOLDER_NAME).join(ICONS);
        let web = Web::default();
        let ready = files.iter().filter_map(|file| {
            let extension = Path::new(&file.path).extension()?.to_str()?;
            let path = folder.join(format!("{}.{extension}", file.sha256));
            if !path.exists() {
                let kept = download_file(&web, base(), file).and_then(|bytes| {
                    fs::create_dir_all(&folder).and_then(|()| fs::write(&path, bytes)).map_err(|e| e.to_string())
                });
                kept.inspect_err(|e| log::warn!("could not fetch an icon for the Store: {e}")).ok()?;
            }
            Some((file.sha256.clone(), path.display().to_string()))
        });
        dispatch_on_main_thread(&app, Input::StoreIcons(ready.collect()));
    });
}
