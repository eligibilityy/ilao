mod common;

use common::{AppData, launcher_with_builtins, run};
use ilao_core::{Color, Effect, Icon, Key, Layout, Shortcut, testing::Harness};

const BLUE: &str = "#3e63dd";
const RED: &str = "#e5484d";
const PICK: &str = "Pick Color";
const PICKED: &str = "Picked Colors";

fn color(hex: &str) -> Color {
    hex.parse().unwrap()
}

fn pick(launcher: &mut Harness, hex: &str) {
    run_command(launcher, PICK);
    launcher.color_picked(Some(color(hex)));
}

fn run_command(launcher: &mut Harness, title: &str) {
    if launcher.screen().visible {
        launcher.hotkey();
    }
    run(launcher, title);
}

fn picks_started(launcher: &Harness) -> usize {
    launcher.effects().iter().filter(|e| **e == Effect::PickColor).count()
}

fn copied(launcher: &Harness) -> Option<&str> {
    launcher.effects().iter().rev().find_map(|e| match e {
        Effect::CopyToClipboard { text } => Some(text.as_str()),
        _ => None,
    })
}

fn copy_as(launcher: &mut Harness, format: &str) {
    launcher.settings_file(&format!(r#"{{ "plugins": {{ "color-picker": {{ "format": "{format}" }} }} }}"#));
}

fn run_action(launcher: &mut Harness, title: &str) {
    launcher.press_shortcut(Shortcut::ctrl("K"));
    launcher.type_text(title);
    launcher.press(Key::Enter);
}

#[test]
fn pick_color_hides_the_launcher_before_the_magnifier_shows() {
    let mut launcher = launcher_with_builtins();

    run(&mut launcher, PICK);

    let hidden = launcher.effects().iter().position(|e| matches!(e, Effect::Hide { .. }));
    let picking = launcher.effects().iter().position(|e| *e == Effect::PickColor);
    assert!(hidden.is_some() && hidden < picking, "{:?}", launcher.effects());
    assert!(!launcher.screen().visible);
}

#[test]
fn the_picked_colour_is_copied_at_once() {
    let mut launcher = launcher_with_builtins();

    pick(&mut launcher, BLUE);

    assert_eq!(copied(&launcher), Some("#3E63DD"));
    assert_eq!(launcher.effects().last(), Some(&Effect::hud("Copied #3E63DD")));
}

#[test]
fn it_is_copied_the_way_the_settings_say() {
    for (format, text) in [("rgb", "rgb(62, 99, 221)"), ("hsl", "hsl(226, 70%, 55%)")] {
        let mut launcher = launcher_with_builtins();
        copy_as(&mut launcher, format);

        pick(&mut launcher, BLUE);

        assert_eq!(copied(&launcher), Some(text));
    }
}

#[test]
fn greys_and_every_side_of_the_colour_wheel_have_an_hsl() {
    for (hex, text) in [
        ("#000000", "hsl(0, 0%, 0%)"),
        ("#ffffff", "hsl(0, 0%, 100%)"),
        ("#808080", "hsl(0, 0%, 50%)"),
        ("#ff0000", "hsl(0, 100%, 50%)"),
        ("#00ff00", "hsl(120, 100%, 50%)"),
        ("#ff00ff", "hsl(300, 100%, 50%)"),
        ("#ff0001", "hsl(0, 100%, 50%)"),
    ] {
        let mut launcher = launcher_with_builtins();
        copy_as(&mut launcher, "hsl");
        pick(&mut launcher, hex);
        assert_eq!(copied(&launcher), Some(text), "{hex}");
    }
}

#[test]
fn cancelling_copies_and_keeps_nothing() {
    let mut launcher = launcher_with_builtins();
    run(&mut launcher, PICK);

    launcher.color_picked(None);

    assert_eq!(copied(&launcher), None);
    assert!(!launcher.effects().iter().any(|e| matches!(e, Effect::Hud { .. })));
    run_command(&mut launcher, PICKED);
    assert!(launcher.titles().is_empty());
}

#[test]
fn only_one_magnifier_shows_at_a_time() {
    let mut launcher = launcher_with_builtins();
    run(&mut launcher, PICK);
    run_command(&mut launcher, PICK);
    assert_eq!(picks_started(&launcher), 1);

    launcher.color_picked(None);
    run_command(&mut launcher, PICK);

    assert_eq!(picks_started(&launcher), 2);
}

#[test]
fn picked_colors_shows_each_colour_once_newest_first() {
    let mut launcher = launcher_with_builtins();
    for hex in [BLUE, RED, BLUE] {
        pick(&mut launcher, hex);
    }

    run_command(&mut launcher, PICKED);

    let list = launcher.screen().list().clone();
    assert!(matches!(list.layout, Layout::Grid { .. }));
    assert_eq!(launcher.titles(), ["#3E63DD", "#E5484D"]);
    assert_eq!(list.results[0].icon, Some(Icon::Color { color: color(BLUE) }));
}

#[test]
fn a_picked_colour_can_be_copied_again_in_any_format() {
    for (title, text) in
        [("Copy to Clipboard", "#E5484D"), ("Copy as RGB", "rgb(229, 72, 77)"), ("Copy as HSL", "hsl(358, 75%, 59%)")]
    {
        let mut launcher = launcher_with_builtins();
        pick(&mut launcher, RED);
        pick(&mut launcher, BLUE);
        run_command(&mut launcher, PICKED);
        launcher.press(Key::Right);

        run_action(&mut launcher, title);

        assert_eq!(copied(&launcher), Some(text));
        assert_eq!(launcher.effects().last(), Some(&Effect::hud(&format!("Copied {text}"))));
    }
}

#[test]
fn a_picked_colour_can_be_pasted() {
    let mut launcher = launcher_with_builtins();
    pick(&mut launcher, RED);
    run_command(&mut launcher, PICKED);

    launcher.press_shortcut(Shortcut::ctrl("Enter"));

    assert!(launcher.effects().contains(&Effect::Paste { text: "#E5484D".into() }));
}

#[test]
fn a_colour_is_found_by_any_of_its_formats() {
    let mut launcher = launcher_with_builtins();
    pick(&mut launcher, RED);
    pick(&mut launcher, BLUE);
    run_command(&mut launcher, PICKED);

    for typed in ["3e63", "rgb(62", "hsl(226"] {
        launcher.type_over(typed);
        assert_eq!(launcher.titles(), ["#3E63DD"], "{typed}");
    }
}

#[test]
fn a_colour_can_be_removed_and_so_can_all() {
    let mut launcher = launcher_with_builtins();
    for hex in ["#111111", RED, BLUE] {
        pick(&mut launcher, hex);
    }
    run_command(&mut launcher, PICKED);

    run_action(&mut launcher, "Remove Color");
    assert_eq!(launcher.titles(), ["#E5484D", "#111111"]);

    run_action(&mut launcher, "Remove All Colors");
    assert!(launcher.screen().confirmation.is_some());
    launcher.press(Key::Enter);
    assert!(launcher.titles().is_empty());
}

#[test]
fn with_no_picked_colours_enter_picks_one() {
    let mut launcher = launcher_with_builtins();
    run(&mut launcher, PICKED);
    assert_eq!(launcher.screen().list().empty.as_ref().unwrap().title, "No colors picked yet");

    launcher.press(Key::Enter);

    assert_eq!(picks_started(&launcher), 1);
}

#[test]
fn the_last_hundred_colours_are_kept_across_restarts() {
    let data = AppData::new("picked-colors");
    let (mut launcher, _) = data.start();
    for n in 0..101 {
        pick(&mut launcher, &format!("#0000{n:02x}"));
    }

    let (mut launcher, _) = data.start();
    run_command(&mut launcher, PICKED);

    let titles = launcher.titles();
    assert_eq!((titles.len(), titles[0].as_str(), titles[99].as_str()), (100, "#000064", "#000001"));
}

#[test]
fn a_colour_picked_after_the_plugin_was_turned_off_is_dropped() {
    let mut launcher = launcher_with_builtins();
    run(&mut launcher, PICK);
    launcher.settings_file(r#"{ "disabled": ["color-picker"] }"#);

    launcher.color_picked(Some(color(BLUE)));

    assert_eq!(copied(&launcher), None);
}
