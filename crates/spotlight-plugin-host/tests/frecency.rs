//! Frecency: what the person picks often and recently rises to the top of Root
//! Search, across all Plugins, and is remembered across restarts.

mod common;

use std::time::Duration;

use common::{FakeCatalog, launcher_plus, launcher_with, run};
use spotlight_core::{
    Key,
    protocol::{CommandSpec, Manifest, Plugin},
    testing::Harness,
};
use spotlight_plugin_host::builtin_plugins;

/// Open the launcher, type `query` and read the Results, then clear the query and
/// close it again.
fn search(launcher: &mut Harness, query: &str) -> Vec<String> {
    launcher.hotkey();
    launcher.type_over(query);
    let titles = launcher.titles();
    launcher.type_over("");
    launcher.hotkey();
    titles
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
fn an_empty_root_search_shows_the_most_used_first() {
    let mut launcher = launcher_with(FakeCatalog::with(&["Paint", "Paint 3D"]));
    for _ in 0..3 {
        pick(&mut launcher, "paint", "Paint");
    }
    pick(&mut launcher, "paint", "Paint 3D"); // the most recent, but used less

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
    let top_subtitle = |launcher: &mut Harness| {
        launcher.hotkey();
        launcher.type_over("voice");
        let subtitle = launcher.screen().root_search().results[0].subtitle.clone();
        launcher.type_over("");
        launcher.hotkey();
        subtitle
    };
    assert_eq!(top_subtitle(&mut launcher), "App");

    pick_subtitled(&mut launcher, "voice", "Brushes");
    assert_eq!(top_subtitle(&mut launcher), "Brushes");

    pick_subtitled(&mut launcher, "voice", "App");
    pick_subtitled(&mut launcher, "voice", "App");
    assert_eq!(top_subtitle(&mut launcher), "App");
}

/// Like [`pick`], for the Result with this subtitle (two share a title here).
fn pick_subtitled(launcher: &mut Harness, query: &str, subtitle: &str) {
    launcher.hotkey();
    launcher.type_over(query);
    let screen = launcher.screen();
    let at = screen.root_search().results.iter().position(|r| r.subtitle == subtitle).expect("on screen");
    for _ in 0..at {
        launcher.press(Key::Down);
    }
    launcher.press(Key::Enter);
    if launcher.screen().visible {
        launcher.hotkey(); // a Command with nothing to show leaves the launcher open
    }
}

#[test]
fn a_calculator_answer_stays_on_top_of_a_favorite_app() {
    let mut launcher = launcher_with(FakeCatalog::with(&["Pocket 1+1 Tutor"]));
    for _ in 0..10 {
        run(&mut launcher, "pocket");
    }

    assert_eq!(search(&mut launcher, "1+1"), ["2", "Pocket 1+1 Tutor"]);
}
