mod common;

use std::time::Duration;

use common::{FakeCatalog, START_MENU, launcher_plus, launcher_with, launcher_with_builtins, plugin_inbox};
use ilao_core::{
    ActionStyle, Effect, Frecency, KEEP_PLACE_FOR, Key, Shortcut, View,
    protocol::{
        ActionRun, ActionSpec, Answer, FieldValue, Manifest, Plugin, Request, ResultSpec, RootSearchAnswer,
        RootSearchQuery, RunId,
    },
    testing::Harness,
};
use ilao_plugin_host::{rust_plugins, typescript::TypeScriptPlugin};

const APPS: &[&str] = &["Calculator", "Notepad", "Paint"];
const MANIFEST: &str = include_str!("plugins/gallery/manifest.json");
const SOURCE: &str = include_str!(concat!(env!("OUT_DIR"), "/test-plugins/gallery.js"));

fn launcher_with_gallery() -> Harness {
    let (deliver, received) = plugin_inbox();
    let manifest: Manifest = serde_json::from_str(MANIFEST).unwrap();
    let mut plugins = rust_plugins(Box::new(FakeCatalog::with(START_MENU)));
    plugins.push(Box::new(TypeScriptPlugin::new(manifest, SOURCE.into(), deliver)));
    Harness::new(plugins).receiving_from(received)
}

fn gallery(keyword: &str) -> Harness {
    let mut launcher = launcher_with_gallery();
    launcher.hotkey();
    launcher.type_text(&format!("{keyword} "));
    launcher.wait_for_answer();
    launcher
}

fn selected(launcher: &Harness) -> String {
    let list = launcher.screen().list().clone();
    list.results[list.selected.expect("a selected Result")].title.clone()
}

fn next_section(launcher: &mut Harness) -> String {
    launcher.press_shortcut(Shortcut::ctrl("ArrowDown"));
    selected(launcher)
}

fn previous_section(launcher: &mut Harness) -> String {
    launcher.press_shortcut(Shortcut::ctrl("ArrowUp"));
    selected(launcher)
}

#[test]
fn ctrl_down_and_up_jump_between_the_sections_of_an_empty_root_search() {
    let mut launcher = launcher_with(FakeCatalog::with(APPS));
    launcher.hotkey();
    let list = launcher.screen().root_search().clone();
    let apps = list.sections.last().expect("Sections").start;
    let before_apps = list.sections[list.sections.len() - 2].start;

    for _ in 1..list.sections.len() {
        launcher.press_shortcut(Shortcut::ctrl("ArrowDown"));
    }
    assert_eq!(launcher.screen().root_search().selected, Some(apps));
    assert_eq!(selected(&launcher), "Calculator");

    assert_eq!(next_section(&mut launcher), "Paint", "the last row, with no Section below");
    assert_eq!(previous_section(&mut launcher), "Calculator", "the top of the Section it's in");
    previous_section(&mut launcher);
    assert_eq!(launcher.screen().root_search().selected, Some(before_apps));
}

#[test]
fn with_one_section_ctrl_down_and_up_go_to_the_last_and_first_row() {
    let mut launcher = launcher_with(FakeCatalog::with(APPS));
    launcher.hotkey();
    launcher.type_text("a");
    let titles = launcher.titles();

    assert_eq!(&next_section(&mut launcher), titles.last().unwrap());
    assert_eq!(previous_section(&mut launcher), titles[0]);
}

#[test]
fn ctrl_down_and_up_jump_between_the_sections_of_a_view() {
    let mut launcher = gallery("issues");

    assert_eq!(selected(&launcher), "All Issues");
    assert_eq!(next_section(&mut launcher), "Crash on start");
    assert_eq!(next_section(&mut launcher), "Start");
    assert_eq!(previous_section(&mut launcher), "Crash on start");
}

#[test]
fn ctrl_down_and_up_jump_between_the_sections_of_a_grid() {
    let mut launcher = gallery("shapes");

    assert_eq!(next_section(&mut launcher), "S1");
    assert_eq!(next_section(&mut launcher), "P1");
    assert_eq!(next_section(&mut launcher), "P4");
    assert_eq!(previous_section(&mut launcher), "P1");
    assert_eq!(previous_section(&mut launcher), "S1");
}

fn selected_row(launcher: &Harness) -> usize {
    launcher.screen().list().selected.expect("a selected Result")
}

#[test]
fn a_page_moves_the_selection_by_the_rows_that_fit_and_stops_at_either_end() {
    let mut launcher = launcher_with(FakeCatalog::with(APPS));
    launcher.hotkey();
    let last = launcher.titles().len() - 1;

    launcher.page_down(6);
    assert_eq!(selected_row(&launcher), 6);
    launcher.page_down(2);
    assert_eq!(selected_row(&launcher), 8);
    launcher.page_up(6);
    assert_eq!(selected_row(&launcher), 2);
    launcher.page_up(6);
    assert_eq!(selected_row(&launcher), 0);
    launcher.page_down(1000);
    assert_eq!(selected_row(&launcher), last);
}

#[test]
fn a_page_in_a_grid_keeps_the_column() {
    let mut launcher = gallery("tiles");
    launcher.press(Key::Right);

    launcher.page_down(1);
    assert_eq!(selected(&launcher), "T5");
    launcher.page_up(1);
    assert_eq!(selected(&launcher), "T2");

    launcher.page_down(2);
    assert_eq!(selected(&launcher), "T7", "the nearest in a shorter row");
    launcher.page_up(9);
    assert_eq!(selected(&launcher), "T1");
}

#[test]
fn a_page_past_the_last_row_of_a_grid_keeps_the_column() {
    let mut launcher = gallery("shapes");
    launcher.type_over("r");
    assert_eq!(launcher.titles(), ["R1", "R2", "R3", "R4", "R5"]);

    launcher.page_down(5);

    assert_eq!(selected(&launcher), "R4");
}

#[test]
fn a_page_in_a_grid_crosses_sections_row_by_row() {
    let mut launcher = gallery("shapes");

    launcher.page_down(3);

    assert_eq!(selected(&launcher), "P1");
}

#[test]
fn a_page_moves_through_the_action_panel_while_it_is_open() {
    let mut launcher = launcher_with(FakeCatalog::with(APPS));
    launcher.hotkey();
    launcher.type_text("paint");
    launcher.press_shortcut(Shortcut::ctrl("K"));
    let last = launcher.screen().action_panel.unwrap().actions.len() - 1;

    launcher.page_down(2);
    assert_eq!(launcher.screen().action_panel.unwrap().selected, Some(2));
    launcher.page_down(50);
    assert_eq!(launcher.screen().action_panel.unwrap().selected, Some(last));
    launcher.page_up(50);
    assert_eq!(launcher.screen().action_panel.unwrap().selected, Some(0));
    assert_eq!(selected_row(&launcher), 0);
}

fn shift_esc(launcher: &mut Harness) {
    launcher.press_shortcut(Shortcut::shift("Escape"));
}

fn at_root_search(launcher: &Harness) -> bool {
    matches!(launcher.screen().view, View::RootSearch(_))
}

#[test]
fn shift_esc_goes_from_a_pushed_view_to_root_search_as_it_was() {
    let mut launcher = launcher_with_gallery();
    launcher.hotkey();
    launcher.type_text("show issues");
    launcher.press(Key::Enter);
    launcher.wait_for_answer();
    launcher.press(Key::Down);
    launcher.press(Key::Enter);
    launcher.wait_for_run_answer();
    launcher.wait_for_answer();
    assert_eq!(launcher.titles(), ["Alpha", "Beta"]);

    shift_esc(&mut launcher);

    assert!(at_root_search(&launcher));
    assert!(launcher.screen().visible);
    assert_eq!(launcher.screen().root_search().query, "show issues");
    assert_eq!(selected(&launcher), "Show Issues");
}

#[test]
fn shift_esc_leaves_a_detail_and_settings() {
    let mut launcher = gallery("readme");
    shift_esc(&mut launcher);
    assert!(at_root_search(&launcher));

    launcher.press_shortcut(Shortcut::ctrl(","));
    launcher.press(Key::Enter);
    assert!(!at_root_search(&launcher));
    shift_esc(&mut launcher);
    assert!(at_root_search(&launcher));
    assert!(launcher.screen().visible);
}

#[test]
fn shift_esc_closes_an_open_action_panel_on_the_way() {
    let mut launcher = gallery("issues");
    launcher.press(Key::Down);
    launcher.press_shortcut(Shortcut::ctrl("K"));
    assert!(launcher.screen().action_panel.is_some());

    shift_esc(&mut launcher);

    assert!(launcher.screen().action_panel.is_none());
    assert!(at_root_search(&launcher));
}

#[test]
fn shift_esc_in_root_search_closes_the_action_panel_then_hides_the_launcher() {
    let mut launcher = launcher_with(FakeCatalog::with(APPS));
    launcher.hotkey();
    launcher.press_shortcut(Shortcut::ctrl("K"));

    shift_esc(&mut launcher);
    assert!(launcher.screen().action_panel.is_none());
    assert!(launcher.screen().visible);

    shift_esc(&mut launcher);
    assert!(!launcher.screen().visible);
    assert!(launcher.effects().contains(&Effect::Hide { give_focus_back: true }));
}

fn unsaved_note() -> Harness {
    let mut launcher = launcher_with_builtins();
    launcher.hotkey();
    launcher.type_text("notes ");
    launcher.settle();
    launcher.press_shortcut(Shortcut::ctrl("N"));
    launcher.settle();
    let field = launcher.screen().list().form.clone().expect("the New Note Form").fields[0].id.clone();
    launcher.fill(&field, FieldValue::text("Milk"));
    launcher
}

#[test]
fn shift_esc_asks_before_losing_a_form_and_then_goes_all_the_way_back() {
    let mut launcher = unsaved_note();

    shift_esc(&mut launcher);
    let question = launcher.screen().confirmation.expect("a question");
    assert_eq!(question.confirm_title, "Discard");
    assert_eq!(launcher.screen().confirmation_style, ActionStyle::Destructive);

    launcher.press(Key::Enter);
    assert!(at_root_search(&launcher));
    assert!(launcher.screen().visible);
}

#[test]
fn shift_esc_answers_a_question_like_esc() {
    let mut launcher = unsaved_note();
    shift_esc(&mut launcher);

    shift_esc(&mut launcher);

    assert!(launcher.screen().confirmation.is_none());
    assert!(launcher.screen().list().form.is_some(), "the Form stays");
}

#[test]
fn discarding_after_a_plain_esc_still_goes_back_one_view() {
    let mut launcher = unsaved_note();

    launcher.press(Key::Escape);
    launcher.press(Key::Enter);

    assert!(!at_root_search(&launcher));
    assert!(launcher.screen().list().form.is_none());
}

fn pick(launcher: &mut Harness, query: &str) {
    if !launcher.screen().visible {
        launcher.hotkey();
    }
    launcher.type_over(query);
    launcher.press(Key::Enter);
}

fn reopened(launcher: &mut Harness) {
    if launcher.screen().visible {
        launcher.hotkey();
    }
    launcher.advance(KEEP_PLACE_FOR + Duration::from_secs(1));
    launcher.hotkey();
}

fn earlier(launcher: &mut Harness) -> String {
    launcher.press(Key::Up);
    launcher.screen().root_search().query.clone()
}

fn having_picked(queries: &[&str]) -> Harness {
    let mut launcher = launcher_with(FakeCatalog::with(APPS));
    for query in queries {
        pick(&mut launcher, query);
    }
    reopened(&mut launcher);
    launcher
}

#[test]
fn up_on_the_top_row_brings_back_earlier_searches_until_the_oldest() {
    let mut launcher = having_picked(&["pai", "Note", "2+2"]);
    let revision = launcher.screen().root_search().query_revision;

    assert_eq!(earlier(&mut launcher), "2+2");
    assert_ne!(launcher.screen().root_search().query_revision, revision, "the search box takes the text");
    assert_eq!(earlier(&mut launcher), "Note", "as it was typed");
    assert_eq!(selected(&launcher), "Notepad");
    assert_eq!(earlier(&mut launcher), "pai");
    assert_eq!(earlier(&mut launcher), "pai");
}

#[test]
fn up_does_nothing_without_earlier_searches() {
    let mut launcher = launcher_with(FakeCatalog::with(APPS));
    launcher.hotkey();
    launcher.type_text("zzz");
    launcher.hotkey();
    reopened(&mut launcher);

    assert_eq!(earlier(&mut launcher), "", "a text that led to nothing isn't kept");
    assert_eq!(selected_row(&launcher), 0);
}

#[test]
fn down_moves_through_the_results_of_an_earlier_search() {
    let mut launcher = having_picked(&["pai", "a"]);
    earlier(&mut launcher);

    launcher.press(Key::Down);
    assert_eq!(launcher.screen().root_search().query, "a");
    assert_eq!(selected_row(&launcher), 1);

    launcher.press(Key::Up);
    assert_eq!(launcher.screen().root_search().query, "a");
    assert_eq!(earlier(&mut launcher), "pai");
}

#[test]
fn typing_or_hiding_starts_over_from_the_newest_search() {
    let mut launcher = having_picked(&["pai", "note", "calc"]);
    earlier(&mut launcher);
    assert_eq!(earlier(&mut launcher), "note");

    launcher.type_text("x");
    assert_eq!(earlier(&mut launcher), "calc");

    assert_eq!(earlier(&mut launcher), "note");
    reopened(&mut launcher);
    assert_eq!(earlier(&mut launcher), "calc");
}

#[test]
fn the_text_still_in_the_search_box_is_passed_over() {
    let mut launcher = launcher_with(FakeCatalog::with(APPS));
    pick(&mut launcher, "pai");
    pick(&mut launcher, "note");
    launcher.hotkey();
    launcher.type_over("note");

    assert_eq!(earlier(&mut launcher), "pai");
}

#[test]
fn a_repeated_search_is_kept_once_and_only_fifty_are() {
    let mut launcher = having_picked(&["pai", "note", "pai"]);
    assert_eq!(earlier(&mut launcher), "pai");
    assert_eq!(earlier(&mut launcher), "note");
    assert_eq!(earlier(&mut launcher), "note");

    let sums: Vec<String> = (1..=60).map(|n| format!("{n}+1")).collect();
    let mut launcher = having_picked(&sums.iter().map(String::as_str).collect::<Vec<_>>());
    for _ in 0..70 {
        earlier(&mut launcher);
    }
    assert_eq!(launcher.screen().root_search().query, "11+1");
}

#[test]
fn earlier_searches_outlive_a_restart() {
    let launcher = having_picked(&["pai", "2+2"]);

    let mut launcher = launcher.restart(rust_plugins(Box::new(FakeCatalog::with(APPS))));
    launcher.hotkey();

    assert_eq!(earlier(&mut launcher), "2+2");
    assert_eq!(earlier(&mut launcher), "pai");
}

#[test]
fn a_fallback_command_and_a_command_with_a_view_count_as_picks() {
    let mut launcher = launcher_with_builtins();
    launcher.hotkey();
    launcher.type_text("quokka facts");
    launcher.settle();
    launcher.press(Key::Enter);
    launcher.settle();
    reopened(&mut launcher);
    assert_eq!(earlier(&mut launcher), "quokka facts");

    launcher.type_over("clipboard history");
    launcher.press(Key::Enter);
    assert!(!at_root_search(&launcher));
    launcher.press(Key::Up);
    assert_eq!(launcher.screen().list().query, "", "a View has no earlier searches");
    shift_esc(&mut launcher);
    reopened(&mut launcher);
    assert_eq!(earlier(&mut launcher), "clipboard history");
}

#[test]
fn a_command_run_by_its_hotkey_keeps_no_search() {
    let mut launcher = launcher_with_builtins();
    launcher.settings_file(r#"{ "hotkeys": { "window-management/left-half": "Ctrl+Alt+L" } }"#);
    launcher.command_hotkey_registered("Ctrl+Alt+L");
    launcher.hotkey();
    launcher.type_text("half typed");
    launcher.press_command_hotkey("Ctrl+Alt+L");
    launcher.settle();
    reopened(&mut launcher);

    assert_eq!(earlier(&mut launcher), "");
}

#[test]
fn frecency_saved_before_earlier_searches_still_loads() {
    let saved = r#"{ "scores": {}, "seen": {}, "queries": { "apps/paint.app": ["pai"] } }"#;

    assert!(serde_json::from_str::<Frecency>(saved).is_ok());
}

#[test]
fn opening_a_view_starts_over_from_the_newest_search() {
    let mut launcher = having_picked(&["pai", "note", "calc"]);
    earlier(&mut launcher);
    assert_eq!(earlier(&mut launcher), "note");

    launcher.press_shortcut(Shortcut::ctrl(","));
    launcher.press(Key::Escape);
    assert_eq!(launcher.screen().root_search().query, "");
    launcher.page_up(1000);
    assert_eq!(earlier(&mut launcher), "calc");
}

#[test]
fn up_held_down_stops_at_the_top_row() {
    let mut launcher = having_picked(&["pai"]);
    launcher.press(Key::Down);

    launcher.hold(Key::Up);
    assert_eq!(selected_row(&launcher), 0);
    launcher.hold(Key::Up);
    assert_eq!(launcher.screen().root_search().query, "");

    assert_eq!(earlier(&mut launcher), "pai");
}

#[test]
fn shift_esc_leaves_the_hotkey_recorder_for_root_search() {
    let mut launcher = launcher_with(FakeCatalog::with(APPS));
    launcher.hotkey();
    launcher.type_text("quit ilao");
    launcher.press_shortcut(Shortcut::ctrl("K"));
    launcher.type_text("record hotkey");
    launcher.press(Key::Enter);
    assert!(launcher.screen().action_panel.expect("the panel").recording.is_some());

    shift_esc(&mut launcher);

    assert!(launcher.screen().action_panel.is_none());
    assert!(launcher.screen().visible);
}

struct SlowLinks;

impl Plugin for SlowLinks {
    fn manifest(&self) -> Manifest {
        Manifest { id: "links".into(), name: "Links".into(), root_search: true, ..Manifest::default() }
    }

    fn root_search(&mut self, _query: &RootSearchQuery) -> RootSearchAnswer {
        let link = serde_json::json!({ "id": "site", "title": "Quokka Site", "ranking": "byTitle" });
        let mut link: ResultSpec = serde_json::from_value(link).unwrap();
        link.actions = vec![ActionSpec::new("open", "Open")];
        RootSearchAnswer::Now(vec![link])
    }

    fn run_action(&mut self, _run: &ActionRun) -> Answer {
        Answer::Later
    }
}

#[test]
fn a_pick_that_finishes_after_the_launcher_hides_keeps_its_search() {
    let mut launcher = launcher_plus(vec![Box::new(SlowLinks)]);
    launcher.hotkey();
    launcher.type_text("quokka");
    launcher.press(Key::Enter);
    launcher.hotkey();

    launcher.answer("links", RunId(0), vec![Request::Open { target: "https://example.test".into() }]);
    reopened(&mut launcher);

    assert_eq!(earlier(&mut launcher), "quokka");
}
