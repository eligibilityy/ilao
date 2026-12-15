mod common;

use std::time::Duration;

use common::{FakeCatalog, launcher_plus, launcher_with, run};
use ilao_core::{
    Key,
    protocol::{CommandSpec, Manifest, Plugin},
    testing::Harness,
};
use ilao_plugin_host::rust_plugins;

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
    if launcher.screen().visible {
        launcher.hotkey();
    }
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
    let mut launcher = launcher_with(FakeCatalog::with(&["No", "Notepad", "Notes"]));
    pick(&mut launcher, "no", "Notes");
    pick(&mut launcher, "no", "Notepad");
    pick(&mut launcher, "no", "Notepad");

    assert_eq!(search(&mut launcher, "no")[..3], ["Notepad", "Notes", "No"]);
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

struct Commands(&'static str, &'static [&'static str]);

impl Plugin for Commands {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: self.0.to_lowercase(),
            name: self.0.into(),
            commands: self.1.iter().map(|title| CommandSpec::new(&title.to_lowercase(), title)).collect(),
            ..Manifest::default()
        }
    }
}

fn listed_commands(launcher: &mut Harness, of: &[&str]) -> Vec<String> {
    launcher.hotkey();
    let list = launcher.screen().root_search().clone();
    launcher.hotkey();
    let at = list.sections.iter().position(|s| s.title == "Commands").expect("a Commands section");
    let end = list.sections.get(at + 1).map_or(list.results.len(), |s| s.start);
    list.results[list.sections[at].start..end]
        .iter()
        .map(|r| r.title.clone())
        .filter(|t| of.contains(&t.as_str()))
        .collect()
}

#[test]
fn with_nothing_typed_commands_are_grouped_by_plugin_in_order_of_plugin_name() {
    let mut launcher =
        launcher_plus(vec![Box::new(Commands("Zebra", &["Alpha", "Beta"])), Box::new(Commands("Aardvark", &["Zulu"]))]);

    assert_eq!(listed_commands(&mut launcher, &["Alpha", "Beta", "Zulu"]), ["Zulu", "Alpha", "Beta"]);
}

#[test]
fn with_nothing_typed_a_plugins_used_commands_come_first() {
    const FILLERS: [&str; 5] = ["Filler One", "Filler Two", "Filler Three", "Filler Four", "Filler Five"];
    let mut launcher =
        launcher_plus(vec![Box::new(Commands("Zebra", &["Alpha", "Beta"])), Box::new(Commands("Filler", &FILLERS))]);
    for filler in FILLERS {
        pick(&mut launcher, filler, filler);
        pick(&mut launcher, filler, filler);
    }
    pick(&mut launcher, "beta", "Beta");

    assert_eq!(listed_commands(&mut launcher, &["Alpha", "Beta"]), ["Beta", "Alpha"]);
}

#[test]
fn a_query_whose_letters_are_scattered_through_a_title_does_not_show_it() {
    let mut launcher = launcher_with(FakeCatalog::with(&["Computer Management", "Windows Terminal"]));

    assert_eq!(search(&mut launcher, "term"), ["Windows Terminal"]);
}

#[test]
fn close_fuzzy_matches_are_still_shown() {
    let mut launcher = launcher_with(FakeCatalog::with(&["OneNote", "Disk Cleanup", "PowerShell 7", "Git CMD"]));

    assert_eq!(search(&mut launcher, "note"), ["OneNote"]);
    assert_eq!(search(&mut launcher, "disc"), ["Disk Cleanup"]);
    assert_eq!(search(&mut launcher, "ps"), ["PowerShell 7"]);
    assert_eq!(search(&mut launcher, "gcm"), ["Git CMD"]);
}

#[test]
fn a_title_with_a_combining_accent_is_judged_by_its_own_letters() {
    let mut launcher = launcher_with(FakeCatalog::with(&["Cafe\u{301} Bar"]));

    assert_eq!(search(&mut launcher, "cbar"), ["Cafe\u{301} Bar"]);
}

#[test]
fn a_capital_inside_a_word_starts_a_word() {
    let mut launcher = launcher_with(FakeCatalog::with(&["PowerShell", "Seashell Lamp"]));
    run_times(&mut launcher, "seashell", 10);

    assert_eq!(search(&mut launcher, "shell"), ["PowerShell", "Seashell Lamp"]);
}

fn with_github(apps: &[&str]) -> Harness {
    let mut plugins = rust_plugins(Box::new(FakeCatalog::with(apps)));
    plugins.push(Box::new(Commands("GitHub", &["My Issues", "Create Issue", "My Repositories"])));
    Harness::new(plugins)
}

#[test]
fn a_plugins_name_finds_its_commands_below_titles_that_match() {
    let mut launcher = with_github(&["GitHub Desktop"]);

    for query in ["github", "GIT", "hub"] {
        let found = ["GitHub Desktop", "My Issues", "Create Issue", "My Repositories"];
        assert_eq!(search(&mut launcher, query), found, "{query}");
    }
}

#[test]
fn a_plugins_name_and_part_of_a_title_find_that_command() {
    let mut launcher = with_github(&[]);

    assert_eq!(search(&mut launcher, "github iss"), ["My Issues", "Create Issue"]);
    assert_eq!(search(&mut launcher, "repo github"), ["My Repositories"]);
    assert_eq!(search(&mut launcher, "github nothing"), [] as [String; 0]);
}

#[test]
fn fewer_than_three_letters_of_a_plugins_name_find_nothing() {
    let mut launcher = with_github(&[]);

    let found = search(&mut launcher, "gi");
    assert!(!found.iter().any(|title| title == "My Issues"), "{found:?}");
}

#[test]
fn a_command_picked_by_its_plugins_name_comes_first_the_next_time() {
    let mut launcher = with_github(&["GitHub Desktop"]);
    pick(&mut launcher, "github", "My Repositories");

    assert_eq!(search(&mut launcher, "github")[0], "My Repositories");
}
