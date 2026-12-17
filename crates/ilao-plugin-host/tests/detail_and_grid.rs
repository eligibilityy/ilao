mod common;

use common::{FakeCatalog, START_MENU, plugin_inbox};
use ilao_core::{
    ActionStyle, Detail, Effect, Icon, Key, Layout, MetadataEntry, Shortcut, protocol::Manifest, testing::Harness,
};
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

fn detail(markdown: &str, label: &str, text: &str) -> Option<Detail> {
    let metadata = vec![MetadataEntry { label: label.into(), text: text.into() }];
    Some(Detail { markdown: markdown.into(), metadata })
}

fn selected_title(launcher: &Harness) -> String {
    let list = launcher.screen().list().clone();
    list.results[list.selected.unwrap()].title.clone()
}

#[test]
fn a_list_shows_the_selected_results_detail_beside_it() {
    let mut launcher = opened("letters");
    assert_eq!(launcher.screen().list().layout, Layout::List { detail_pane: true });
    assert_eq!(launcher.screen().list().detail, detail("# Alpha", "Position", "1"));

    launcher.press(Key::Down);

    assert_eq!(launcher.screen().list().detail, detail("# Beta", "Position", "2"));
}

#[test]
fn a_detail_view_shows_its_markdown_and_runs_its_actions() {
    let mut launcher = opened("readme");
    assert_eq!(launcher.screen().list().layout, Layout::Detail);
    assert_eq!(launcher.screen().list().detail, detail("# Read me", "Size", "1 KB"));

    launcher.press(Key::Enter);
    launcher.wait_for_answer();

    assert!(launcher.effects().contains(&Effect::CopyToClipboard { text: "read me".into() }));
}

#[test]
fn a_grid_shows_its_items_as_images() {
    let launcher = opened("tiles");

    assert_eq!(launcher.screen().list().layout, Layout::Grid { columns: 3 });
    assert_eq!(launcher.screen().list().results[0].icon, Some(Icon::Image { path: r"C:\Pictures\1.png".into() }));
}

#[test]
fn arrow_keys_move_through_a_grid_in_two_dimensions() {
    let mut launcher = opened("tiles");
    let mut moved = |key: Key| {
        launcher.press(key);
        selected_title(&launcher)
    };

    assert_eq!(moved(Key::Right), "T2");
    assert_eq!(moved(Key::Down), "T5");
    assert_eq!(moved(Key::Left), "T4");
    assert_eq!(moved(Key::Up), "T1");
    assert_eq!(moved(Key::Left), "T1");
    assert_eq!(moved(Key::Down), "T4");
    assert_eq!(moved(Key::Down), "T7");
    assert_eq!(moved(Key::Down), "T7");
    assert_eq!(moved(Key::Right), "T7");
}

#[test]
fn left_and_right_do_not_move_the_selection_in_a_list() {
    let mut launcher = opened("letters");

    launcher.press(Key::Right);

    assert_eq!(selected_title(&launcher), "Alpha");
}

#[test]
fn an_action_in_a_view_can_ask_for_confirmation() {
    let mut launcher = opened("readme");

    launcher.press_shortcut(ilao_core::Shortcut::ctrl("Enter"));
    assert_eq!(launcher.screen().confirmation.map(|c| c.title), Some("Forget the read me?".into()));
    assert!(!launcher.effects().contains(&Effect::CopyToClipboard { text: "forgotten".into() }));

    launcher.press(Key::Enter);
    launcher.wait_for_answer();

    assert!(launcher.effects().contains(&Effect::CopyToClipboard { text: "forgotten".into() }));
}

#[test]
fn every_layout_can_be_sent_to_the_shell() {
    for keyword in ["letters", "readme", "tiles"] {
        let launcher = opened(keyword);
        serde_json::to_string(&launcher.screen()).unwrap_or_else(|e| panic!("{keyword}: {e}"));
    }
    let mut launcher = Harness::new(rust_plugins(Box::new(FakeCatalog::with(START_MENU))));
    launcher.hotkey();
    serde_json::to_string(&launcher.screen()).expect("Root Search");
}

fn opened_links(launcher: &Harness) -> Vec<String> {
    let opened = |e: &Effect| if let Effect::Open { target } = e { Some(target.clone()) } else { None };
    launcher.effects().iter().filter_map(opened).collect()
}

#[test]
fn a_link_in_a_detail_opens_in_the_browser_and_closes_the_launcher() {
    for keyword in ["readme", "letters"] {
        let mut launcher = opened(keyword);

        launcher.click_link("https://lucide.dev/icons");

        assert_eq!(opened_links(&launcher), ["https://lucide.dev/icons"]);
        assert!(!launcher.screen().visible);
    }
}

#[test]
fn a_link_that_isnt_a_web_address_never_opens() {
    let mut launcher = opened("readme");
    for address in
        ["file:///C:/Windows/notepad.exe", r"C:\Windows\notepad.exe", "ms-settings:display", "https://a b", "/wiki"]
    {
        launcher.click_link(address);
        assert_eq!(opened_links(&launcher), [""; 0], "{address}");
        assert!(launcher.screen().visible);
    }
}

#[test]
fn a_link_behind_the_action_panel_only_closes_the_panel() {
    let mut launcher = opened("readme");
    launcher.press_shortcut(Shortcut::ctrl("K"));
    assert!(launcher.screen().action_panel.is_some());

    launcher.click_link("https://lucide.dev");

    assert!(launcher.screen().action_panel.is_none());
    assert_eq!(opened_links(&launcher), [""; 0]);
}

fn slow_starts_panel() -> Harness {
    let mut launcher = opened("issues");
    launcher.type_text("slow");
    assert_eq!(selected_title(&launcher), "Slow start");
    launcher.press_shortcut(Shortcut::ctrl("K"));
    launcher
}

fn groups(launcher: &Harness) -> Vec<(String, Vec<String>)> {
    let panel = launcher.screen().action_panel.expect("the Action Panel is open");
    let ends = panel.sections.iter().skip(1).map(|s| s.start).chain([panel.actions.len()]);
    let titles = |from: usize, to: usize| panel.actions[from..to].iter().map(|a| a.title.clone()).collect();
    panel.sections.iter().zip(ends).map(|(s, end)| (s.title.clone(), titles(s.start, end))).collect()
}

fn group(title: &str, actions: &[&str]) -> (String, Vec<String>) {
    (title.into(), actions.iter().map(|a| a.to_string()).collect())
}

#[test]
fn the_action_panel_keeps_a_plugins_groups_and_puts_the_launchers_own_last() {
    let launcher = slow_starts_panel();

    assert_eq!(
        groups(&launcher),
        [
            group("", &["Open", "Edit"]),
            group("Copy", &["Copy Link", "Copy Title"]),
            group("", &["Delete"]),
            group("", &["Settings"]),
        ]
    );
    let panel = launcher.screen().action_panel.unwrap();
    let red: Vec<&str> =
        panel.actions.iter().filter(|a| a.style == ActionStyle::Destructive).map(|a| a.title.as_str()).collect();
    assert_eq!(red, ["Delete"]);
}

#[test]
fn filtering_the_action_panel_drops_groups_without_matches() {
    let mut launcher = slow_starts_panel();

    launcher.type_text("title");
    assert_eq!(groups(&launcher), [group("Copy", &["Copy Title"])]);

    launcher.press(Key::Enter);
    launcher.wait_for_answer();
    assert!(launcher.effects().iter().any(|e| format!("{e:?}").contains("\"title\"")), "{:?}", launcher.effects());
}

#[test]
fn ctrl_down_and_up_jump_between_the_groups_of_the_action_panel() {
    let mut launcher = slow_starts_panel();
    let mut jump = |key: &str| {
        launcher.press_shortcut(Shortcut::ctrl(key));
        launcher.screen().action_panel.unwrap().selected
    };

    assert_eq!(jump("ArrowDown"), Some(2));
    assert_eq!(jump("ArrowDown"), Some(4));
    assert_eq!(jump("ArrowDown"), Some(5));
    assert_eq!(jump("ArrowDown"), Some(5));
    assert_eq!(jump("ArrowUp"), Some(4));
    assert_eq!(jump("ArrowUp"), Some(2));
    assert_eq!(jump("ArrowUp"), Some(0));
    assert_eq!(selected_title(&launcher), "Slow start");
}
