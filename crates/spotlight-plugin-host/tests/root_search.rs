//! Drives the launcher the way a person would, with the real Built-in Plugins loaded,
//! and checks what they would see.

use spotlight_core::{Effect, Key, testing::Harness};
use spotlight_plugin_host::builtin_plugins;

fn launcher() -> Harness {
    Harness::new(builtin_plugins())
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
    assert_eq!(launcher.effects().last(), Some(&Effect::Hide));
}

#[test]
fn losing_focus_hides_the_launcher() {
    let mut launcher = launcher();
    launcher.hotkey();

    launcher.lose_focus();

    assert!(!launcher.screen().visible);
    assert_eq!(launcher.effects().last(), Some(&Effect::Hide));
}

#[test]
fn hotkey_while_open_hides_the_launcher() {
    let mut launcher = launcher();
    launcher.hotkey();

    launcher.hotkey();

    assert!(!launcher.screen().visible);
    assert_eq!(launcher.effects(), [Effect::Show, Effect::Hide]);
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
