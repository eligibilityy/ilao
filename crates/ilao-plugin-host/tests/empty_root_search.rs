mod common;

use std::time::Duration;

use common::{FakeCatalog, launcher_plus, launcher_with, run};
use ilao_core::{
    Effect, Key,
    protocol::{CommandSpec, Manifest, Plugin},
    testing::Harness,
};

fn sections(launcher: &Harness) -> Vec<(String, Vec<String>)> {
    let list = launcher.screen().root_search().clone();
    let mut sections: Vec<(String, Vec<String>)> = vec![];
    for (i, row) in list.results.iter().enumerate() {
        if let Some(section) = list.sections.iter().find(|s| s.start == i) {
            sections.push((section.title.clone(), vec![]));
        }
        sections.last_mut().expect("every row is under a heading").1.push(row.title.clone());
    }
    sections
}

fn titles(titles: &[&str]) -> Vec<String> {
    titles.iter().map(|t| t.to_string()).collect()
}

const COMMANDS: &[&str] = &[
    "Check for Updates",
    "Open Plugins Folder",
    "Open Settings",
    "Open Themes Folder",
    "Quit ilao",
    "Set Up ilao",
    "Store",
    "Switch Theme",
    "Timers",
];

#[test]
fn with_nothing_picked_yet_it_lists_every_command_then_every_app_alphabetically() {
    let mut launcher = launcher_with(FakeCatalog::with(&["Paint", "Calculator", "notepad"]));

    launcher.hotkey();

    assert_eq!(
        sections(&launcher),
        [("Commands".into(), titles(COMMANDS)), ("Apps".into(), titles(&["Calculator", "notepad", "Paint"]))]
    );
}

#[test]
fn recent_shows_at_most_five_picks_and_commands_skip_the_ones_already_there() {
    let apps = ["A1", "A2", "A3", "A4", "A5"];
    let mut launcher = launcher_with(FakeCatalog::with(&apps));
    pick(&mut launcher, "open themes folder");
    for app in apps {
        pick(&mut launcher, app);
    }

    launcher.hotkey();

    let shown = sections(&launcher);
    assert_eq!(shown[0], ("Recent".into(), titles(&["A5", "A4", "A3", "A2", "A1"])));
    assert_eq!(
        shown[1],
        (
            "Commands".into(),
            titles(&[
                "Open Themes Folder",
                "Check for Updates",
                "Open Plugins Folder",
                "Open Settings",
                "Quit ilao",
                "Set Up ilao",
                "Store",
                "Switch Theme",
                "Timers"
            ])
        )
    );

    launcher.hotkey();
    pick(&mut launcher, "open themes folder");
    launcher.hotkey();

    let shown = sections(&launcher);
    assert_eq!(shown[0], ("Recent".into(), titles(&["Open Themes Folder", "A5", "A4", "A3", "A2"])));
    assert_eq!(
        shown[1],
        (
            "Commands".into(),
            titles(&[
                "Check for Updates",
                "Open Plugins Folder",
                "Open Settings",
                "Quit ilao",
                "Set Up ilao",
                "Store",
                "Switch Theme",
                "Timers"
            ])
        )
    );
}

#[test]
fn apps_skip_the_ones_already_under_recent() {
    let mut launcher = launcher_with(FakeCatalog::with(&["Paint", "Notepad"]));
    pick(&mut launcher, "paint");

    launcher.hotkey();

    let shown = sections(&launcher);
    assert_eq!(shown[0], ("Recent".into(), titles(&["Paint"])));
    assert_eq!(shown.last().unwrap(), &("Apps".into(), titles(&["Notepad"])));
}

#[test]
fn the_hotkey_then_enter_still_runs_the_most_recent_pick() {
    let mut launcher = launcher_with(FakeCatalog::with(&["Paint", "Notepad"]));
    pick(&mut launcher, "notepad");
    pick(&mut launcher, "paint");

    run(&mut launcher, "");

    let launched: Vec<&Effect> = launcher.effects().iter().filter(|e| matches!(e, Effect::LaunchApp { .. })).collect();
    assert_eq!(launched.last(), Some(&&Effect::LaunchApp { id: "paint.app".into() }));
}

struct Clipboard;

impl Plugin for Clipboard {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: "clipboard".into(),
            name: "Clipboard History".into(),
            commands: vec![CommandSpec::new("search", "Search Clipboard").view("clip")],
            ..Manifest::default()
        }
    }
}

#[test]
fn each_command_row_shows_its_plugin_and_keyword() {
    let mut launcher = launcher_plus(vec![Box::new(Clipboard)]);

    launcher.hotkey();

    let list = launcher.screen().root_search().clone();
    let row = list.results.iter().find(|r| r.title == "Search Clipboard").expect("listed under Commands");
    assert_eq!((row.subtitle.as_str(), row.keyword.as_deref()), ("Clipboard History", Some("clip")));
}

#[test]
fn typing_replaces_the_sections_with_one_ranked_list() {
    let mut launcher = launcher_with(FakeCatalog::with(&["Paint", "Notepad"]));
    launcher.hotkey();

    launcher.type_text("paint");

    assert_eq!(sections(&launcher), [("Results".into(), titles(&["Paint"]))]);
}

#[test]
fn the_arrow_keys_move_from_one_section_into_the_next() {
    let mut launcher = launcher_with(FakeCatalog::with(&["Paint"]));
    launcher.hotkey();
    for _ in COMMANDS {
        launcher.press(Key::Down);
    }

    let list = launcher.screen().root_search().clone();
    assert_eq!(list.results[list.selected.unwrap()].title, "Paint");
}

fn pick(launcher: &mut Harness, query: &str) {
    run(launcher, query);
    if launcher.screen().visible {
        launcher.hotkey();
    }
    launcher.advance(Duration::from_secs(1));
}
