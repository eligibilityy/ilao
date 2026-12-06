mod common;

use common::{launcher_with_builtins, wait_until};
use spotlight_core::{Effect, Key, ResultRow, testing::Harness};

fn searched(query: &str) -> Harness {
    let mut launcher = launcher_with_builtins();
    launcher.hotkey();
    launcher.type_text(query);
    wait_until(&mut launcher, |l| l.screen().root_search().results.iter().any(|r| r.subtitle == "Settings"));
    launcher
}

fn top(launcher: &Harness) -> ResultRow {
    launcher.screen().root_search().results[0].clone()
}

#[test]
fn a_settings_page_is_found_by_name_and_subtitled_settings() {
    let launcher = searched("bluetooth");

    let row = top(&launcher);
    assert_eq!((row.title.as_str(), row.subtitle.as_str()), ("Bluetooth & devices", "Settings"));
}

#[test]
fn enter_opens_the_settings_page() {
    let mut launcher = searched("bluetooth");

    launcher.press(Key::Enter);
    launcher.wait_for_answer();

    assert!(launcher.effects().contains(&Effect::Open { target: "ms-settings:bluetooth".into() }));
}

#[test]
fn a_settings_page_is_also_found_by_other_common_words() {
    assert_eq!(top(&searched("wifi")).title, "Wi-Fi");
    assert_eq!(top(&searched("monitor")).title, "Display");
}

#[test]
fn settings_pages_stay_out_of_an_empty_root_search() {
    let mut launcher = launcher_with_builtins();

    launcher.hotkey();

    let list = launcher.screen().root_search().clone();
    assert!(!list.results.iter().any(|r| r.subtitle == "Settings"));
}
