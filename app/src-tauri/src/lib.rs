mod busy_file;
mod delivery;
mod frecency_file;
mod image_files;
mod log_file;
mod passwords_file;
mod plugins_folder;
mod settings_file;
mod setup_file;
mod store_files;
mod themes_folder;
mod updates;
mod webview;

use std::{
    collections::BTreeMap,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};

use ilao_core::{
    AppFolder, Appearance, Backdrop, ClipboardContent, Effect, Frame, Hud, Input, Launcher, Reload, ScreenModel,
    Timestamp, UpdateState,
};
use ilao_plugin_host::{Folders, Loaded, Reloader, load_plugins, typescript::Deliver};
use ilao_windows::{
    appearance,
    apps::{self, IconLoader, WindowsAppCatalog},
    clipboard, clipboard_watcher, color_picker,
    desktop::{self, WindowsDesktop},
    dialog, files, focus,
    keys::{BesidesAlt, held_besides_alt},
    notify, paste,
    placement::{Area, Down, Monitor, Shape, on_display_change, primary_monitor},
    power, selected_text,
    startup::StartAtLogin,
    system, volume,
    window::{
        animations_on, disable_alt_menu, draw_no_frame, place, set_cloaked, show_on_top_without_focus, show_only,
    },
};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, State, WebviewWindow, WindowEvent,
    http::{Response, StatusCode, header},
    menu::{CheckMenuItem, Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    window::{Effect as WindowEffect, EffectsBuilder},
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

const PARKED: PhysicalPosition<i32> = PhysicalPosition { x: -32000, y: -32000 };

const HUD_ABOVE_TASKBAR: i32 = 64;

const ICON_PIXELS: i32 = 48;

const PLUGINS_FOLDER: &str = "plugins";
const PLUGIN_DATA_FOLDER: &str = "plugin-data";
const PLUGIN_CACHE_FOLDER: &str = "plugin-cache";

struct Shell {
    launcher: Mutex<Launcher>,
    frecency_saver: frecency_file::Saver,
    shape: Mutex<Shape>,
    monitor: Mutex<Option<Monitor>>,
    shown: AtomicBool,
    resizes: AtomicU32,
    previous_app: Arc<Mutex<Option<isize>>>,
    lending_focus: AtomicU32,
    painted: AtomicBool,
    suspended: AtomicBool,
    own_corners: Mutex<Option<bool>>,
    hud_painted: AtomicBool,
    latest_hud: AtomicU32,
    hotkey: Mutex<Option<Shortcut>>,
    command_hotkeys: Mutex<BTreeMap<String, Shortcut>>,
    settings_file: PathBuf,
    app_data: PathBuf,
    needs_setup: bool,
    themes_folder: PathBuf,
    plugins_folder: PathBuf,
    reloader: Arc<Mutex<Reloader>>,
}

fn main_window(app: &AppHandle) -> WebviewWindow {
    app.get_webview_window("main").expect("main window exists")
}

fn hud_window(app: &AppHandle) -> WebviewWindow {
    app.get_webview_window("hud").expect("HUD window exists")
}

fn hwnd_of(w: &WebviewWindow) -> isize {
    w.hwnd().map(|h| h.0 as isize).unwrap_or(0)
}

fn dispatch(app: &AppHandle, input: Input) {
    update(app, |launcher| launcher.handle(input, now()));
}

fn dispatch_on_main_thread(app: &AppHandle, input: Input) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || dispatch(&handle, input));
}

fn update(app: &AppHandle, change: impl FnOnce(&mut Launcher) -> Vec<Effect>) {
    let Some(shell) = app.try_state::<Shell>() else { return };
    let (effects, screen) = {
        let mut launcher = shell.launcher.lock().unwrap();
        let effects = change(&mut launcher);
        (effects, launcher.screen())
    };
    let _ = app.emit("screen", &screen);
    fit_to_screen(app, &screen);
    for effect in effects {
        apply(app, effect);
    }
}

fn tell_failed(app: &AppHandle, target: String) -> impl FnOnce() + Send + 'static {
    let app = app.clone();
    move || dispatch_on_main_thread(&app, Input::OpenFailed { target })
}

fn deliver_on_main_thread(app: &AppHandle) -> Deliver {
    let app = app.clone();
    delivery::queued(move |input| dispatch_on_main_thread(&app, input))
}

fn apply(app: &AppHandle, effect: Effect) {
    let w = main_window(app);
    let ours = hwnd_of(&w);
    let shell = app.state::<Shell>();
    match effect {
        Effect::Show => {
            *shell.previous_app.lock().unwrap() = focus::foreground_other_than(ours);
            if shell.suspended.swap(false, Ordering::AcqRel) {
                resume_then(app, move_home);
            } else {
                move_home(app);
            }
        }
        Effect::ReadSelectedText { id } => read_selected_text(app, ours, id),
        Effect::Suspend => {
            let _ = app.emit("prepare-suspend", ());
        }
        Effect::Hide { give_focus_back: back } => {
            shell.shown.store(false, Ordering::Release);
            settle(app, ours);
            if back {
                give_focus_back(&shell, ours);
            }
        }
        Effect::LaunchApp { id } => apps::launch(id.clone(), tell_failed(app, id)),
        Effect::LaunchAppAsAdministrator { id } => apps::launch_as_administrator(id.clone(), tell_failed(app, id)),
        Effect::ShowInExplorer { path } => apps::show_in_explorer(path.clone(), tell_failed(app, path)),
        Effect::Open { target } => apps::open(target.clone(), tell_failed(app, target)),
        Effect::OpenWith { path } => files::open_with(path.clone(), tell_failed(app, path)),
        Effect::Paste { text } => paste::paste(ours, ClipboardContent::Text { text }),
        Effect::PasteContent { content } => paste::paste(ours, content),
        Effect::CopyContent { content } => {
            std::thread::spawn(move || {
                if let Err(e) = clipboard::copy_content(ours, &content) {
                    log::warn!("could not copy to the clipboard: {e}");
                }
            });
        }
        Effect::System { action } => system::run(action),
        Effect::SetVolume { level } => volume::set(level),
        Effect::SaveFrecency(frecency) => shell.frecency_saver.save(frecency),
        Effect::CopyToClipboard { text } => {
            if let Err(e) = clipboard::copy_text(ours, &text) {
                log::warn!("could not copy to the clipboard: {e}");
            }
        }
        Effect::StartTimer { timer, after } => {
            let app = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(after);
                dispatch_on_main_thread(&app, Input::TimerFired(timer));
            });
        }
        Effect::Notify { title, message } => notify::warn(ours, &title, &message),
        Effect::Remind { title, message } => notify::remind(ours, &title, &message),
        Effect::ChooseFiles { field, multiple, folders } => {
            let app = app.clone();
            let _ = app.clone().run_on_main_thread(move || {
                let paths = dialog::choose_files(ours, multiple, folders);
                dispatch(&app, Input::FilesChosen { field, paths });
            });
        }
        Effect::SetWindowLook { backdrop, appearance } => set_window_look(&w, backdrop, appearance),
        Effect::RegisterHotkey { hotkey } => {
            let app = app.clone();
            let _ = app.clone().run_on_main_thread(move || {
                let input = match register_hotkey(&app, &hotkey) {
                    Ok(()) => Input::HotkeyRegistered(hotkey),
                    Err(e) => {
                        log::warn!("could not register {hotkey}: {e}");
                        Input::HotkeyUnavailable(hotkey)
                    }
                };
                dispatch(&app, input);
            });
        }
        Effect::RegisterCommandHotkey { hotkey } => {
            let app = app.clone();
            let _ = app.clone().run_on_main_thread(move || {
                let input = match register_command_hotkey(&app, &hotkey) {
                    Ok(()) => Input::CommandHotkeyRegistered(hotkey),
                    Err(e) => {
                        log::warn!("could not register {hotkey}: {e}");
                        Input::CommandHotkeyUnavailable(hotkey)
                    }
                };
                dispatch(&app, input);
            });
        }
        Effect::UnregisterCommandHotkey { hotkey } => {
            let app = app.clone();
            let _ = app.clone().run_on_main_thread(move || {
                let held = app.state::<Shell>().command_hotkeys.lock().unwrap().remove(&hotkey);
                if let Some(shortcut) = held
                    && let Err(e) = app.global_shortcut().unregister(shortcut)
                {
                    log::warn!("could not let go of {hotkey}: {e}");
                }
            });
        }
        Effect::SetStartAtLogin { on } => {
            let app = app.clone();
            let _ = app.clone().run_on_main_thread(move || {
                if INSTALLED {
                    if on {
                        turn_on_start_at_login();
                    } else {
                        start_at_login().turn_off();
                    }
                }
                login_changed(&app);
            });
        }
        Effect::SaveSettings { text } => {
            if let Err(e) = settings_file::save(&shell.settings_file, &text) {
                log::warn!("could not save {}: {e}", shell.settings_file.display());
            }
        }
        Effect::SavePassword { plugin, setting, password } => {
            let path = shell.app_data.join(passwords_file::FILE_NAME);
            if let Err(e) = passwords_file::save(&path, &plugin, &setting, password.as_ref()) {
                log::warn!("could not save {}: {e}", path.display());
            }
        }
        Effect::OpenFolder { folder } => {
            let (path, set_up) = match folder {
                AppFolder::Themes => (&shell.themes_folder, themes_folder::set_up as fn(&std::path::Path) -> _),
                AppFolder::Plugins => (&shell.plugins_folder, plugins_folder::set_up as fn(&std::path::Path) -> _),
            };
            match set_up(path) {
                Ok(()) => apps::open(path.display().to_string(), || {}),
                Err(e) => log::warn!("could not set up {}: {e}", path.display()),
            }
        }
        Effect::OpenSettingsFile => {
            let path = &shell.settings_file;
            let starter = format!("{{ \"$schema\": \"./{}\" }}\n", ilao_core::settings::SCHEMA_FILE_NAME);
            match if path.exists() { Ok(()) } else { settings_file::save(path, &starter) } {
                Ok(()) => apps::open(path.display().to_string(), || {}),
                Err(e) => log::warn!("could not write {}: {e}", path.display()),
            }
        }
        Effect::CheckForUpdates => updates::check(app),
        Effect::InstallUpdate => updates::install(app),
        Effect::Hud { message, kind } => {
            let id = shell.latest_hud.fetch_add(1, Ordering::AcqRel) + 1;
            let theme = shell.launcher.lock().unwrap().theme().clone();
            let _ = app.emit_to("hud", "hud", Hud { id, message, kind, theme });
            if let Some(at) = hud_position(app) {
                show_on_top_without_focus(hwnd_of(&hud_window(app)), at.x, at.y);
            }
        }
        Effect::Window { window, change } => desktop::change_window(window, change),
        Effect::EndProcess { process } => desktop::end_process(process),
        Effect::SetDarkMode { dark } => {
            std::thread::spawn(move || desktop::set_dark_mode(dark));
        }
        Effect::PickColor => {
            let app = app.clone();
            color_picker::pick(move |color| dispatch_on_main_thread(&app, Input::ColorPicked(color)));
        }
        Effect::FetchCatalogue => store_files::fetch(app),
        Effect::SaveCatalogue { text } => store_files::save(&shell.app_data, store_files::CATALOGUE, &text),
        Effect::SaveInstalled { text } => store_files::save(&shell.app_data, store_files::INSTALLED, &text),
        Effect::SaveTheme { file, text } => {
            let path = shell.themes_folder.join(&file);
            if let Err(e) = settings_file::save(&path, &text) {
                log::warn!("could not save {}: {e}", path.display());
                let on_disk = std::fs::read_to_string(&path).ok();
                dispatch_on_main_thread(app, Input::ThemeNotSaved { file, on_disk });
            }
        }
        Effect::DeleteTheme { file } => {
            let path = shell.themes_folder.join(file);
            if let Err(e) = std::fs::remove_file(&path) {
                log::warn!("could not delete {}: {e}", path.display());
                if path.exists() {
                    dispatch_on_main_thread(app, Input::NotDeleted { path: path.display().to_string() });
                }
            }
        }
        Effect::DownloadPlugin { id, files } => store_files::download(app, id, files),
        Effect::PlacePlugin { id, replacing } => store_files::place(app, id, replacing),
        Effect::DeletePlugin { id, and_data } => store_files::delete(app, id, and_data),
        Effect::FetchStoreIcons { files } => store_files::fetch_icons(app, files),
        Effect::SetupFinished => setup_file::done(&shell.app_data),
        Effect::Quit => {
            give_focus_back(&shell, ours);
            app.exit(0);
        }
    }
}

fn shortcut_of(hotkey: &str) -> Result<Shortcut, String> {
    let named: Vec<&str> = hotkey.split('+').map(|part| if part == "Win" { "Super" } else { part }).collect();
    named.join("+").parse().map_err(|e| format!("{e}"))
}

fn register_command_hotkey(app: &AppHandle, hotkey: &str) -> Result<(), String> {
    let shortcut = shortcut_of(hotkey)?;
    let shell = app.state::<Shell>();
    let mut held = shell.command_hotkeys.lock().unwrap();
    if held.get(hotkey) == Some(&shortcut) {
        return Ok(());
    }
    app.global_shortcut().register(shortcut).map_err(|e| e.to_string())?;
    held.insert(hotkey.into(), shortcut);
    Ok(())
}

fn hotkey_pressed(app: &AppHandle, shortcut: &Shortcut) {
    let shell = app.state::<Shell>();
    if *shell.hotkey.lock().unwrap() == Some(*shortcut) {
        return dispatch(app, Input::Hotkey);
    }
    let held = shell.command_hotkeys.lock().unwrap();
    let Some(hotkey) = held.iter().find(|(_, s)| *s == shortcut).map(|(h, _)| h.clone()) else { return };
    drop(held);
    if let Some(window) = focus::foreground_other_than(hwnd_of(&main_window(app))) {
        *shell.previous_app.lock().unwrap() = Some(window);
    }
    dispatch(app, Input::CommandHotkeyPressed(hotkey));
}

fn register_hotkey(app: &AppHandle, hotkey: &str) -> Result<(), String> {
    let shortcut = shortcut_of(hotkey)?;
    let shell = app.state::<Shell>();
    let mut current = shell.hotkey.lock().unwrap();
    if *current == Some(shortcut) {
        return Ok(());
    }
    app.global_shortcut().register(shortcut).map_err(|e| e.to_string())?;
    if let Some(old) = current.replace(shortcut)
        && let Err(e) = app.global_shortcut().unregister(old)
    {
        log::warn!("could not let go of the old hotkey: {e}");
    }
    Ok(())
}

fn set_window_look(w: &WebviewWindow, backdrop: Backdrop, appearance: Appearance) {
    let dark = appearance == Appearance::Dark;
    let _ = w.set_theme(Some(if dark { tauri::Theme::Dark } else { tauri::Theme::Light }));
    let effect = match backdrop {
        Backdrop::Mica if dark => Some(WindowEffect::MicaDark),
        Backdrop::Mica => Some(WindowEffect::MicaLight),
        Backdrop::Acrylic => Some(WindowEffect::Acrylic),
        Backdrop::Solid => None,
    };
    let _ = w.set_effects(effect.map(|effect| EffectsBuilder::new().effect(effect).build()));
    let own = backdrop == Backdrop::Solid;
    let shell = w.state::<Shell>();
    if shell.own_corners.lock().unwrap().replace(own) != Some(own) {
        let _ = w.set_shadow(!own);
        settle(w.app_handle(), hwnd_of(w));
    }
    ilao_windows::window::set_own_corners(hwnd_of(w), own);
}

type FolderWatcher = notify_debouncer_mini::Debouncer<notify_debouncer_mini::notify::RecommendedWatcher>;

struct ThemesWatcher(#[allow(dead_code)] Option<FolderWatcher>);

struct PluginsWatcher(#[allow(dead_code)] Option<FolderWatcher>);

struct SettingsWatcher(#[allow(dead_code)] Option<FolderWatcher>);

const LAUNCHER: Shape = Shape { width: 750.0, height: 475.0, down: Down::AFifth };
const CONFIRMATION: Shape = Shape { width: 380.0, height: 168.0, down: Down::AFifth };
const SETTINGS: Shape = Shape { width: 920.0, height: 620.0, down: Down::Half };

fn fit_to_screen(app: &AppHandle, screen: &ScreenModel) {
    let shape = match (screen.only_confirmation, screen.wide) {
        (true, _) => CONFIRMATION,
        (false, true) => SETTINGS,
        (false, false) => LAUNCHER,
    };
    let shell = app.state::<Shell>();
    if std::mem::replace(&mut *shell.shape.lock().unwrap(), shape) == shape {
        return;
    }
    let shown = shell.shown.load(Ordering::Acquire);
    if shown && !screen.visible {
        return;
    }
    let w = main_window(app);
    let ours = hwnd_of(&w);
    let from = w.outer_position().ok().zip(w.outer_size().ok());
    let animated = shown && !screen.only_confirmation && animations_on();
    let (true, Some((from, from_size)), Some(Placed { monitor, window, launcher: to })) = (animated, from, placed(app))
    else {
        return settle(app, ours);
    };
    let resize = shell.resizes.fetch_add(1, Ordering::AcqRel) + 1;
    let app = app.clone();
    if draws_own_corners(&shell) {
        show_only(ours, None);
        let _ = app.emit("frame", frame_in(monitor, window, to, FRAME_TIME));
        std::thread::spawn(move || {
            std::thread::sleep(FRAME_TIME + FRAME_SLACK);
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || {
                if handle.state::<Shell>().resizes.load(Ordering::Acquire) == resize {
                    settle(&handle, ours);
                }
            });
        });
        return;
    }
    std::thread::spawn(move || {
        let start = std::time::Instant::now();
        let cancelled = || app.state::<Shell>().resizes.load(Ordering::Acquire) != resize;
        while !cancelled() {
            let t = (start.elapsed().as_secs_f64() / RESIZE_TIME.as_secs_f64()).min(1.0);
            let eased = 1.0 - (1.0 - t).powi(3);
            let step = |a: i32, b: i32| a + ((b - a) as f64 * eased).round() as i32;
            place(
                ours,
                step(from.x, to.x),
                step(from.y, to.y),
                step(from_size.width as i32, to.width),
                step(from_size.height as i32, to.height),
            );
            if cancelled() {
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || settle(&handle, ours));
                return;
            }
            if t >= 1.0 {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(8));
        }
    });
}

struct Placed {
    monitor: Monitor,
    window: Area,
    launcher: Area,
}

fn placed(app: &AppHandle) -> Option<Placed> {
    let shell = app.state::<Shell>();
    let shape = *shell.shape.lock().unwrap();
    let mut known = shell.monitor.lock().unwrap();
    *known = primary_monitor().or(*known);
    let monitor = (*known)?;
    let launcher = monitor.place(shape);
    let window = match draws_own_corners(&shell) {
        true => monitor.room_for(&[LAUNCHER, CONFIRMATION, SETTINGS]),
        false => launcher,
    };
    Some(Placed { monitor, window, launcher })
}

fn draws_own_corners(shell: &Shell) -> bool {
    *shell.own_corners.lock().unwrap() == Some(true)
}

fn frame_in(monitor: Monitor, window: Area, launcher: Area, time: Duration) -> Frame {
    let part = launcher.within(window);
    let css = |device: i32| f64::from(device) / monitor.scale;
    Frame {
        x: css(part.x),
        y: css(part.y),
        width: css(part.width),
        height: css(part.height),
        time: time.as_millis() as u32,
    }
}

fn settle(app: &AppHandle, ours: isize) {
    let shell = app.state::<Shell>();
    shell.resizes.fetch_add(1, Ordering::AcqRel);
    let Some(Placed { monitor, window, launcher }) = placed(app) else { return };
    let (x, y) = if shell.shown.load(Ordering::Acquire) { (window.x, window.y) } else { (PARKED.x, PARKED.y) };
    place(ours, x, y, window.width, window.height);
    let own = draws_own_corners(&shell);
    show_only(ours, own.then(|| launcher.within(window)));
    let _ = app.emit("frame", own.then(|| frame_in(monitor, window, launcher, Duration::ZERO)));
}

const RESIZE_TIME: Duration = Duration::from_millis(180);
const FRAME_TIME: Duration = Duration::from_millis(260);
const FRAME_SLACK: Duration = Duration::from_millis(200);

fn move_home(app: &AppHandle) {
    let w = main_window(app);
    app.state::<Shell>().shown.store(true, Ordering::Release);
    settle(app, hwnd_of(&w));
    let _ = w.set_focus();
    focus::take_focus(hwnd_of(&w));
    let _ = app.emit("focus-search", ());
}

fn prewarm_after_wake(app: &AppHandle) {
    let shell = app.state::<Shell>();
    if !shell.suspended.swap(false, Ordering::AcqRel) {
        return;
    }
    resume_then(app, |app| {
        let _ = app.emit("prepare-suspend", ());
    });
}

fn resume_then(app: &AppHandle, then: impl FnOnce(&AppHandle) + Send + 'static) {
    let resumed = app.clone();
    let queued = main_window(app).with_webview(move |page| {
        if let Err(e) = webview::resume(&page.controller()) {
            log::warn!("could not resume the page: {e}");
        }
        then(&resumed);
    });
    if let Err(e) = queued {
        log::warn!("could not reach the page to resume it: {e}");
    }
}

fn read_selected_text(app: &AppHandle, ours: isize, id: u32) {
    let shell = app.state::<Shell>();
    let behind = shell.shown.load(Ordering::Acquire).then(|| *shell.previous_app.lock().unwrap());
    if behind.is_some() {
        shell.lending_focus.fetch_add(1, Ordering::AcqRel);
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let text = match behind {
            Some(previous_app) => {
                let still_shown = || app.state::<Shell>().shown.load(Ordering::Acquire);
                selected_text::read_behind(ours, previous_app, still_shown)
            }
            None => selected_text::read(ours),
        };
        let _ = app.clone().run_on_main_thread(move || {
            if behind.is_some() {
                let shell = app.state::<Shell>();
                shell.lending_focus.fetch_sub(1, Ordering::AcqRel);
                if !shell.shown.load(Ordering::Acquire) {
                    give_focus_back(&shell, ours);
                } else if focus::foreground() != ours {
                    dispatch(&app, Input::FocusLost);
                } else {
                    let _ = main_window(&app).set_focus();
                }
            }
            dispatch(&app, Input::SelectedTextRead { id, text });
        });
    });
}

fn give_focus_back(shell: &Shell, ours: isize) {
    if focus::foreground() == ours {
        focus::give_focus_away(ours, *shell.previous_app.lock().unwrap());
    }
}

#[tauri::command]
fn screen(app: AppHandle) -> Option<ScreenModel> {
    let shell = app.try_state::<Shell>()?;
    Some(shell.launcher.lock().unwrap().screen())
}

#[tauri::command]
fn frame(app: AppHandle) -> Option<Frame> {
    let shell = app.try_state::<Shell>()?;
    let Placed { monitor, window, launcher } = placed(&app)?;
    draws_own_corners(&shell).then(|| frame_in(monitor, window, launcher, Duration::ZERO))
}

#[tauri::command]
fn page_failed(problem: String) {
    log::error!("the page failed: {problem}");
}

#[tauri::command]
fn painted(shell: tauri::State<Shell>) {
    shell.painted.store(true, Ordering::Release);
}

#[tauri::command]
fn ready_to_suspend(app: AppHandle) {
    let shell = app.state::<Shell>();
    {
        let launcher = shell.launcher.lock().unwrap();
        if launcher.screen().visible || shell.suspended.swap(true, Ordering::AcqRel) {
            return;
        }
    }
    let _ = main_window(&app).with_webview(|page| {
        if let Err(e) = webview::suspend(&page.controller()) {
            log::warn!("could not suspend the page: {e}");
        }
    });
}

#[tauri::command]
fn hud_painted(shell: tauri::State<Shell>) {
    shell.hud_painted.store(true, Ordering::Release);
}

#[tauri::command]
fn hud_done(app: AppHandle, id: u32) {
    if app.state::<Shell>().latest_hud.load(Ordering::Acquire) == id {
        show_on_top_without_focus(hwnd_of(&hud_window(&app)), PARKED.x, PARKED.y);
    }
}

fn hud_position(app: &AppHandle) -> Option<PhysicalPosition<i32>> {
    let size = hud_window(app).outer_size().ok()?;
    let area = *app.primary_monitor().ok()??.work_area();
    let x = area.position.x + (area.size.width as i32 - size.width as i32) / 2;
    let y = area.position.y + area.size.height as i32 - size.height as i32 - HUD_ABOVE_TASKBAR;
    Some(PhysicalPosition::new(x, y))
}

fn prewarm_hud(app: &AppHandle) {
    let hud = hud_window(app);
    let ours = hwnd_of(&hud);
    let _ = hud.set_ignore_cursor_events(true);
    set_cloaked(ours, true);
    let at = hud_position(app).unwrap_or(PhysicalPosition::new(0, 0));
    show_on_top_without_focus(ours, at.x, at.y);

    let app = app.clone();
    std::thread::spawn(move || {
        let started = Instant::now();
        while !app.state::<Shell>().hud_painted.load(Ordering::Acquire) && started.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(10));
        }
        std::thread::sleep(Duration::from_millis(50));
        let _ = app.run_on_main_thread(move || {
            show_on_top_without_focus(ours, PARKED.x, PARKED.y);
            set_cloaked(ours, false);
        });
    });
}

#[tauri::command]
fn input(app: AppHandle, input: Input) {
    dispatch(&app, input);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let context = tauri::generate_context!();
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        log_file::set_up(&PathBuf::from(local).join(&context.config().identifier));
    }
    let icons = IconLoader::new(ICON_PIXELS);
    let catalog = WindowsAppCatalog::new({
        let icons = icons.clone();
        move |apps| icons.warm(apps.iter().map(|a| a.id.clone()))
    });
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            dispatch(app, Input::LaunchedAgain);
        }))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        hotkey_pressed(app, shortcut);
                    }
                })
                .build(),
        )
        .plugin(tauri_plugin_updater::Builder::new().build())
        .register_asynchronous_uri_scheme_protocol("icon", move |_ctx, request, responder| {
            let id = request.uri().path().trim_start_matches('/');
            let id = percent_encoding::percent_decode_str(id).decode_utf8_lossy().into_owned();
            if id.starts_with(image_files::PREFIX) {
                std::thread::spawn(move || responder.respond(served(image_files::read(&id), "max-age=60")));
                return;
            }
            icons.load(
                id,
                Box::new(move |png| {
                    responder.respond(served(png.map(|png| ("image/png", png.to_vec())), "max-age=86400"));
                }),
            );
        })
        .invoke_handler(tauri::generate_handler![
            screen,
            input,
            painted,
            ready_to_suspend,
            hud_painted,
            hud_done,
            page_failed,
            frame
        ])
        .on_window_event(|window, event| {
            let lending = |shell: State<Shell>| shell.lending_focus.load(Ordering::Acquire) > 0;
            if let WindowEvent::Focused(false) = event
                && !window.try_state::<Shell>().is_some_and(lending)
            {
                dispatch(window.app_handle(), Input::FocusLost);
            }
        })
        .setup(|app| {
            let app_data = app.path().app_data_dir()?;
            let plugins_folder = app_data.join(PLUGINS_FOLDER);
            if let Err(e) = plugins_folder::set_up(&plugins_folder) {
                log::warn!("could not set up {}: {e}", plugins_folder.display());
            }
            let folders = Folders {
                plugins: Some(plugins_folder.clone()),
                data: Some(app_data.join(PLUGIN_DATA_FOLDER)),
                cache: Some(app.path().app_cache_dir()?.join(PLUGIN_CACHE_FOLDER)),
            };
            let previous_app = Arc::new(Mutex::new(None));
            let ours = vec![hwnd_of(&main_window(app.handle())), hwnd_of(&hud_window(app.handle()))];
            let Loaded { plugins, installed, problems, reloader } = load_plugins(
                Box::new(catalog),
                Box::new(files::PcFiles::default()),
                Arc::new(WindowsDesktop::new(ours, previous_app.clone())),
                Arc::new(ilao_plugin_host::Web::default()),
                &folders,
                deliver_on_main_thread(app.handle()),
            );
            let reloader = Arc::new(Mutex::new(reloader));
            let needs_setup = setup_file::needed(&app_data);
            let (frecency, frecency_saver) = frecency_file::open(app_data.join(frecency_file::FILE_NAME));
            app.manage(Shell {
                launcher: Mutex::new(Launcher::with_installed(plugins, installed, frecency)),
                frecency_saver,
                shape: Mutex::new(LAUNCHER),
                monitor: Mutex::new(None),
                shown: AtomicBool::new(false),
                resizes: AtomicU32::new(0),
                previous_app,
                lending_focus: AtomicU32::new(0),
                painted: AtomicBool::new(false),
                suspended: AtomicBool::new(false),
                own_corners: Mutex::new(None),
                hud_painted: AtomicBool::new(false),
                latest_hud: AtomicU32::new(0),
                hotkey: Mutex::new(None),
                command_hotkeys: Mutex::new(BTreeMap::new()),
                settings_file: app_data.join(settings_file::FILE_NAME),
                app_data: app_data.clone(),
                needs_setup,
                themes_folder: app_data.join(themes_folder::FOLDER_NAME),
                plugins_folder,
                reloader: reloader.clone(),
            });
            let watcher_app = app.handle().clone();
            clipboard_watcher::watch(move |copied, from| {
                dispatch_on_main_thread(&watcher_app, Input::ClipboardChanged { copied, from, excluded: false });
            });
            let woken = app.handle().clone();
            power::on_wake(move || {
                let app = woken.clone();
                let _ = woken.run_on_main_thread(move || prewarm_after_wake(&app));
            });
            let w = main_window(app.handle());
            for problem in problems {
                log::warn!("a Plugin wasn't loaded: {problem}");
                notify::warn(hwnd_of(&w), "A Plugin wasn't loaded", &problem);
            }
            disable_alt_menu(hwnd_of(&w));
            draw_no_frame(hwnd_of(&w));
            let handle = app.handle().clone();
            w.with_webview(move |page| {
                let pressed = move || {
                    let BesidesAlt { ctrl, shift, win } = held_besides_alt();
                    let _ = handle.emit("alt-space", (ctrl, shift, win));
                };
                if let Err(e) = webview::on_alt_space(&page.controller(), pressed) {
                    log::warn!("can't pass Alt+Space on to the page: {e}");
                }
            })?;
            let (handle, ours) = (app.handle().clone(), hwnd_of(&w));
            on_display_change(ours, move || settle(&handle, ours));
            follow_themes(app.handle(), app_data.join(themes_folder::FOLDER_NAME));
            dispatch(app.handle(), store_files::read(&app_data));
            follow_settings(app.handle(), &app_data);
            follow_plugins(app.handle(), folders.plugins.clone().expect("the plugins folder"), reloader);
            prewarm(&w);
            prewarm_hud(app.handle());
            repoint_start_at_login();
            add_tray(app)?;
            dispatch(app.handle(), Input::StartAtLogin(login_state()));
            if INSTALLED {
                dispatch(app.handle(), Input::UpdateState(UpdateState::NotChecked));
                updates::check_now_and_then(app.handle());
            }
            Ok(())
        })
        .run(context)
        .expect("error while running ilao");
}

fn follow_themes(app: &AppHandle, folder: std::path::PathBuf) {
    let appearance_of = |dark| if dark { Appearance::Dark } else { Appearance::Light };
    dispatch(app, Input::WindowsAppearance(appearance_of(appearance::apps_use_dark_mode())));
    let handle = app.clone();
    appearance::watch(move |dark| dispatch_on_main_thread(&handle, Input::WindowsAppearance(appearance_of(dark))));

    if let Err(e) = themes_folder::set_up(&folder) {
        log::warn!("could not set up {}: {e}", folder.display());
    }
    dispatch(app, Input::ThemesFolder(themes_folder::read(&folder)));
    let handle = app.clone();
    let watcher = themes_folder::watch(folder, move |files| {
        dispatch_on_main_thread(&handle, Input::ThemesFolder(files));
    })
    .inspect_err(|e| log::warn!("can't apply saved Themes: {e}"))
    .ok();
    app.manage(ThemesWatcher(watcher));
}

fn follow_settings(app: &AppHandle, folder: &std::path::Path) {
    if let Err(e) = settings_file::set_up(folder) {
        log::warn!("could not set up {}: {e}", folder.display());
    }
    dispatch(app, Input::Passwords(passwords_file::read(&folder.join(passwords_file::FILE_NAME))));
    let path = folder.join(settings_file::FILE_NAME);
    dispatch(app, settings_file::read(&path));
    let handle = app.clone();
    let watcher = settings_file::watch(path, move |input| dispatch_on_main_thread(&handle, input))
        .inspect_err(|e| log::warn!("can't apply hand edits to the settings: {e}"))
        .ok();
    app.manage(SettingsWatcher(watcher));
}

fn reload_on_main_thread(app: &AppHandle, reloads: Vec<Reload>) {
    for reload in reloads {
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || update(&handle, |launcher| launcher.reload(reload, now())));
    }
}

fn follow_plugins(app: &AppHandle, folder: std::path::PathBuf, reloader: Arc<Mutex<Reloader>>) {
    let handle = app.clone();
    let watcher = plugins_folder::watch(folder, move || {
        let shell = handle.state::<Shell>();
        let mut reloader = reloader.lock().unwrap();
        reload_on_main_thread(&handle, reloader.changed(|manifest| shell.launcher.lock().unwrap().may_run(manifest)));
    })
    .inspect_err(|e| log::warn!("can't reload saved Plugins: {e}"))
    .ok();
    app.manage(PluginsWatcher(watcher));
}

fn prewarm(w: &WebviewWindow) {
    let ours = hwnd_of(w);
    let before = focus::foreground_other_than(ours);
    set_cloaked(ours, true);
    if let Some(Placed { window, .. }) = placed(w.app_handle()) {
        place(ours, window.x, window.y, window.width, window.height);
    }
    let _ = w.show();

    let w = w.clone();
    std::thread::spawn(move || {
        let started = Instant::now();
        while !w.state::<Shell>().painted.load(Ordering::Acquire) && started.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(10));
        }
        std::thread::sleep(Duration::from_millis(50));

        let main = w.clone();
        let _ = w.run_on_main_thread(move || {
            let shell = main.state::<Shell>();
            let launcher = shell.launcher.lock().unwrap();
            let showing = launcher.screen().visible;
            if !showing {
                settle(main.app_handle(), ours);
            }
            set_cloaked(ours, false);
            drop(launcher);
            if !showing && focus::foreground() == ours {
                focus::give_focus_away(ours, before);
            }
            if shell.needs_setup {
                setup_file::started(&shell.app_data);
                dispatch(main.app_handle(), Input::FirstStart);
            }
        });
    });
}

fn start_at_login() -> StartAtLogin {
    StartAtLogin::new("ilao")
}

const INSTALLED: bool = !cfg!(debug_assertions);

fn login_state() -> ilao_core::StartAtLogin {
    match (INSTALLED, start_at_login().is_on()) {
        (false, _) => ilao_core::StartAtLogin::NotInstalled,
        (true, true) => ilao_core::StartAtLogin::On,
        (true, false) => ilao_core::StartAtLogin::Off,
    }
}

struct TrayLoginItem(CheckMenuItem<tauri::Wry>);

fn login_changed(app: &AppHandle) {
    let state = login_state();
    if let Some(item) = app.try_state::<TrayLoginItem>() {
        let _ = item.0.set_checked(state == ilao_core::StartAtLogin::On);
    }
    dispatch(app, Input::StartAtLogin(state));
}

fn login_command() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    Some(format!("\"{}\"", exe.display()))
}

fn turn_on_start_at_login() {
    if let Some(command) = login_command()
        && let Err(e) = start_at_login().turn_on(&command)
    {
        log::warn!("could not set ilao to start at login: {e}");
    }
}

fn repoint_start_at_login() {
    if INSTALLED
        && let Some(command) = login_command()
        && let Err(e) = start_at_login().repoint(&command)
    {
        log::warn!("could not point the start-at-login entry at ilao: {e}");
    }
}

fn add_tray(app: &tauri::App) -> tauri::Result<()> {
    let settings = MenuItem::with_id(app, "settings", "Settings", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit ilao", true, None::<&str>)?;
    let login =
        CheckMenuItem::with_id(app, "login", "Start at Login", INSTALLED, start_at_login().is_on(), None::<&str>)?;
    let menu = Menu::with_items(app, &[&settings, &login, &quit])?;
    app.manage(TrayLoginItem(login));
    let tray = TrayIconBuilder::new()
        .icon(tray_icon(appearance::taskbar_uses_dark_mode()))
        .tooltip("ilao")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                dispatch(tray.app_handle(), Input::TrayClicked);
            }
        })
        .on_menu_event(move |app, event| match event.id.as_ref() {
            "settings" => dispatch(app, Input::TraySettings),
            "quit" => dispatch(app, Input::TrayQuit),
            "login" => {
                let entry = start_at_login();
                if entry.is_on() {
                    entry.turn_off();
                } else {
                    turn_on_start_at_login();
                }
                login_changed(app);
            }
            _ => {}
        });
    let tray = tray.build(app)?;
    appearance::watch_taskbar(move |dark| {
        if let Err(e) = tray.set_icon(Some(tray_icon(dark))) {
            log::warn!("can't change the tray icon: {e}");
        }
    });
    Ok(())
}

fn tray_icon(taskbar_is_dark: bool) -> tauri::image::Image<'static> {
    if taskbar_is_dark {
        tauri::include_image!("icons/tray-white.png")
    } else {
        tauri::include_image!("icons/tray-black.png")
    }
}

fn now() -> Timestamp {
    let since_1970 = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    Timestamp(since_1970.as_millis() as u64)
}

fn served(found: Option<(&str, Vec<u8>)>, cache_control: &str) -> Response<Vec<u8>> {
    let response = match found {
        Some((kind, bytes)) => Response::builder()
            .header(header::CONTENT_TYPE, kind)
            .header(header::CACHE_CONTROL, cache_control)
            .body(bytes),
        None => Response::builder().status(StatusCode::NOT_FOUND).body(vec![]),
    };
    response.expect("a valid response")
}
