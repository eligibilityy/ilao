mod common;

use common::{FakeCatalog, START_MENU, plugin_inbox};
use ilao_core::{Effect, EmptyView, Icon, Key, Shortcut, protocol::Manifest, testing::Harness};
use ilao_plugin_host::{rust_plugins, typescript::TypeScriptPlugin};

const MANIFEST: &str = include_str!("plugins/gallery/manifest.json");
const SOURCE: &str = include_str!(concat!(env!("OUT_DIR"), "/test-plugins/gallery.js"));

fn opened(keyword: &str) -> Harness {
    let (deliver, received) = plugin_inbox();
    let manifest: Manifest = serde_json::from_str(MANIFEST).unwrap();
    let mut plugins = rust_plugins(Box::new(FakeCatalog::with(START_MENU)));
    plugins.push(Box::new(TypeScriptPlugin::new(manifest, SOURCE.into(), deliver)));
    let mut launcher = Harness::new(plugins).receiving_from(received);
    launcher.hotkey();
    launcher.type_text(&format!("{keyword} "));
    launcher.wait_for_answer();
    launcher
}

fn sections(launcher: &Harness) -> Vec<(String, Vec<String>)> {
    let list = launcher.screen().list().clone();
    let ends = list.sections.iter().skip(1).map(|s| s.start).chain([list.results.len()]);
    let rows = |start: usize, end: usize| list.results[start..end].iter().map(|r| r.title.clone()).collect();
    list.sections.iter().zip(ends).map(|(s, end)| (s.title.clone(), rows(s.start, end))).collect()
}

fn section(title: &str, rows: &[&str]) -> (String, Vec<String>) {
    (title.into(), rows.iter().map(|r| r.to_string()).collect())
}

fn selected(launcher: &Harness) -> String {
    let list = launcher.screen().list().clone();
    list.results[list.selected.expect("a selected Result")].title.clone()
}

fn empty_title(launcher: &Harness) -> Option<String> {
    launcher.screen().list().empty.as_ref().map(|e| e.title.clone())
}

#[test]
fn a_lists_sections_are_drawn_under_their_headings() {
    let launcher = opened("issues");

    assert_eq!(
        sections(&launcher),
        [
            section("", &["All Issues"]),
            section("Open", &["Crash on start", "Slow start"]),
            section("Closed", &["Start", "Typo"]),
        ]
    );
}

#[test]
fn a_filtered_list_keeps_its_sections_in_order_and_hides_the_ones_left_empty() {
    let mut launcher = opened("issues");

    launcher.type_over("start");
    assert_eq!(
        sections(&launcher),
        [section("Open", &["Crash on start", "Slow start"]), section("Closed", &["Start"])]
    );

    launcher.type_over("typo");
    assert_eq!(sections(&launcher), [section("Closed", &["Typo"])]);
}

#[test]
fn arrow_keys_move_across_a_lists_sections_as_one_list() {
    let mut launcher = opened("issues");
    let mut moved = |key: Key| {
        launcher.press(key);
        selected(&launcher)
    };

    let down = [Key::Down; 5].map(&mut moved);
    assert_eq!(down, ["Crash on start", "Slow start", "Start", "Typo", "Typo"]);
    assert_eq!(moved(Key::Up), "Start");
    assert_eq!(moved(Key::Up), "Slow start");
}

#[test]
fn arrow_keys_follow_the_rows_of_a_grid_across_its_sections() {
    let mut launcher = opened("shapes");
    assert_eq!(
        sections(&launcher),
        [
            section("Round", &["R1", "R2", "R3", "R4", "R5"]),
            section("Square", &["S1"]),
            section("Pointed", &["P1", "P2", "P3", "P4"]),
        ]
    );
    let mut moved = |key: Key| {
        launcher.press(key);
        selected(&launcher)
    };

    assert_eq!(moved(Key::Right), "R2");
    assert_eq!(moved(Key::Down), "R5");
    assert_eq!(moved(Key::Down), "S1");
    assert_eq!(moved(Key::Down), "P1");
    assert_eq!(moved(Key::Right), "P2");
    assert_eq!(moved(Key::Down), "P4");
    assert_eq!(moved(Key::Down), "P4");
    assert_eq!(moved(Key::Up), "P1");
    assert_eq!(moved(Key::Left), "S1");
    assert_eq!(moved(Key::Up), "R4");
    assert_eq!(moved(Key::Up), "R1");
    assert_eq!(moved(Key::Up), "R1");
}

#[test]
fn items_outside_a_section_never_get_a_heading_by_filtering() {
    let mut launcher = opened("issues");

    launcher.type_over("all issues");

    assert_eq!(sections(&launcher), [section("", &["All Issues"])]);
}

#[test]
fn an_untitled_section_beside_loose_items_shares_their_grid_rows() {
    let mut launcher = opened("loose");
    assert_eq!(sections(&launcher), [section("", &["L1", "L2", "L3", "L4"]), section("Square", &["S1"])]);

    launcher.press(Key::Down);

    assert_eq!(selected(&launcher), "L4");
}

#[test]
fn a_grid_without_sections_has_no_heading() {
    assert_eq!(sections(&opened("tiles")), []);
}

#[test]
fn the_empty_view_shows_once_every_result_is_filtered_out() {
    let mut launcher = opened("issues");
    assert_eq!(launcher.screen().list().empty, None);

    launcher.type_over("zzz");

    let icon = Some(Icon::Emoji { emoji: "🎉".into() });
    let empty = EmptyView { title: "No issues".into(), description: "Nothing is waiting for you".into(), icon };
    assert_eq!(launcher.screen().list().empty, Some(empty));
    assert!(!launcher.screen().list().no_results);
    assert_eq!(launcher.screen().list().selected, None);
}

#[test]
fn the_empty_views_actions_run_from_the_keyboard() {
    let mut launcher = opened("issues");
    launcher.type_over("zzz");
    assert_eq!(launcher.screen().list().primary_action.as_deref(), Some("Create Issue"));
    assert!(launcher.screen().list().has_actions);

    launcher.press(Key::Enter);
    launcher.wait_for_answer();
    assert!(launcher.effects().contains(&Effect::CopyToClipboard { text: "created".into() }));
}

#[test]
fn the_empty_views_actions_are_in_the_action_panel() {
    let mut launcher = opened("issues");
    launcher.type_over("zzz");

    launcher.press_shortcut(Shortcut::ctrl("K"));
    let titles: Vec<String> =
        launcher.screen().action_panel.expect("the Action Panel").actions.into_iter().map(|a| a.title).collect();
    assert_eq!(titles[..2], ["Create Issue", "Open Letters"]);

    launcher.type_text("letters");
    launcher.press(Key::Enter);
    launcher.settle();
    assert_eq!(launcher.titles(), ["Alpha", "Beta"]);
}

#[test]
fn the_empty_view_shows_with_nothing_typed_but_not_while_loading() {
    let mut launcher = opened("found");
    assert_eq!(empty_title(&launcher).as_deref(), Some("Type to find things"));

    launcher.type_over("slow");
    launcher.settle();
    assert_eq!(empty_title(&launcher), None);
    assert_eq!(launcher.screen().list().primary_action, None);

    launcher.type_over("cup");
    launcher.settle();
    assert_eq!(empty_title(&launcher).as_deref(), Some("Nothing called cup"));
}

#[test]
fn a_grids_empty_view_without_an_icon_shows_the_plugins() {
    let mut launcher = opened("shapes");

    launcher.type_over("zzz");

    let empty = launcher.screen().list().empty.clone().expect("the empty View");
    assert_eq!((empty.title.as_str(), empty.description.as_str()), ("No shapes", ""));
    assert!(matches!(empty.icon, Some(Icon::Letter { .. })));
}

#[test]
fn without_an_empty_view_the_launcher_says_there_are_no_results() {
    let mut launcher = opened("tiles");

    launcher.type_over("zzz");

    assert_eq!(launcher.screen().list().empty, None);
    assert!(launcher.screen().list().no_results);
}

#[test]
fn the_placeholder_is_the_open_views_own() {
    let mut launcher = opened("issues");
    let placeholder = |launcher: &Harness| launcher.screen().list().placeholder.clone();
    assert_eq!(placeholder(&launcher).as_deref(), Some("Search issues…"));

    launcher.press(Key::Down);
    launcher.press(Key::Enter);
    launcher.settle();
    assert_eq!(launcher.titles(), ["Alpha", "Beta"]);
    assert_eq!(placeholder(&launcher), None);

    launcher.press(Key::Escape);
    assert_eq!(placeholder(&launcher).as_deref(), Some("Search issues…"));
    launcher.settle();
    launcher.press(Key::Escape);
    assert_eq!(placeholder(&launcher), None);

    assert_eq!(placeholder(&opened("shapes")).as_deref(), Some("Search shapes…"));
}
