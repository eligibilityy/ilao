mod common;

use common::{FakeDesktop, launcher_plus};
use spotlight_core::{Effect, Icon, Key, Shortcut, WindowChange, testing::Harness};
use spotlight_plugin_host::{OpenWindow, desktop_plugins};

fn desktop() -> FakeDesktop {
    FakeDesktop::with_windows(&[
        (11, "main.rs - spotlight", "Visual Studio Code", 100),
        (12, "Inbox - Mail", "Outlook", 200),
        (13, "README.md - notes", "Visual Studio Code", 100),
    ])
}

fn switcher(search: &str) -> Harness {
    let mut launcher = launcher_plus(desktop_plugins(desktop().shared()));
    launcher.hotkey();
    launcher.type_over(&format!("w {search}"));
    launcher
}

fn selected_title(launcher: &Harness) -> String {
    let list = launcher.screen().list().clone();
    list.results[list.selected.unwrap()].title.clone()
}

fn changed(launcher: &Harness) -> Vec<(u64, WindowChange)> {
    let effects = launcher.effects().iter();
    effects
        .filter_map(|e| if let Effect::Window { window, change } = e { Some((*window, *change)) } else { None })
        .collect()
}

#[test]
fn the_keyword_lists_open_windows_with_their_app() {
    let launcher = switcher("");

    assert_eq!(launcher.titles(), ["main.rs - spotlight", "Inbox - Mail", "README.md - notes"]);
    let row = launcher.screen().list().results[1].clone();
    assert_eq!(row.subtitle, "Outlook");
    assert_eq!(row.icon, Some(Icon::File { path: r"C:\Program Files\Outlook\Outlook.exe".into() }));
}

#[test]
fn typing_filters_by_title_and_by_app_name() {
    assert_eq!(switcher("inbox").titles(), ["Inbox - Mail"]);
    assert_eq!(switcher("visual studio").titles(), ["main.rs - spotlight", "README.md - notes"]);
}

#[test]
fn enter_hides_the_launcher_then_brings_the_window_forward() {
    let mut launcher = switcher("readme");

    launcher.press(Key::Enter);

    assert_eq!(changed(&launcher), [(13, WindowChange::Focus)]);
    let hidden = launcher.effects().iter().position(|e| *e == Effect::Hide { give_focus_back: false });
    let focused = launcher.effects().iter().position(|e| matches!(e, Effect::Window { .. }));
    assert!(hidden.is_some() && hidden < focused, "{:?}", launcher.effects());
}

#[test]
fn ctrl_enter_closes_the_window() {
    let mut launcher = switcher("inbox");

    launcher.press_shortcut(Shortcut::ctrl("Enter"));

    assert_eq!(changed(&launcher), [(12, WindowChange::Close)]);
}

#[test]
fn quit_app_closes_every_window_of_that_app() {
    let mut launcher = switcher("main.rs");
    assert_eq!(selected_title(&launcher), "main.rs - spotlight");

    launcher.press_shortcut(Shortcut::ctrl_shift("Q"));

    assert_eq!(changed(&launcher), [(11, WindowChange::Close), (13, WindowChange::Close)]);
}

#[test]
fn windows_are_not_root_search_results() {
    let mut launcher = launcher_plus(desktop_plugins(desktop().shared()));
    launcher.hotkey();

    launcher.type_over("inbox");

    assert!(launcher.titles().is_empty(), "{:?}", launcher.titles());
}

#[test]
fn quit_app_on_a_window_whose_process_is_unknown_closes_only_that_window() {
    let desktop = desktop();
    for id in [21, 22] {
        let title = format!("Store app {id}");
        desktop.state().windows.push(OpenWindow { id, title, app: "Store".into(), exe: None, process: None });
    }
    let mut launcher = launcher_plus(desktop_plugins(desktop.shared()));
    launcher.hotkey();
    launcher.type_over("w store app 21");

    launcher.press_shortcut(Shortcut::ctrl_shift("Q"));

    assert_eq!(changed(&launcher), [(21, WindowChange::Close)]);
}
