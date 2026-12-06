mod common;

use common::{FakeDesktop, launcher_plus, run};
use spotlight_core::{Effect, Icon, Key, Shortcut, Target, WindowChange, testing::Harness};
use spotlight_plugin_host::{OpenWindow, desktop_plugins};

fn quit_apps() -> Harness {
    let desktop = FakeDesktop::with_windows(&[
        (11, "main.rs - spotlight", "Visual Studio Code", 100),
        (12, "Inbox - Mail", "Outlook", 200),
        (13, "README.md - notes", "Visual Studio Code", 100),
    ]);
    desktop.state().windows.push(OpenWindow {
        id: 14,
        title: "Photos".into(),
        app: "Application Frame Host".into(),
        exe: None,
        process: None,
    });
    let mut launcher = launcher_plus(desktop_plugins(desktop.shared()));
    run(&mut launcher, "quit apps");
    launcher
}

fn select(launcher: &mut Harness, title: &str) {
    let at = launcher.titles().iter().position(|t| t == title).expect("listed");
    launcher.point_at(Target::Result(at));
}

fn closed(launcher: &Harness) -> Vec<u64> {
    let effects = launcher.effects().iter();
    effects
        .filter_map(|e| match e {
            Effect::Window { window, change: WindowChange::Close } => Some(*window),
            _ => None,
        })
        .collect()
}

fn ended(launcher: &Harness) -> Vec<u32> {
    let effects = launcher.effects().iter();
    effects.filter_map(|e| if let Effect::EndProcess { process } = e { Some(*process) } else { None }).collect()
}

#[test]
fn lists_each_running_app_with_how_many_windows_it_has() {
    let launcher = quit_apps();

    let rows = launcher.screen().list().results.clone();
    let shown: Vec<(&str, &str)> = rows.iter().map(|r| (r.title.as_str(), r.subtitle.as_str())).collect();
    assert_eq!(shown, [("Visual Studio Code", "2 windows"), ("Outlook", "1 window")]);
    assert_eq!(rows[1].icon, Some(Icon::File { path: r"C:\Program Files\Outlook\Outlook.exe".into() }));
}

#[test]
fn enter_asks_every_window_of_the_app_to_close() {
    let mut launcher = quit_apps();

    launcher.press(Key::Enter);

    assert_eq!(closed(&launcher), [11, 13]);
    assert!(ended(&launcher).is_empty());
}

#[test]
fn force_quit_asks_first_then_ends_the_process() {
    let mut launcher = quit_apps();
    select(&mut launcher, "Outlook");

    launcher.press_shortcut(Shortcut::ctrl("Enter"));
    assert!(launcher.screen().confirmation.is_some());
    assert!(ended(&launcher).is_empty());

    launcher.press(Key::Enter);

    assert_eq!(ended(&launcher), [200]);
}

#[test]
fn cancelling_force_quit_does_nothing() {
    let mut launcher = quit_apps();
    launcher.press_shortcut(Shortcut::ctrl("Enter"));

    launcher.press(Key::Escape);

    assert!(launcher.screen().confirmation.is_none());
    assert!(ended(&launcher).is_empty() && closed(&launcher).is_empty());
}

#[test]
fn a_window_whose_process_is_unknown_is_not_listed() {
    let launcher = quit_apps();

    assert!(!launcher.titles().contains(&"Application Frame Host".to_string()), "{:?}", launcher.titles());
}
