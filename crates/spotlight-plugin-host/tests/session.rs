mod common;

use std::time::Duration;

use common::{FakeCatalog, START_MENU, launcher, launcher_with, run};
use spotlight_core::{Effect, Key};

#[test]
fn reopening_soon_keeps_the_selected_result_even_when_the_list_changes() {
    let catalog = FakeCatalog::with(START_MENU);
    let mut launcher = launcher_with(catalog.clone());
    launcher.hotkey();
    launcher.type_text("vsc");
    launcher.press(Key::Down);
    launcher.press(Key::Down);
    assert_eq!(launcher.titles()[2], "VSCodium");
    launcher.press(Key::Escape);

    catalog.install("VSC");
    launcher.hotkey();

    let root = launcher.screen().root_search().clone();
    assert_eq!(root.query, "vsc");
    assert_eq!(launcher.titles()[0], "VSC");
    assert_eq!(root.results[root.selected.unwrap()].title, "VSCodium");
}

#[test]
fn reopening_after_90_seconds_hidden_shows_an_empty_root_search() {
    let mut launcher = launcher();
    run(&mut launcher, "discord");
    launcher.hotkey();
    launcher.type_text("vsc");
    launcher.press(Key::Down);
    launcher.press(Key::Escape);
    let revision = launcher.screen().root_search().query_revision;

    launcher.advance(Duration::from_secs(90));
    launcher.hotkey();

    let root = launcher.screen().root_search().clone();
    assert_eq!(root.query, "");
    assert_ne!(root.query_revision, revision, "the search box is told to clear");
    assert_eq!(launcher.recent(), ["Discord"]);
    assert_eq!(root.selected, Some(0));
}

#[test]
fn reopening_just_before_90_seconds_still_keeps_the_query_and_selection() {
    let mut launcher = launcher();
    launcher.hotkey();
    launcher.type_text("vsc");
    launcher.press(Key::Down);
    launcher.press(Key::Escape);

    launcher.advance(Duration::from_secs(89));
    launcher.hotkey();

    assert_eq!(launcher.screen().root_search().query, "vsc");
    assert_eq!(launcher.screen().root_search().selected, Some(1));
}

#[test]
fn a_hotkey_another_app_has_taken_is_reported_with_what_to_do() {
    let mut launcher = launcher();

    launcher.hotkey_unavailable("Alt+Space");

    let [Effect::Notify { title, message }] = launcher.effects() else {
        panic!("expected one notification, got {:?}", launcher.effects())
    };
    assert!(title.contains("Alt+Space"), "{title}");
    assert!(message.contains("tray icon"), "says how to open it meanwhile: {message}");
    assert!(!message.contains("  "), "reads as one sentence: {message}");
    assert!(!launcher.screen().visible);
}

#[test]
fn clicking_the_tray_icon_opens_the_launcher_and_never_hides_it() {
    let mut launcher = launcher();

    launcher.click_tray_icon();
    assert!(launcher.screen().visible);
    launcher.click_tray_icon();

    assert!(launcher.screen().visible);
}

#[test]
fn bringing_up_a_launcher_that_is_already_open_keeps_the_query_however_long_it_was_open() {
    let mut launcher = launcher();
    launcher.hotkey();
    launcher.press(Key::Escape);
    launcher.hotkey();
    launcher.type_text("vsc");

    launcher.advance(Duration::from_secs(120));
    launcher.click_tray_icon();

    assert_eq!(launcher.screen().root_search().query, "vsc");
}

fn suspended(launcher: &spotlight_core::testing::Harness) -> usize {
    launcher.effects().iter().filter(|e| **e == Effect::Suspend).count()
}

#[test]
fn after_90_seconds_hidden_the_launcher_resets_while_parked_and_suspends() {
    let mut launcher = launcher();
    launcher.hotkey();
    launcher.type_text("vsc");
    launcher.press(Key::Escape);

    launcher.advance(Duration::from_secs(89));
    assert_eq!(suspended(&launcher), 0);
    launcher.advance(Duration::from_secs(1));

    assert_eq!(suspended(&launcher), 1);
    assert!(!launcher.screen().visible);
    assert_eq!(launcher.screen().root_search().query, "", "the empty Root Search is drawn before suspending");
}

#[test]
fn a_launcher_shown_again_in_time_is_not_suspended() {
    let mut launcher = launcher();
    launcher.hotkey();
    launcher.press(Key::Escape);

    launcher.advance(Duration::from_secs(60));
    launcher.hotkey();
    launcher.advance(Duration::from_secs(60));
    launcher.press(Key::Escape);
    launcher.advance(Duration::from_secs(60));

    assert_eq!(suspended(&launcher), 0);
    launcher.advance(Duration::from_secs(30));
    assert_eq!(suspended(&launcher), 1);
}
