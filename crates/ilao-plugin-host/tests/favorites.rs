mod common;

use std::time::Duration;

use common::{
    FakeCatalog, FakeDesktop, FakeFiles, NoFiles, START_MENU, launcher_with, launcher_with_builtins, plugin_inbox,
    wait_until,
};
use ilao_core::{Effect, Icon, KEEP_PLACE_FOR, Key, Shortcut, Symbol, Toast, protocol::FieldValue, testing::Harness};
use ilao_plugin_host::builtin_plugins;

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

fn section(launcher: &Harness, title: &str) -> Vec<String> {
    sections(launcher).into_iter().find(|(t, _)| t == title).map(|(_, rows)| rows).unwrap_or_default()
}

fn favorite(launcher: &mut Harness, query: &str) {
    launcher.type_over(query);
    launcher.press_shortcut(Shortcut::ctrl_shift("F"));
}

fn reopened(launcher: &mut Harness) {
    if launcher.screen().visible {
        launcher.hotkey();
    }
    launcher.advance(KEEP_PLACE_FOR + Duration::from_secs(1));
    launcher.hotkey();
}

const APPS: &[&str] = &["Calculator", "Notepad", "Paint"];

#[test]
fn ctrl_shift_f_makes_a_result_a_favorite_shown_first_and_selected() {
    let mut launcher = launcher_with(FakeCatalog::with(APPS));
    launcher.hotkey();

    favorite(&mut launcher, "paint");
    reopened(&mut launcher);

    assert_eq!(sections(&launcher)[0], ("Favorites".into(), vec!["Paint".to_string()]));
    assert_eq!(launcher.screen().root_search().selected, Some(0));
    assert_eq!(section(&launcher, "Apps"), ["Calculator", "Notepad"]);
}

#[test]
fn ctrl_shift_f_again_removes_the_favorite() {
    let mut launcher = launcher_with(FakeCatalog::with(APPS));
    launcher.hotkey();
    favorite(&mut launcher, "paint");

    favorite(&mut launcher, "paint");
    reopened(&mut launcher);

    assert_eq!(section(&launcher, "Favorites"), Vec::<String>::new());
    assert_eq!(section(&launcher, "Apps"), ["Calculator", "Notepad", "Paint"]);
}

#[test]
fn a_favorite_picked_recently_shows_only_under_favorites() {
    let mut launcher = launcher_with(FakeCatalog::with(APPS));
    launcher.hotkey();
    favorite(&mut launcher, "paint");
    launcher.press(Key::Enter);
    launcher.hotkey();
    launcher.type_over("notepad");
    launcher.press(Key::Enter);

    reopened(&mut launcher);

    assert_eq!(section(&launcher, "Favorites"), ["Paint"]);
    assert_eq!(section(&launcher, "Recent"), ["Notepad"]);
}

fn action_titles(launcher: &mut Harness) -> Vec<String> {
    launcher.press_shortcut(Shortcut::ctrl("K"));
    let panel = launcher.screen().action_panel.expect("an Action Panel");
    launcher.press(Key::Escape);
    panel.actions.into_iter().map(|a| a.title).collect()
}

#[test]
fn a_command_can_be_a_favorite_and_ctrl_enter_still_does_not_add_it() {
    let mut launcher = launcher_with(FakeCatalog::with(APPS));
    launcher.hotkey();
    launcher.type_over("quit ilao");

    launcher.press_shortcut(Shortcut::ctrl("K"));
    let panel = launcher.screen().action_panel.expect("an Action Panel");
    let add = panel.actions.iter().find(|a| a.title == "Add to Favorites").expect("Add to Favorites");
    assert_eq!(add.shortcut, Some(Shortcut::ctrl_shift("F")));
    launcher.press(Key::Escape);
    launcher.press_shortcut(Shortcut::ctrl("Enter"));
    reopened(&mut launcher);

    assert_eq!(section(&launcher, "Favorites"), Vec::<String>::new());
}

#[test]
fn answers_fallbacks_and_results_inside_a_view_cannot_be_favorites() {
    let mut launcher = launcher_with_builtins();
    launcher.hotkey();

    launcher.type_over("2+2");
    wait_until(&mut launcher, |l| l.titles().first().is_some_and(|t| t == "4"));
    assert!(!action_titles(&mut launcher).contains(&"Add to Favorites".to_string()));

    launcher.type_over("zzqx nothing matches");
    launcher.wait_for_every_answer();
    assert_eq!(launcher.titles()[0], "Search Google for zzqx nothing matches");
    assert!(!action_titles(&mut launcher).contains(&"Add to Favorites".to_string()));

    launcher.type_over("snip ");
    wait_until(&mut launcher, |l| l.titles().first().is_some_and(|t| t == "Thank you"));
    assert!(!action_titles(&mut launcher).contains(&"Add to Favorites".to_string()));
}

fn restarted_with_builtins(launcher: Harness) -> Harness {
    let (deliver, received) = plugin_inbox();
    let desktop = FakeDesktop::default().shared();
    let plugins = builtin_plugins(
        Box::new(FakeCatalog::with(START_MENU)),
        Box::new(NoFiles),
        desktop,
        common::offline(),
        deliver,
    );
    launcher.restart(plugins).receiving_from(received)
}

#[test]
fn favorites_are_kept_across_a_restart_even_a_plugins_result() {
    let mut launcher = launcher_with_builtins();
    launcher.hotkey();
    launcher.type_over("downloads");
    wait_until(&mut launcher, |l| l.titles().first().is_some_and(|t| t == "Downloads"));
    launcher.press_shortcut(Shortcut::ctrl_shift("F"));
    favorite(&mut launcher, "quit ilao");

    let mut launcher = restarted_with_builtins(launcher);
    launcher.hotkey();

    assert_eq!(section(&launcher, "Favorites"), ["Downloads", "Quit ilao"]);
    launcher.press(Key::Enter);
    launcher.wait_for_run_answer();
    assert!(launcher.effects().contains(&Effect::Open { target: "shell:Downloads".into() }));
}

#[test]
fn a_favorite_plugin_result_catches_up_once_it_turns_up_in_a_search() {
    let mut launcher = launcher_with_builtins();
    launcher.hotkey();
    launcher.type_over("downloads");
    wait_until(&mut launcher, |l| l.titles().first().is_some_and(|t| t == "Downloads"));
    launcher.press_shortcut(Shortcut::ctrl_shift("F"));

    launcher.type_over("ql ");
    wait_until(&mut launcher, |l| l.titles().contains(&"Downloads".to_string()));
    while launcher.screen().list().results[launcher.screen().list().selected.unwrap()].title != "Downloads" {
        launcher.press(Key::Down);
    }
    launcher.press_shortcut(Shortcut::ctrl("Enter"));
    wait_until(&mut launcher, |l| l.screen().list().form.is_some());
    launcher.fill("name", FieldValue::text("Incoming"));
    launcher.press_shortcut(Shortcut::ctrl("Enter"));
    wait_until(&mut launcher, |l| l.titles().contains(&"Incoming".to_string()));
    launcher.press(Key::Escape);
    launcher.type_over("incoming");
    wait_until(&mut launcher, |l| l.titles().first().is_some_and(|t| t == "Incoming"));

    let mut launcher = restarted_with_builtins(launcher);
    launcher.hotkey();

    assert_eq!(section(&launcher, "Favorites"), ["Incoming"]);
}

fn three_favorites() -> Harness {
    let mut launcher = launcher_with(FakeCatalog::with(APPS));
    launcher.hotkey();
    for app in ["paint", "notepad", "calculator"] {
        favorite(&mut launcher, app);
    }
    reopened(&mut launcher);
    assert_eq!(section(&launcher, "Favorites"), ["Paint", "Notepad", "Calculator"]);
    launcher
}

#[test]
fn ctrl_shift_down_and_up_move_a_favorite_and_the_selection_follows() {
    let mut launcher = three_favorites();

    launcher.press_shortcut(Shortcut::ctrl_shift("ArrowDown"));
    assert_eq!(section(&launcher, "Favorites"), ["Notepad", "Paint", "Calculator"]);
    assert_eq!(launcher.screen().root_search().selected, Some(1));

    launcher.press_shortcut(Shortcut::ctrl_shift("ArrowDown"));
    launcher.press_shortcut(Shortcut::ctrl_shift("ArrowUp"));
    reopened(&mut launcher);
    assert_eq!(section(&launcher, "Favorites"), ["Notepad", "Paint", "Calculator"]);
}

#[test]
fn every_action_on_a_favorite_has_an_icon() {
    let mut launcher = three_favorites();
    launcher.press(Key::Down);
    launcher.press_shortcut(Shortcut::ctrl("K"));

    let actions = launcher.screen().action_panel.expect("the Action Panel is open").actions;
    let icon = |title: &str| actions.iter().find(|a| a.title == title).and_then(|a| a.icon.clone());
    assert_eq!(icon("Move Up"), Some(Icon::symbol(Symbol::ArrowUp)));
    assert_eq!(icon("Move Down"), Some(Icon::symbol(Symbol::ArrowDown)));
    assert_eq!(icon("Remove from Favorites"), Some(Icon::symbol(Symbol::StarOff)));
    assert!(actions.iter().all(|a| a.icon.is_some()), "{actions:?}");
}

#[test]
fn move_up_and_down_are_offered_only_where_they_can_go() {
    let mut launcher = three_favorites();
    let moves = |titles: Vec<String>| -> Vec<String> { titles.into_iter().filter(|t| t.starts_with("Move")).collect() };

    assert_eq!(moves(action_titles(&mut launcher)), ["Move Down"]);
    launcher.press(Key::Down);
    assert_eq!(moves(action_titles(&mut launcher)), ["Move Up", "Move Down"]);
    launcher.press(Key::Down);
    assert_eq!(moves(action_titles(&mut launcher)), ["Move Up"]);

    launcher.type_over("paint");
    assert_eq!(moves(action_titles(&mut launcher)), Vec::<String>::new());
}

#[test]
fn a_favorite_command_turned_off_is_hidden_until_it_is_on_again() {
    let mut launcher = launcher_with(FakeCatalog::with(APPS));
    launcher.hotkey();
    favorite(&mut launcher, "quit ilao");

    launcher.settings_file(r#"{ "disabled": ["ilao/quit"] }"#);
    reopened(&mut launcher);
    assert_eq!(section(&launcher, "Favorites"), Vec::<String>::new());

    launcher.settings_file("{}");
    reopened(&mut launcher);
    assert_eq!(section(&launcher, "Favorites"), ["Quit ilao"]);
}

#[test]
fn a_favorite_app_that_is_uninstalled_is_hidden_until_it_returns() {
    let catalog = FakeCatalog::with(APPS);
    let mut launcher = launcher_with(catalog.clone());
    launcher.hotkey();
    favorite(&mut launcher, "paint");

    catalog.uninstall("Paint");
    reopened(&mut launcher);
    assert_eq!(section(&launcher, "Favorites"), Vec::<String>::new());

    catalog.install("Paint");
    reopened(&mut launcher);
    assert_eq!(section(&launcher, "Favorites"), ["Paint"]);
}

#[test]
fn a_favorite_file_shows_in_the_favorites_section() {
    let (deliver, received) = plugin_inbox();
    let mut plugins = ilao_plugin_host::rust_plugins(Box::new(FakeCatalog::with(APPS)));
    let files = Box::new(FakeFiles::with(&[r"C:\Users\Eli\Documents\report.docx"]));
    plugins.push(Box::new(ilao_plugin_host::FileSearchPlugin::new(files, None, deliver)));
    let mut launcher = Harness::new(plugins).receiving_from(received);
    launcher.hotkey();
    launcher.type_over("report");
    launcher.wait_for_every_answer();
    assert_eq!(launcher.titles(), ["report.docx"]);

    launcher.press_shortcut(Shortcut::ctrl_shift("F"));
    reopened(&mut launcher);

    assert_eq!(section(&launcher, "Favorites"), ["report.docx"]);
}

struct Bare;

impl ilao_core::protocol::Plugin for Bare {
    fn manifest(&self) -> ilao_core::protocol::Manifest {
        ilao_core::protocol::Manifest {
            id: "bare".into(),
            name: "Bare".into(),
            root_search: true,
            ..Default::default()
        }
    }

    fn root_search(&mut self, query: &ilao_core::protocol::RootSearchQuery) -> ilao_core::protocol::RootSearchAnswer {
        let thing = ilao_core::protocol::ResultSpec::new("thing", "Bare Thing");
        ilao_core::protocol::RootSearchAnswer::Now(if query.text.is_empty() { vec![] } else { vec![thing] })
    }
}

#[test]
fn enter_never_adds_a_favorite_even_on_a_result_with_no_actions() {
    let mut launcher = common::launcher_plus(vec![Box::new(Bare)]);
    launcher.hotkey();
    launcher.type_over("bare thing");
    assert_eq!(launcher.titles()[0], "Bare Thing");

    launcher.press(Key::Enter);
    reopened(&mut launcher);

    assert_eq!(section(&launcher, "Favorites"), Vec::<String>::new());
}

#[test]
fn adding_and_removing_a_favorite_says_so_in_a_toast() {
    let mut launcher = launcher_with(FakeCatalog::with(APPS));
    launcher.hotkey();

    favorite(&mut launcher, "paint");
    let toast = launcher.screen().toast.expect("a toast");
    assert_eq!(toast, Toast::done("Added to Favorites", "Paint"));

    favorite(&mut launcher, "paint");
    let toast = launcher.screen().toast.expect("a toast");
    assert_eq!(toast, Toast::done("Removed from Favorites", "Paint"));
}
