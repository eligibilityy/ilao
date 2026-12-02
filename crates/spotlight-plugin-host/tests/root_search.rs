//! Drives the launcher the way a person would, with the real Built-in Plugins loaded,
//! and checks what they would see.

use std::sync::{Arc, Mutex};

use spotlight_core::{Effect, Key, testing::Harness};
use spotlight_plugin_host::{App, AppCatalog, builtin_plugins};

/// A Start menu with the given Apps. Tests can install more while the launcher runs.
#[derive(Clone, Default)]
struct FakeCatalog(Arc<Mutex<Vec<App>>>);

impl FakeCatalog {
    fn with(names: &[&str]) -> Self {
        let catalog = Self::default();
        for name in names {
            catalog.install(name);
        }
        catalog
    }

    fn uninstall(&self, name: &str) {
        self.0.lock().unwrap().retain(|app| app.name != name);
    }

    fn install(&self, name: &str) {
        let id = format!("{}.app", name.to_lowercase().replace(' ', "-"));
        self.0.lock().unwrap().push(App { id, name: name.into() });
    }
}

impl AppCatalog for FakeCatalog {
    fn apps(&self) -> Vec<App> {
        self.0.lock().unwrap().clone()
    }
}

const START_MENU: &[&str] = &[
    "Calculator",
    "Discord",
    "Visual Studio Code - Insiders",
    "Visual Studio Code",
    "VSCodium",
    "Voice Recorder",
    "VLC media player",
];

fn launcher() -> Harness {
    launcher_with(FakeCatalog::with(START_MENU))
}

fn launcher_with(catalog: FakeCatalog) -> Harness {
    Harness::new(builtin_plugins(Box::new(catalog)))
}

#[test]
fn hotkey_shows_an_empty_root_search() {
    let mut launcher = launcher();
    assert!(!launcher.screen().visible);

    launcher.hotkey();

    let screen = launcher.screen();
    assert!(screen.visible);
    assert_eq!(screen.root_search().query, "");
}

#[test]
fn typing_finds_a_command_by_name() {
    let mut launcher = launcher();
    launcher.hotkey();

    launcher.type_text("quit");

    assert_eq!(launcher.screen().root_search().query, "quit");
    assert_eq!(launcher.titles(), ["Quit Spotlight"]);
}

#[test]
fn commands_that_do_not_match_are_not_shown() {
    let mut launcher = launcher();
    launcher.hotkey();

    launcher.type_text("zzz");

    assert!(launcher.titles().is_empty());
}

#[test]
fn enter_runs_the_selected_command() {
    let mut launcher = launcher();
    launcher.hotkey();
    launcher.type_text("quit");

    launcher.press(Key::Enter);

    assert!(launcher.effects().contains(&Effect::Quit));
}

#[test]
fn enter_with_nothing_matched_does_nothing() {
    let mut launcher = launcher();
    launcher.hotkey();
    launcher.type_text("zzz");
    let before = launcher.effects().len();

    launcher.press(Key::Enter);

    assert_eq!(launcher.effects().len(), before);
    assert!(launcher.screen().visible);
}

#[test]
fn escape_in_root_search_hides_the_launcher() {
    let mut launcher = launcher();
    launcher.hotkey();

    launcher.press(Key::Escape);

    assert!(!launcher.screen().visible);
    assert_eq!(launcher.effects().last(), Some(&Effect::Hide { give_focus_back: true }));
}

#[test]
fn losing_focus_hides_the_launcher() {
    let mut launcher = launcher();
    launcher.hotkey();

    launcher.lose_focus();

    assert!(!launcher.screen().visible);
    assert_eq!(launcher.effects().last(), Some(&Effect::Hide { give_focus_back: true }));
}

#[test]
fn hotkey_while_open_hides_the_launcher() {
    let mut launcher = launcher();
    launcher.hotkey();

    launcher.hotkey();

    assert!(!launcher.screen().visible);
    assert_eq!(launcher.effects(), [Effect::Show, Effect::Hide { give_focus_back: true }]);
}

#[test]
fn losing_focus_while_hidden_does_nothing() {
    let mut launcher = launcher();

    launcher.lose_focus();

    assert!(launcher.effects().is_empty());
}

#[test]
fn the_first_result_is_selected() {
    let mut launcher = launcher();
    launcher.hotkey();

    launcher.type_text("quit");

    assert_eq!(launcher.screen().root_search().selected, Some(0));
}

#[test]
fn nothing_is_selected_when_nothing_matches() {
    let mut launcher = launcher();
    launcher.hotkey();

    launcher.type_text("zzz");

    assert_eq!(launcher.screen().root_search().selected, None);
}

#[test]
fn quit_from_the_tray_quits() {
    let mut launcher = launcher();

    launcher.quit_from_tray();

    assert_eq!(launcher.effects(), [Effect::Quit]);
}

#[test]
fn launching_spotlight_again_shows_the_launcher() {
    let mut launcher = launcher();

    launcher.launch_again();

    assert!(launcher.screen().visible);
    assert_eq!(launcher.effects(), [Effect::Show]);
}

#[test]
fn launching_spotlight_again_while_open_keeps_it_open() {
    let mut launcher = launcher();
    launcher.hotkey();

    launcher.launch_again();

    assert!(launcher.screen().visible);
    assert_eq!(launcher.effects(), [Effect::Show, Effect::Show]);
}

#[test]
fn typing_an_apps_name_shows_the_app() {
    let mut launcher = launcher();
    launcher.hotkey();

    launcher.type_text("discord");

    assert_eq!(launcher.titles(), ["Discord"]);
}

/// A Plugin that has Results to offer but did not opt in to Root Search.
struct ShyPlugin {
    asked: Arc<Mutex<u32>>,
}

impl spotlight_core::protocol::Plugin for ShyPlugin {
    fn manifest(&self) -> spotlight_core::protocol::Manifest {
        spotlight_core::protocol::Manifest { id: "shy".into(), name: "Shy".into(), commands: vec![], root_search: false }
    }
    fn run_command(&mut self, _: &str) -> Vec<spotlight_core::protocol::Request> {
        vec![]
    }
    fn root_search(&mut self, _: &str) -> Vec<spotlight_core::protocol::ResultSpec> {
        *self.asked.lock().unwrap() += 1;
        vec![spotlight_core::protocol::ResultSpec {
            id: "x".into(),
            title: "Discord Lookalike".into(),
            subtitle: String::new(),
            icon: None,
        }]
    }
}

#[test]
fn plugins_that_do_not_opt_in_are_not_asked_for_root_search_results() {
    let asked = Arc::new(Mutex::new(0));
    let mut plugins = builtin_plugins(Box::new(FakeCatalog::with(START_MENU)));
    plugins.push(Box::new(ShyPlugin { asked: asked.clone() }));
    let mut launcher = Harness::new(plugins);
    launcher.hotkey();

    launcher.type_text("discord");

    assert_eq!(launcher.titles(), ["Discord"]);
    assert_eq!(*asked.lock().unwrap(), 0);
}

#[test]
fn fuzzy_matching_finds_apps_by_their_initials() {
    let mut launcher = launcher();
    launcher.hotkey();

    launcher.type_text("vsc");

    assert_eq!(launcher.titles(), ["Visual Studio Code", "Visual Studio Code - Insiders", "VSCodium"]);
}

#[test]
fn commands_and_apps_appear_together() {
    let mut launcher = launcher_with(FakeCatalog::with(&["Quick Assist", "Spotify"]));
    launcher.hotkey();

    launcher.type_text("qu");

    assert_eq!(launcher.titles(), ["Quick Assist", "Quit Spotlight"]);
}

#[test]
fn enter_launches_the_selected_app_and_lets_it_keep_focus() {
    let mut launcher = launcher();
    launcher.hotkey();
    launcher.type_text("discord");

    launcher.press(Key::Enter);

    assert_eq!(
        launcher.effects(),
        [
            Effect::Show,
            Effect::LaunchApp { id: "discord.app".into() },
            Effect::Hide { give_focus_back: false },
        ]
    );
    assert!(!launcher.screen().visible);
}

#[test]
fn an_app_installed_while_the_launcher_runs_shows_up_when_reopened() {
    let catalog = FakeCatalog::with(START_MENU);
    let mut launcher = launcher_with(catalog.clone());
    launcher.hotkey();
    launcher.type_text("obs");
    assert!(launcher.titles().is_empty());
    launcher.hotkey(); // hide

    catalog.install("OBS Studio");
    launcher.hotkey(); // show again, query kept

    assert_eq!(launcher.titles(), ["OBS Studio"]);
}

#[test]
fn an_empty_root_search_shows_nothing_before_anything_is_used() {
    let mut launcher = launcher();
    launcher.hotkey();

    launcher.press(Key::Enter);

    assert!(launcher.titles().is_empty());
    assert_eq!(launcher.effects(), [Effect::Show]);
}

/// Open the launcher, type `query`, press Enter.
fn run(launcher: &mut Harness, query: &str) {
    launcher.hotkey();
    launcher.type_text(query);
    launcher.press(Key::Enter);
}

#[test]
fn an_empty_root_search_shows_recently_used_results_most_recent_first() {
    let mut launcher = launcher();
    run(&mut launcher, "discord");
    run(&mut launcher, "vsc");
    run(&mut launcher, "discord");

    launcher.hotkey();

    assert_eq!(launcher.screen().root_search().query, "");
    assert_eq!(launcher.titles(), ["Discord", "Visual Studio Code"]);
}

#[test]
fn recently_used_keeps_the_last_eight() {
    let names: Vec<String> = (1..=9).map(|n| format!("App {n}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut launcher = launcher_with(FakeCatalog::with(&names));
    for name in &names {
        run(&mut launcher, name);
    }

    launcher.hotkey();

    assert_eq!(launcher.titles(), ["App 9", "App 8", "App 7", "App 6", "App 5", "App 4", "App 3", "App 2"]);
}

#[test]
fn arrow_keys_move_the_selection_and_enter_runs_it() {
    let mut launcher = launcher();
    launcher.hotkey();
    launcher.type_text("vsc");

    launcher.press(Key::Down);
    assert_eq!(launcher.screen().root_search().selected, Some(1));
    launcher.press(Key::Enter);

    assert!(launcher.effects().contains(&Effect::LaunchApp { id: "visual-studio-code---insiders.app".into() }));
}

#[test]
fn the_selection_stops_at_both_ends_of_the_list() {
    let mut launcher = launcher();
    launcher.hotkey();
    launcher.type_text("vsc");

    launcher.press(Key::Up);
    assert_eq!(launcher.screen().root_search().selected, Some(0));
    for _ in 0..5 {
        launcher.press(Key::Down);
    }
    assert_eq!(launcher.screen().root_search().selected, Some(2));
}

#[test]
fn typing_moves_the_selection_back_to_the_top() {
    let mut launcher = launcher();
    launcher.hotkey();
    launcher.type_text("v");
    launcher.press(Key::Down);

    launcher.type_text("s");

    assert_eq!(launcher.screen().root_search().selected, Some(0));
}

#[test]
fn app_results_show_the_apps_own_icon() {
    let mut launcher = launcher();
    launcher.hotkey();

    launcher.type_text("discord");

    let screen = launcher.screen();
    assert_eq!(screen.root_search().results[0].icon, Some(spotlight_core::Icon::App { id: "discord.app".into() }));
}

#[test]
fn an_uninstalled_app_drops_out_of_recently_used() {
    let catalog = FakeCatalog::with(START_MENU);
    let mut launcher = launcher_with(catalog.clone());
    run(&mut launcher, "discord");
    run(&mut launcher, "calculator");

    catalog.uninstall("Discord");
    launcher.hotkey();

    assert_eq!(launcher.titles(), ["Calculator"]);
}

#[test]
fn reopening_keeps_the_selection() {
    let mut launcher = launcher();
    launcher.hotkey();
    launcher.type_text("vsc");
    launcher.press(Key::Down);
    launcher.press(Key::Escape);

    launcher.hotkey();

    assert_eq!(launcher.screen().root_search().selected, Some(1));
}
