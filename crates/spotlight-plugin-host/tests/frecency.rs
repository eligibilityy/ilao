//! Frecency: what the person picks often and recently rises to the top of Root
//! Search, across all Plugins, and is remembered across restarts.

mod common;

use std::time::Duration;

use common::{FakeCatalog, launcher_plus, launcher_with, run};
use spotlight_core::{
    Key, ResultRow,
    protocol::{CommandSpec, Manifest, Plugin},
    testing::Harness,
};
use spotlight_plugin_host::builtin_plugins;

/// Open the launcher, type `query` and read the Results' titles, then clear the
/// query and close it again.
fn search(launcher: &mut Harness, query: &str) -> Vec<String> {
    search_rows(launcher, query).into_iter().map(|row| row.title).collect()
}

/// Like [`search`], for whole Result rows.
fn search_rows(launcher: &mut Harness, query: &str) -> Vec<ResultRow> {
    launcher.hotkey();
    launcher.type_over(query);
    let rows = launcher.screen().root_search().results.clone();
    launcher.type_over("");
    launcher.hotkey();
    rows
}

#[test]
fn of_two_equally_good_matches_the_one_picked_ranks_first() {
    let mut launcher = launcher_with(FakeCatalog::with(&["Paint", "Paint 3D"]));
    assert_eq!(search(&mut launcher, "pa"), ["Paint", "Paint 3D"]); // shorter title first

    run(&mut launcher, "paint 3d");

    assert_eq!(search(&mut launcher, "pa"), ["Paint 3D", "Paint"]);
}

/// Open the launcher, type `query`, move down to the Result titled `title` and run it.
fn pick(launcher: &mut Harness, query: &str, title: &str) {
    pick_where(launcher, query, |row| row.title == title);
}

/// Open the launcher, type `query`, move down to the first Result that `is_it` and
/// run it. Closes the launcher if running it didn't.
fn pick_where(launcher: &mut Harness, query: &str, is_it: impl Fn(&ResultRow) -> bool) {
    launcher.hotkey();
    launcher.type_over(query);
    let at = launcher.screen().root_search().results.iter().position(is_it).expect("on screen");
    for _ in 0..at {
        launcher.press(Key::Down);
    }
    launcher.press(Key::Enter);
    if launcher.screen().visible {
        launcher.hotkey(); // a Command with nothing to show leaves the launcher open
    }
}

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

#[test]
fn picked_often_long_ago_decays_below_picked_once_recently() {
    let mut launcher = launcher_with(FakeCatalog::with(&["Paint", "Paint 3D"]));
    for _ in 0..10 {
        run(&mut launcher, "paint 3d");
    }
    launcher.advance(60 * DAY);

    pick(&mut launcher, "pa", "Paint");

    assert_eq!(search(&mut launcher, "pa"), ["Paint", "Paint 3D"]);
}

#[test]
fn an_empty_root_search_shows_the_most_frecent_first() {
    let mut launcher = launcher_with(FakeCatalog::with(&["Paint", "Paint 3D"]));
    for _ in 0..3 {
        pick(&mut launcher, "paint", "Paint");
    }
    pick(&mut launcher, "paint", "Paint 3D"); // the most recent, but picked less often

    launcher.hotkey();

    assert_eq!(launcher.titles(), ["Paint", "Paint 3D"]);
}

#[test]
fn quitting_is_never_remembered() {
    // Otherwise, after a restart, Alt+Space then Enter would quit again.
    let mut launcher = launcher_with(FakeCatalog::with(&["Paint"]));
    run(&mut launcher, "paint");
    run(&mut launcher, "quit");

    launcher.hotkey();

    assert_eq!(launcher.titles(), ["Paint"]);
}

#[test]
fn frecency_survives_a_restart() {
    let catalog = FakeCatalog::with(&["Paint", "Paint 3D"]);
    let mut launcher = launcher_with(catalog.clone());
    run(&mut launcher, "paint 3d");

    let mut launcher = launcher.restart(builtin_plugins(Box::new(catalog)));

    launcher.hotkey();
    assert_eq!(launcher.titles(), ["Paint 3D"]);
    launcher.type_over("pa");
    assert_eq!(launcher.titles(), ["Paint 3D", "Paint"]);
}

#[test]
fn a_result_not_picked_for_months_is_forgotten() {
    let mut launcher = launcher_with(FakeCatalog::with(&["Paint", "Paint 3D"]));
    run(&mut launcher, "paint");
    launcher.advance(90 * DAY);

    run(&mut launcher, "paint 3d");

    launcher.hotkey();
    assert_eq!(launcher.titles(), ["Paint 3D"]);
}

/// A Plugin with one Command, titled like an App in the Start menu.
struct Brushes;

impl Plugin for Brushes {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: "brushes".into(),
            name: "Brushes".into(),
            commands: vec![CommandSpec { id: "voice".into(), title: "Voice Recorder".into() }],
            root_search: false,
        }
    }
}

#[test]
fn commands_and_apps_rank_by_frecency_alike() {
    // The usual Start menu has an App called "Voice Recorder" too: the two match equally.
    let mut launcher = launcher_plus(vec![Box::new(Brushes)]);
    let top_subtitle = |launcher: &mut Harness| search_rows(launcher, "voice")[0].subtitle.clone();
    assert_eq!(top_subtitle(&mut launcher), "App");

    pick_where(&mut launcher, "voice", |row| row.subtitle == "Brushes");
    assert_eq!(top_subtitle(&mut launcher), "Brushes");

    pick_where(&mut launcher, "voice", |row| row.subtitle == "App");
    pick_where(&mut launcher, "voice", |row| row.subtitle == "App");
    assert_eq!(top_subtitle(&mut launcher), "App");
}

#[test]
fn a_calculator_answer_stays_on_top_of_a_favorite_app() {
    let mut launcher = launcher_with(FakeCatalog::with(&["Pocket 1+1 Tutor"]));
    for _ in 0..10 {
        run(&mut launcher, "pocket");
    }

    assert_eq!(search(&mut launcher, "1+1"), ["2", "Pocket 1+1 Tutor"]);
}

#[test]
fn a_result_not_picked_for_months_is_forgotten_even_if_nothing_else_is_picked() {
    let mut launcher = launcher_with(FakeCatalog::with(&["Paint"]));
    run(&mut launcher, "paint");
    launcher.advance(90 * DAY);

    launcher.hotkey();

    assert_eq!(launcher.titles(), Vec::<String>::new());
}

#[test]
fn a_favorite_does_not_beat_a_much_better_match() {
    let mut launcher = launcher_with(FakeCatalog::with(&["Paint", "Spain Travel Guide"]));
    for _ in 0..30 {
        run(&mut launcher, "spain");
        launcher.advance(DAY);
    }

    assert_eq!(search(&mut launcher, "paint")[0], "Paint");
}

#[test]
fn a_favorite_does_not_beat_typing_another_apps_initials() {
    let mut launcher = launcher_with(FakeCatalog::with(&["Visual Studio Code", "VSCodium"]));
    for _ in 0..30 {
        run(&mut launcher, "vscodium");
        launcher.advance(DAY);
    }

    assert_eq!(search(&mut launcher, "vsc")[0], "Visual Studio Code");
}
