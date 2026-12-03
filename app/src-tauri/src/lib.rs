//! The Shell: turns the outside world into Launcher Core inputs, and the core's Effects
//! back into the outside world. It holds no launcher behavior of its own.
//!
//!   hotkey / tray / focus loss / React input  ->  Launcher::handle  ->  Effects
//!   Launcher::screen  ->  "screen" event  ->  React draws it
//!
//! The window is created once and **parked off-screen** between uses, never hidden:
//! a hidden WebView2 stops rendering and is slow to wake (ADR-0005). Because a parked
//! window keeps keyboard focus, the Shell hands focus back explicitly.

mod frecency_file;
mod themes_folder;

use std::{
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use spotlight_core::{Appearance, Backdrop, Effect, Input, Launcher, ScreenModel, Timestamp};
use spotlight_windows::{
    appearance,
    apps::{self, IconLoader, WindowsAppCatalog},
    clipboard, focus, notify,
    startup::StartAtLogin,
    window::{disable_alt_menu, set_cloaked},
};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, WebviewWindow, WindowEvent,
    http::{Response, StatusCode, header},
    menu::{CheckMenuItem, Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    window::{Effect as WindowEffect, EffectsBuilder},
};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

/// Far outside every monitor.
const PARKED: PhysicalPosition<i32> = PhysicalPosition { x: -32000, y: -32000 };

/// The hotkey that opens the launcher (ticket 20 makes it a setting).
const HOTKEY: &str = "Alt+Space";

/// In app data once Spotlight has set itself to start at login, the first time it ran.
/// From then on it's the person's choice, made in the tray menu or Windows' Startup page.
const START_AT_LOGIN_SET_UP: &str = "start-at-login-set-up";

/// App icons are drawn at 24 CSS pixels; 48 stays sharp up to 200% display scaling.
const ICON_PIXELS: i32 = 48;

struct Shell {
    launcher: Mutex<Launcher>,
    /// Keeps Frecency in app data ([`Effect::SaveFrecency`]).
    frecency_saver: frecency_file::Saver,
    /// Where the window sits when it's on screen.
    home: Mutex<PhysicalPosition<i32>>,
    /// The app that had focus before the launcher appeared, to give it back.
    previous_app: Mutex<Option<isize>>,
    /// The page has drawn its first screen (see [`prewarm`]).
    painted: AtomicBool,
}

fn main_window(app: &AppHandle) -> WebviewWindow {
    app.get_webview_window("main").expect("main window exists")
}

fn hwnd_of(w: &WebviewWindow) -> isize {
    w.hwnd().map(|h| h.0 as isize).unwrap_or(0)
}

/// Feed one input to the Launcher Core, publish the new screen, carry out the Effects.
fn dispatch(app: &AppHandle, input: Input) {
    // Before setup has created the launcher (an early window event), there's nothing
    // to tell.
    let Some(shell) = app.try_state::<Shell>() else { return };
    let (effects, screen) = {
        // Rust lesson: the lock is released at the end of this block, before we call
        // out to Tauri, so nothing we call can deadlock by locking it again.
        let mut launcher = shell.launcher.lock().unwrap();
        let effects = launcher.handle(input, now());
        (effects, launcher.screen())
    };
    let _ = app.emit("screen", &screen);
    for effect in effects {
        apply(app, effect);
    }
}

fn apply(app: &AppHandle, effect: Effect) {
    let w = main_window(app);
    let ours = hwnd_of(&w);
    let shell = app.state::<Shell>();
    match effect {
        Effect::Show => {
            *shell.previous_app.lock().unwrap() = focus::foreground_other_than(ours);
            let _ = w.set_position(*shell.home.lock().unwrap());
            let _ = w.set_focus();
            focus::take_focus(ours);
            let _ = app.emit("focus-search", ());
        }
        Effect::Hide { give_focus_back: back } => {
            let _ = w.set_position(PARKED);
            if back {
                give_focus_back(&shell, ours);
            }
        }
        Effect::LaunchApp { id } => apps::launch(id),
        Effect::LaunchAppAsAdministrator { id } => apps::launch_as_administrator(id),
        Effect::ShowInExplorer { path } => apps::show_in_explorer(path),
        Effect::SaveFrecency(frecency) => shell.frecency_saver.save(frecency),
        Effect::CopyToClipboard { text } => {
            if let Err(e) = clipboard::copy_text(ours, &text) {
                eprintln!("could not copy to the clipboard: {e}"); // ticket 08: logging
            }
        }
        Effect::StartTimer { timer, after } => {
            let app = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(after);
                dispatch(&app, Input::TimerFired(timer));
            });
        }
        Effect::Notify { title, message } => notify::warn(ours, &title, &message),
        Effect::SetWindowLook { backdrop, appearance } => set_window_look(&w, backdrop, appearance),
        Effect::Quit => {
            give_focus_back(&shell, ours);
            app.exit(0);
        }
    }
}

/// Give the window its backdrop, with Windows drawing it (and the window's own parts,
/// such as scrollbars) light or dark. Effects stay applied across showing and parking
/// (ticket 01).
fn set_window_look(w: &WebviewWindow, backdrop: Backdrop, appearance: Appearance) {
    let dark = appearance == Appearance::Dark;
    let _ = w.set_theme(Some(if dark { tauri::Theme::Dark } else { tauri::Theme::Light }));
    let effect = match backdrop {
        // Plain Mica follows Windows' mode rather than the window's, so say which.
        Backdrop::Mica if dark => Some(WindowEffect::MicaDark),
        Backdrop::Mica => Some(WindowEffect::MicaLight),
        Backdrop::Acrylic => Some(WindowEffect::Acrylic),
        Backdrop::Solid => None, // the page paints the Theme's backdrop color
    };
    let _ = w.set_effects(effect.map(|effect| EffectsBuilder::new().effect(effect).build()));
}

/// Keeps the themes folder watched for as long as Spotlight runs.
struct ThemesWatcher(
    #[allow(dead_code)] Option<notify_debouncer_mini::Debouncer<notify_debouncer_mini::notify::RecommendedWatcher>>,
);

/// Hand focus back to the app the person was using, but only if we still have it: if
/// they clicked another app, that app keeps focus.
fn give_focus_back(shell: &Shell, ours: isize) {
    if focus::foreground() == ours {
        focus::give_focus_away(ours, *shell.previous_app.lock().unwrap());
    }
}

/// The React page asks for the current screen when it mounts.
#[tauri::command]
fn screen(shell: tauri::State<Shell>) -> ScreenModel {
    shell.launcher.lock().unwrap().screen()
}

/// The page has drawn its first screen and a frame has gone out.
#[tauri::command]
fn painted(shell: tauri::State<Shell>) {
    shell.painted.store(true, Ordering::Release);
}

/// Typing and keys from the React page.
#[tauri::command]
fn input(app: AppHandle, input: Input) {
    dispatch(&app, input);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let icons = IconLoader::new(ICON_PIXELS);
    let catalog = WindowsAppCatalog::new({
        let icons = icons.clone();
        move |apps| icons.warm(apps.iter().map(|a| a.id.clone()))
    });
    tauri::Builder::default()
        // Must be the first plugin (Tauri docs). Starting Spotlight while it already
        // runs brings up the running launcher instead of a second copy.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            dispatch(app, Input::LaunchedAgain);
        }))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        dispatch(app, Input::Hotkey);
                    }
                })
                .build(),
        )
        // App icons, for <img src="http://icon.localhost/<App id>">.
        .register_asynchronous_uri_scheme_protocol("icon", move |_ctx, request, responder| {
            let id = request.uri().path().trim_start_matches('/');
            let id = percent_encoding::percent_decode_str(id).decode_utf8_lossy().into_owned();
            icons.load(
                id,
                Box::new(move |png| {
                    let response = match png {
                        Some(png) => Response::builder()
                            .header(header::CONTENT_TYPE, "image/png")
                            .header(header::CACHE_CONTROL, "max-age=86400")
                            .body(png.to_vec()),
                        None => Response::builder().status(StatusCode::NOT_FOUND).body(vec![]),
                    };
                    responder.respond(response.expect("a valid response"));
                }),
            );
        })
        .invoke_handler(tauri::generate_handler![screen, input, painted])
        .on_window_event(|window, event| {
            if let WindowEvent::Focused(false) = event {
                dispatch(window.app_handle(), Input::FocusLost);
            }
        })
        .setup(|app| {
            // Created here rather than up front: app data's path needs the running app.
            let frecency_path = app.path().app_data_dir()?.join(frecency_file::FILE_NAME);
            let plugins = spotlight_plugin_host::builtin_plugins(Box::new(catalog));
            app.manage(Shell {
                launcher: Mutex::new(Launcher::new(plugins, frecency_file::load(&frecency_path))),
                frecency_saver: frecency_file::Saver::new(frecency_path),
                home: Mutex::new(PhysicalPosition::new(0, 0)),
                previous_app: Mutex::new(None),
                painted: AtomicBool::new(false),
            });
            let w = main_window(app.handle());
            place_home(app.handle(), &w)?;
            disable_alt_menu(hwnd_of(&w));
            follow_themes(app.handle(), app.path().app_data_dir()?.join(themes_folder::FOLDER_NAME));
            prewarm(&w); // after the Theme is known, so the first frame has it
            set_up_start_at_login(&app.path().app_data_dir()?.join(START_AT_LOGIN_SET_UP));
            add_tray(app)?;
            let alt_space = Shortcut::new(Some(Modifiers::ALT), Code::Space);
            if let Err(e) = app.global_shortcut().register(alt_space) {
                eprintln!("could not register {HOTKEY}: {e}");
                dispatch(app.handle(), Input::HotkeyUnavailable(HOTKEY.into()));
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Spotlight");
}

/// Tell the Launcher Core Windows' light or dark mode and what the themes folder
/// holds, now and whenever either changes.
fn follow_themes(app: &AppHandle, folder: std::path::PathBuf) {
    let appearance_of = |dark| if dark { Appearance::Dark } else { Appearance::Light };
    // Now, for the first frame; the watcher reports it again (harmlessly) as it starts,
    // so a change made in between isn't missed.
    dispatch(app, Input::WindowsAppearance(appearance_of(appearance::apps_use_dark_mode())));
    let handle = app.clone();
    appearance::watch(move |dark| dispatch(&handle, Input::WindowsAppearance(appearance_of(dark))));

    if let Err(e) = themes_folder::set_up(&folder) {
        eprintln!("could not set up {}: {e}", folder.display()); // ticket 08: logging
    }
    dispatch(app, Input::ThemesFolder(themes_folder::read(&folder)));
    let handle = app.clone();
    let watcher = themes_folder::watch(folder, move |files| dispatch(&handle, Input::ThemesFolder(files)))
        .inspect_err(|e| eprintln!("can't apply saved Themes: {e}")) // ticket 08: logging
        .ok();
    app.manage(ThemesWatcher(watcher));
}

/// Centred horizontally on the primary monitor, a fifth of the way down.
fn place_home(app: &AppHandle, w: &WebviewWindow) -> tauri::Result<()> {
    if let Some(m) = app.primary_monitor()? {
        let size = w.outer_size()?;
        let x = m.position().x + (m.size().width as i32 - size.width as i32) / 2;
        let y = m.position().y + m.size().height as i32 / 5;
        *app.state::<Shell>().home.lock().unwrap() = PhysicalPosition::new(x, y);
    }
    Ok(())
}

/// Get the window created, its page painted and composed at its real position before
/// the first hotkey, without the person seeing it; then park it.
///
/// Windows only keeps a frame for the parts of a window it has composed on a monitor.
/// A window that has only ever been parked off-screen shows ~30 ms of flat grey
/// (#808082) on its first show, whatever the backdrop (ticket 01, finding 5; measured
/// again in ticket 02). So the window is shown once at its real position while
/// *cloaked*, which Windows composes but does not display, until the page reports it
/// has painted.
///
/// Tauri also takes focus at startup even for a window nobody can see, so focus is
/// given back afterwards.
fn prewarm(w: &WebviewWindow) {
    let ours = hwnd_of(w);
    let before = focus::foreground_other_than(ours);
    set_cloaked(ours, true);
    let _ = w.set_position(*w.state::<Shell>().home.lock().unwrap());
    let _ = w.show();

    let w = w.clone();
    std::thread::spawn(move || {
        let started = Instant::now();
        // show() is queued and the page loads after it, so wait for the page itself.
        while !w.state::<Shell>().painted.load(Ordering::Acquire) && started.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(10));
        }
        std::thread::sleep(Duration::from_millis(50)); // a few DWM frames

        // Finish on the main thread, where window moves happen at once rather than
        // being queued, so the window is parked before it is uncloaked.
        let main = w.clone();
        let _ = w.run_on_main_thread(move || {
            let shell = main.state::<Shell>();
            // Rust lesson: holding the lock across the move means a hotkey can't slip in
            // between the check and the park; its dispatch waits for the lock.
            let launcher = shell.launcher.lock().unwrap();
            // If the hotkey was pressed during warm-up, the window is already where it
            // should be: just let it be seen.
            let showing = launcher.screen().visible;
            if !showing {
                let _ = main.set_position(PARKED);
            }
            set_cloaked(ours, false);
            drop(launcher);
            if !showing && focus::foreground() == ours {
                focus::give_focus_away(ours, before);
            }
        });
    });
}

/// Spotlight's entry among the apps Windows starts at login.
fn start_at_login() -> StartAtLogin {
    StartAtLogin::new("Spotlight")
}

/// Development builds leave the start-at-login entry alone, so a debug build never ends
/// up starting at login, nor takes the place of the real one there.
const MANAGES_START_AT_LOGIN: bool = !cfg!(debug_assertions);

/// How Windows should start this program at login.
fn login_command() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    Some(format!("\"{}\"", exe.display()))
}

/// Set Spotlight to start at login. True if it worked.
fn turn_on_start_at_login() -> bool {
    let Some(command) = login_command() else { return false };
    match start_at_login().turn_on(&command) {
        Ok(()) => true,
        Err(e) => {
            eprintln!("could not set Spotlight to start at login: {e}");
            false
        }
    }
}

/// The first time Spotlight runs, set it to start at login (and again next time if
/// that failed); after that, only keep the entry pointing at this program (it may
/// have moved), on or off as the person left it.
fn set_up_start_at_login(done: &std::path::Path) {
    if !MANAGES_START_AT_LOGIN {
        return;
    }
    if !done.exists() {
        if turn_on_start_at_login() {
            let _ = std::fs::create_dir_all(done.parent().unwrap_or(done));
            let _ = std::fs::write(done, "");
        }
    } else if let Some(command) = login_command()
        // Rust lesson: a "let chain": each `let` must match, in order, for the branch to
        // run, and names bound by one are usable in the next.
        && let Err(e) = start_at_login().repoint(&command)
    {
        eprintln!("could not point the start-at-login entry at Spotlight: {e}");
    }
}

fn add_tray(app: &tauri::App) -> tauri::Result<()> {
    let quit = MenuItem::with_id(app, "quit", "Quit Spotlight", true, None::<&str>)?;
    let login = CheckMenuItem::with_id(
        app,
        "login",
        "Start at Login",
        MANAGES_START_AT_LOGIN,
        start_at_login().is_on(),
        None::<&str>,
    )?;
    let menu = Menu::with_items(app, &[&login, &quit])?;
    let mut tray = TrayIconBuilder::new()
        .tooltip("Spotlight")
        .menu(&menu)
        .show_menu_on_left_click(false) // left-click opens the launcher; the menu is on the right
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                dispatch(tray.app_handle(), Input::TrayClicked);
            }
        })
        .on_menu_event(move |app, event| match event.id.as_ref() {
            "quit" => dispatch(app, Input::TrayQuit),
            "login" => {
                let entry = start_at_login();
                if entry.is_on() {
                    entry.turn_off();
                } else {
                    turn_on_start_at_login();
                }
                // The menu ticks itself on click; show what Windows actually does now.
                let _ = login.set_checked(entry.is_on());
            }
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

/// The time right now, for the Launcher Core (which never reads the clock itself).
fn now() -> Timestamp {
    let since_1970 = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    Timestamp(since_1970.as_millis() as u64)
}
