mod common;

use std::sync::{Arc, Mutex};

use common::{FakeCatalog, START_MENU, launcher, launcher_with, run};
use spotlight_core::{Effect, Key, testing::Harness};
use spotlight_plugin_host::rust_plugins;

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

struct ShyPlugin {
    asked: Arc<Mutex<u32>>,
}

impl spotlight_core::protocol::Plugin for ShyPlugin {
    fn manifest(&self) -> spotlight_core::protocol::Manifest {
        spotlight_core::protocol::Manifest {
            id: "shy".into(),
            name: "Shy".into(),
            commands: vec![],
            ..Default::default()
        }
    }
    fn root_search(
        &mut self,
        _: &spotlight_core::protocol::RootSearchQuery,
    ) -> spotlight_core::protocol::RootSearchAnswer {
        *self.asked.lock().unwrap() += 1;
        spotlight_core::protocol::RootSearchAnswer::Now(vec![spotlight_core::protocol::ResultSpec {
            id: "x".into(),
            title: "Discord Lookalike".into(),
            subtitle: String::new(),
            icon: None,
            ranking: spotlight_core::protocol::Ranking::ByTitle,
            actions: vec![],
            completion: None,
            detail: None,
            search_terms: vec![],
            answer: false,
            conversion: None,
            accessories: vec![],
            section: None,
        }])
    }
}

#[test]
fn plugins_that_do_not_opt_in_are_not_asked_for_root_search_results() {
    let asked = Arc::new(Mutex::new(0));
    let mut plugins = rust_plugins(Box::new(FakeCatalog::with(START_MENU)));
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

    assert_eq!(launcher.titles(), ["Quit Spotlight", "Quick Assist"]);
}

#[test]
fn enter_launches_the_selected_app_and_lets_it_keep_focus() {
    let mut launcher = launcher();
    launcher.hotkey();
    launcher.type_text("discord");

    launcher.press(Key::Enter);

    let effects: Vec<&Effect> = launcher.effects().iter().filter(|e| !matches!(e, Effect::SaveFrecency(_))).collect();
    assert_eq!(
        effects,
        [&Effect::Show, &Effect::LaunchApp { id: "discord.app".into() }, &Effect::Hide { give_focus_back: false }]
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
    launcher.hotkey();

    catalog.install("OBS Studio");
    launcher.hotkey();

    assert_eq!(launcher.titles(), ["OBS Studio"]);
}

#[test]
fn an_empty_root_search_shows_no_recent_picks_before_anything_is_used() {
    let mut launcher = launcher();

    launcher.hotkey();

    assert!(launcher.recent().is_empty());
}

#[test]
fn an_empty_root_search_shows_recently_used_results_most_recent_first() {
    let mut launcher = launcher();
    run(&mut launcher, "discord");
    run(&mut launcher, "vsc");
    run(&mut launcher, "discord");

    launcher.hotkey();

    assert_eq!(launcher.screen().root_search().query, "");
    assert_eq!(launcher.recent(), ["Discord", "Visual Studio Code"]);
}

#[test]
fn an_empty_root_search_shows_five_recent_picks_at_most() {
    let names: Vec<String> = (1..=6).map(|n| format!("App {n}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut launcher = launcher_with(FakeCatalog::with(&names));
    for name in &names {
        run(&mut launcher, name);
        launcher.advance(std::time::Duration::from_secs(60));
    }

    launcher.hotkey();

    assert_eq!(launcher.recent(), ["App 6", "App 5", "App 4", "App 3", "App 2"]);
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

    assert_eq!(launcher.recent(), ["Calculator"]);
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

#[test]
fn an_app_windows_cant_open_is_told_by_its_name() {
    let mut launcher = launcher();
    launcher.hotkey();
    launcher.type_text("discord");
    launcher.press(Key::Enter);

    launcher.open_failed("discord.app");

    assert!(launcher.effects().contains(&Effect::Notify {
        title: "Couldn't open Discord".into(),
        message: "It may have been moved, renamed or deleted.".into(),
    }));
}
