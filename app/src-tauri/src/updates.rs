use std::{sync::Mutex, time::Duration};

use ilao_core::{Input, UpdateState};
use tauri::{AppHandle, Manager};
use tauri_plugin_updater::{Result, Update, UpdaterExt};

use crate::dispatch_on_main_thread;

const FIRST_CHECK: Duration = Duration::from_secs(30);
const ASK_EVERY: Duration = Duration::from_secs(60 * 60);
const CHECK_TIMEOUT: Duration = Duration::from_secs(30);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(30 * 60);

struct Found(Mutex<Option<Update>>);

pub fn check_now_and_then(app: &AppHandle) {
    app.manage(Found(Mutex::new(None)));
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(FIRST_CHECK);
        loop {
            dispatch_on_main_thread(&app, Input::UpdateCheckDue);
            std::thread::sleep(ASK_EVERY);
        }
    });
}

pub fn check(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let state = match newer(&app).await {
            Ok(Some(update)) => {
                let version = update.version.clone();
                *app.state::<Found>().0.lock().unwrap() = Some(update);
                UpdateState::Available(version)
            }
            Ok(None) => UpdateState::UpToDate,
            Err(e) => {
                log::warn!("could not check for updates: {e}");
                UpdateState::CheckFailed
            }
        };
        dispatch_on_main_thread(&app, Input::UpdateState(state));
    });
}

async fn newer(app: &AppHandle) -> Result<Option<Update>> {
    let mut found = app.updater_builder().timeout(CHECK_TIMEOUT).build()?.check().await?;
    if let Some(update) = &mut found {
        update.timeout = Some(DOWNLOAD_TIMEOUT);
    }
    Ok(found)
}

pub fn install(app: &AppHandle) {
    let Some(update) = app.state::<Found>().0.lock().unwrap().clone() else { return };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(e) = update.download_and_install(|_, _| {}, || {}).await {
            log::warn!("could not install ilao {}: {e}", update.version);
            dispatch_on_main_thread(&app, Input::UpdateState(UpdateState::InstallFailed(update.version)));
        }
    });
}
