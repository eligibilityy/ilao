mod common;

use std::time::Duration;

use common::{FakeCatalog, launcher_with, run};
use spotlight_core::{Key, testing::Harness};
use spotlight_plugin_host::rust_plugins;

fn search(launcher: &mut Harness, query: &str) -> Vec<String> {
    launcher.hotkey();
    launcher.type_over(query);
    let titles = launcher.titles();
    launcher.type_over("");
    launcher.hotkey();
    titles
}

fn run_times(launcher: &mut Harness, query: &str, times: usize) {
    for _ in 0..times {
        run(launcher, query);
    }
}

fn pick(launcher: &mut Harness, query: &str, title: &str) {
    launcher.hotkey();
    launcher.type_over(query);
    let at = launcher.titles().iter().position(|t| t == title).expect("on screen");
    for _ in 0..at {
        launcher.press(Key::Down);
    }
    launcher.press(Key::Enter);
}

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

#[test]
fn an_exact_title_beats_a_more_used_row_that_only_starts_with_it() {
    let mut launcher = launcher_with(FakeCatalog::with(&["Paint", "Paint 3D"]));
    run_times(&mut launcher, "paint 3d", 10);

    assert_eq!(search(&mut launcher, "paint"), ["Paint", "Paint 3D"]);
}

#[test]
fn rows_that_both_start_a_word_with_the_query_are_ordered_by_use() {
    let mut launcher = launcher_with(FakeCatalog::with(&["Code Runner", "Visual Studio Code"]));
    run_times(&mut launcher, "visual", 1);

    assert_eq!(search(&mut launcher, "code"), ["Visual Studio Code", "Code Runner"]);
}

#[test]
fn a_word_start_beats_a_scattered_match_however_often_it_was_used() {
    let mut launcher = launcher_with(FakeCatalog::with(&["Tetris Remake", "Windows Terminal"]));
    run_times(&mut launcher, "tetris", 30);

    assert_eq!(search(&mut launcher, "term")[0], "Windows Terminal");
}

#[test]
fn typing_a_query_you_picked_a_row_with_puts_that_row_first() {
    let mut launcher = launcher_with(FakeCatalog::with(&["Paint", "Paint 3D"]));
    pick(&mut launcher, "paint", "Paint 3D");

    assert_eq!(search(&mut launcher, "paint"), ["Paint 3D", "Paint"]);
}

#[test]
fn starting_a_query_you_used_before_beats_another_rows_initials() {
    let mut launcher = launcher_with(FakeCatalog::with(&["Visual Studio Code", "VSCodium"]));
    run(&mut launcher, "vscodium");

    assert_eq!(search(&mut launcher, "vsc")[0], "VSCodium");
}

#[test]
fn rows_remembered_for_the_same_query_are_ordered_by_use() {
    let mut launcher = launcher_with(FakeCatalog::with(&["Notepad", "Notes"]));
    pick(&mut launcher, "no", "Notes");
    pick(&mut launcher, "no", "Notepad");
    pick(&mut launcher, "no", "Notepad");

    assert_eq!(search(&mut launcher, "no")[..2], ["Notepad", "Notes"]);
}

#[test]
fn remembered_queries_survive_a_restart() {
    let catalog = FakeCatalog::with(&["Paint", "Paint 3D"]);
    let mut launcher = launcher_with(catalog.clone());
    pick(&mut launcher, "paint", "Paint 3D");

    let mut launcher = launcher.restart(rust_plugins(Box::new(catalog)));

    assert_eq!(search(&mut launcher, "paint"), ["Paint 3D", "Paint"]);
}

#[test]
fn a_remembered_query_is_forgotten_with_its_rows_use() {
    let mut launcher = launcher_with(FakeCatalog::with(&["Paint", "Paint 3D"]));
    pick(&mut launcher, "paint", "Paint 3D");
    launcher.advance(90 * DAY);

    assert_eq!(search(&mut launcher, "paint"), ["Paint", "Paint 3D"]);
}
