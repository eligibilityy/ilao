mod common;

use std::{fs, path::PathBuf};

use common::{FakeCatalog, FakeNetwork, START_MENU, plugin_inbox};
use ilao_core::{DropdownList, Effect, Key, Shortcut, Target, View, protocol::Manifest, testing::Harness};
use ilao_plugin_host::{
    rust_plugins,
    typescript::{Options, TypeScriptPlugin},
};

const MANIFEST: &str = include_str!("plugins/pulls/manifest.json");
const SOURCE: &str = include_str!(concat!(env!("OUT_DIR"), "/test-plugins/pulls.js"));

fn opened(keyword: &str) -> Harness {
    opened_with(keyword, Options::default())
}

fn opened_with(keyword: &str, options: Options) -> Harness {
    let (deliver, received) = plugin_inbox();
    let manifest: Manifest = serde_json::from_str(MANIFEST).unwrap();
    let mut plugins = rust_plugins(Box::new(FakeCatalog::with(START_MENU)));
    plugins.push(Box::new(TypeScriptPlugin::with_options(manifest, SOURCE.into(), deliver, options)));
    let mut launcher = Harness::new(plugins).receiving_from(received);
    launcher.hotkey();
    launcher.type_text(&format!("{keyword} "));
    launcher.settle();
    launcher
}

fn open_dropdown(launcher: &mut Harness) {
    launcher.press_shortcut(Shortcut::ctrl("P"));
}

fn choose(launcher: &mut Harness, option: &str) {
    open_dropdown(launcher);
    launcher.type_text(option);
    launcher.press(Key::Enter);
    launcher.settle();
}

fn shown_choice(launcher: &Harness) -> Option<String> {
    launcher.screen().list().dropdown.as_ref().map(|d| d.title.clone())
}

fn open_list(launcher: &Harness) -> Option<DropdownList> {
    launcher.screen().list().dropdown.as_ref().and_then(|d| d.list.clone())
}

fn options(launcher: &Harness) -> Vec<String> {
    open_list(launcher).expect("the dropdown open").options.into_iter().map(|o| o.title).collect()
}

fn selected_option(launcher: &Harness) -> Option<String> {
    let list = open_list(launcher).expect("the dropdown open");
    list.selected.map(|at| list.options[at].title.clone())
}

#[test]
fn choosing_from_the_dropdown_runs_on_change_and_draws_the_view_again() {
    let mut launcher = opened("pulls");
    assert_eq!(shown_choice(&launcher).as_deref(), Some("Open"));
    assert_eq!(open_list(&launcher), None);
    assert_eq!(launcher.titles(), ["Add tabs"]);

    open_dropdown(&mut launcher);
    assert_eq!(options(&launcher), ["All Pulls", "Open", "Closed"]);
    assert_eq!(selected_option(&launcher).as_deref(), Some("Open"));

    launcher.press(Key::Down);
    launcher.press(Key::Enter);
    launcher.settle();

    assert_eq!(open_list(&launcher), None);
    assert_eq!(shown_choice(&launcher).as_deref(), Some("Closed"));
    assert_eq!(launcher.titles(), ["Fix crash", "Add sounds"]);
}

#[test]
fn esc_closes_only_the_dropdown() {
    let mut launcher = opened("pulls");
    open_dropdown(&mut launcher);
    launcher.press(Key::Down);

    launcher.press(Key::Escape);
    assert_eq!(open_list(&launcher), None);
    assert_eq!(launcher.titles(), ["Add tabs"]);

    launcher.press(Key::Escape);
    assert!(matches!(launcher.screen().view, View::RootSearch(_)));
}

#[test]
fn ctrl_p_closes_the_dropdown_it_opened() {
    let mut launcher = opened("pulls");
    open_dropdown(&mut launcher);

    launcher.press_shortcut(Shortcut::ctrl("P"));

    assert_eq!(open_list(&launcher), None);
}

#[test]
fn typing_narrows_the_options_and_keeps_their_sections() {
    let mut launcher = opened("pulls");
    open_dropdown(&mut launcher);
    let headings = |l: &Harness| open_list(l).unwrap().sections.into_iter().map(|s| (s.title, s.start)).collect();
    let opened: Vec<(String, usize)> = headings(&launcher);
    assert_eq!(opened, [("".into(), 0), ("State".into(), 1)]);

    launcher.type_text("clo");
    assert_eq!(options(&launcher), ["Closed"]);
    assert_eq!(selected_option(&launcher).as_deref(), Some("Closed"));
    let typed: Vec<(String, usize)> = headings(&launcher);
    assert_eq!(typed, [("State".into(), 0)]);

    launcher.type_text("zzz");
    assert_eq!(selected_option(&launcher), None);
    launcher.press(Key::Enter);
    assert_eq!(options(&launcher), [""; 0]);
}

#[test]
fn the_chosen_option_is_marked() {
    let mut launcher = opened("pulls");
    open_dropdown(&mut launcher);
    launcher.press(Key::Up);

    let chosen = open_list(&launcher).unwrap().options.into_iter().filter(|o| o.chosen).map(|o| o.title);
    assert_eq!(chosen.collect::<Vec<_>>(), ["Open"]);
}

#[test]
fn a_choice_keeps_what_was_typed_in_the_search_box_and_selects_the_top_result() {
    let mut launcher = opened("pulls");
    choose(&mut launcher, "all");
    assert_eq!(launcher.titles(), ["Add tabs", "Fix crash", "Add sounds"]);

    launcher.type_over("add");
    launcher.press(Key::Down);
    assert_eq!(launcher.screen().list().selected, Some(1));
    choose(&mut launcher, "closed");
    assert_eq!(launcher.titles(), ["Add sounds"]);
    choose(&mut launcher, "all");

    assert_eq!(launcher.screen().list().query, "add");
    assert_eq!(launcher.titles(), ["Add tabs", "Add sounds"]);
    assert_eq!(launcher.screen().list().selected, Some(0));
}

#[test]
fn the_mouse_opens_the_dropdown_and_chooses_with_one_click() {
    let mut launcher = opened("pulls");

    launcher.click(Target::Dropdown);
    assert_eq!(selected_option(&launcher).as_deref(), Some("Open"));

    launcher.click(Target::DropdownOption(2));
    launcher.settle();
    launcher.double_click(Target::Result(0));
    launcher.settle();
    assert_eq!(open_list(&launcher), None);
    assert_eq!(launcher.titles(), ["Fix crash", "Add sounds"]);
    assert_eq!(launcher.effects().iter().filter(|e| matches!(e, Effect::CopyToClipboard { .. })).count(), 0);
}

#[test]
fn a_click_elsewhere_only_closes_the_dropdown() {
    for behind in [Target::Dropdown, Target::Elsewhere, Target::Result(1), Target::Back, Target::PrimaryAction] {
        let mut launcher = opened("pulls");
        choose(&mut launcher, "closed");
        launcher.click(Target::Dropdown);

        launcher.click(behind);
        launcher.settle();

        assert_eq!(open_list(&launcher), None, "{behind:?}");
        assert_eq!(launcher.titles(), ["Fix crash", "Add sounds"], "{behind:?}");
        assert_eq!(launcher.screen().list().selected, Some(0), "{behind:?}");
    }
}

#[test]
fn the_dropdown_and_the_action_panel_replace_each_other() {
    let mut launcher = opened("pulls");
    let panel_open = |launcher: &Harness| launcher.screen().action_panel.is_some();
    open_dropdown(&mut launcher);

    launcher.press_shortcut(Shortcut::ctrl("K"));
    assert_eq!((panel_open(&launcher), open_list(&launcher)), (true, None));

    launcher.press_shortcut(Shortcut::ctrl("P"));
    assert!(!panel_open(&launcher));
    assert!(open_list(&launcher).is_some());

    launcher.right_click(Target::Result(0));
    assert_eq!((panel_open(&launcher), open_list(&launcher)), (true, None));
}

#[test]
fn actions_dont_run_behind_the_open_dropdown() {
    let mut launcher = opened("pulls");
    open_dropdown(&mut launcher);

    launcher.press_shortcut(Shortcut::ctrl("Enter"));
    launcher.settle();

    assert!(open_list(&launcher).is_some());
    assert_eq!(launcher.effects().iter().filter(|e| matches!(e, Effect::CopyToClipboard { .. })).count(), 0);
}

#[test]
fn the_dropdown_is_closed_when_the_launcher_is_opened_again() {
    let mut launcher = opened("pulls");
    choose(&mut launcher, "closed");
    open_dropdown(&mut launcher);

    launcher.hotkey();
    launcher.hotkey();
    launcher.settle();

    assert_eq!(open_list(&launcher), None);
    assert_eq!(shown_choice(&launcher).as_deref(), Some("Closed"));
}

#[test]
fn an_action_asking_for_ctrl_p_doesnt_get_it() {
    let mut launcher = opened("pulls");
    launcher.press_shortcut(Shortcut::ctrl("K"));
    let panel = launcher.screen().action_panel.expect("the Action Panel");
    let asks = panel.actions.iter().find(|a| a.title == "Copy Quietly").expect("the Action");
    assert_eq!(asks.shortcut, None);

    launcher.press_shortcut(Shortcut::ctrl("P"));
    assert!(open_list(&launcher).is_some());
    launcher.press(Key::Escape);
    launcher.press(Key::Escape);
    launcher.type_over("plain ");
    launcher.settle();
    assert_eq!(launcher.titles(), ["Plain"]);
    launcher.press_shortcut(Shortcut::ctrl("P"));
    launcher.settle();

    assert_eq!(launcher.screen().list().dropdown, None);
    assert_eq!(launcher.effects().iter().filter(|e| matches!(e, Effect::CopyToClipboard { .. })).count(), 0);
}

struct DataFolder(PathBuf);

impl DataFolder {
    fn new(test: &str) -> Self {
        let path = std::env::temp_dir().join(format!("ilao-dropdown-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        Self(path)
    }

    fn started(&self, keyword: &str) -> Harness {
        opened_with(keyword, Options { data_folder: Some(self.0.clone()), ..Options::default() })
    }
}

impl Drop for DataFolder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_stored_choice_comes_back_after_a_restart_and_on_change_hears_of_it() {
    let data = DataFolder::new("restart");
    let mut launcher = data.started("repos");
    assert_eq!(shown_choice(&launcher).as_deref(), Some("My Repos"));
    assert_eq!(launcher.titles(), ["Showing mine"]);
    choose(&mut launcher, "all");
    assert_eq!(launcher.titles(), ["Showing all"]);
    drop(launcher);

    let launcher = data.started("repos");
    assert_eq!(shown_choice(&launcher).as_deref(), Some("All Repos"));
    assert_eq!(launcher.titles(), ["Showing all"]);
    drop(launcher);

    assert_eq!(shown_choice(&data.started("forks")).as_deref(), Some("My Repos"), "another Command's own choice");
}

#[test]
fn a_stored_choice_wins_over_the_value_the_plugin_starts_with() {
    let data = DataFolder::new("controlled");
    choose(&mut data.started("stored"), "closed");

    let launcher = data.started("stored");

    assert_eq!(shown_choice(&launcher).as_deref(), Some("Closed"));
    assert_eq!(launcher.titles(), ["State closed"]);
}

#[test]
fn a_choice_that_isnt_stored_lasts_until_the_view_closes() {
    let data = DataFolder::new("unstored");
    choose(&mut data.started("pulls"), "closed");

    assert_eq!(shown_choice(&data.started("pulls")).as_deref(), Some("Open"));
}

#[test]
fn a_stored_choice_comes_back_once_the_option_for_it_has_loaded() {
    let data = DataFolder::new("late");
    let mut launcher = data.started("repos");
    launcher.press(Key::Enter);
    launcher.settle();
    choose(&mut launcher, "ilao");
    drop(launcher);

    let mut launcher = data.started("repos");
    assert_eq!(shown_choice(&launcher).as_deref(), Some("My Repos"));
    launcher.press(Key::Enter);
    launcher.settle();

    assert_eq!(shown_choice(&launcher).as_deref(), Some("ilao"));
    assert_eq!(launcher.titles(), ["Showing ilao"]);
}

#[test]
fn options_that_load_while_the_dropdown_is_open_keep_the_selected_one() {
    let mut launcher = opened("repos");
    launcher.press(Key::Enter);
    open_dropdown(&mut launcher);
    assert_eq!(options(&launcher), ["All Repos", "My Repos"]);

    launcher.settle();

    assert_eq!(options(&launcher), ["ilao", "All Repos", "My Repos"]);
    assert_eq!(selected_option(&launcher).as_deref(), Some("My Repos"));
}

#[test]
fn a_plugin_that_keeps_its_value_refuses_the_choice() {
    let mut launcher = opened("refusing");

    choose(&mut launcher, "closed");

    assert_eq!(shown_choice(&launcher).as_deref(), Some("Open"));
}

#[test]
fn an_error_in_on_change_shows_a_toast_and_leaves_the_view() {
    let mut launcher = opened("broken");

    choose(&mut launcher, "closed");

    let toast = launcher.screen().toast.expect("a toast");
    assert_eq!((toast.title.as_str(), toast.message.as_str()), ("Pulls failed", "Error: no such state"));
    assert_eq!(launcher.titles(), ["Still here"]);
}

#[test]
fn a_view_above_has_no_dropdown_of_the_one_beneath() {
    let mut launcher = opened("pulls");
    choose(&mut launcher, "closed");
    launcher.press_shortcut(Shortcut::ctrl("K"));
    launcher.type_text("Open Plain");
    launcher.press(Key::Enter);
    launcher.settle();
    assert_eq!(launcher.titles(), ["Plain"]);
    assert_eq!(launcher.screen().list().dropdown, None);

    launcher.press(Key::Escape);
    launcher.settle();

    assert_eq!(shown_choice(&launcher).as_deref(), Some("Closed"));
    assert_eq!(launcher.titles(), ["Fix crash", "Add sounds"]);
}

#[test]
fn a_choice_that_failed_isnt_stored() {
    let data = DataFolder::new("failed");
    choose(&mut data.started("broken"), "closed");

    let launcher = data.started("broken");

    assert_eq!(shown_choice(&launcher).as_deref(), Some("Open"));
    assert_eq!(launcher.titles(), ["Still here"]);
}

#[test]
fn the_top_result_stays_selected_when_a_choice_loads_its_results() {
    let network = FakeNetwork::default();
    network.answer("https://example.test/closed", 200, "Fix crash,Add sounds");
    network.answer("https://example.test/all", 200, "Add tabs,Fix crash,Add sounds");
    let mut launcher = opened_with("fetched", Options { network: network.shared(), ..Options::default() });
    assert_eq!(launcher.titles(), ["Fix crash", "Add sounds"]);

    choose(&mut launcher, "all");

    assert_eq!(launcher.titles(), ["Add tabs", "Fix crash", "Add sounds"]);
    assert_eq!(launcher.screen().list().selected, Some(0));
}

#[test]
fn a_chosen_option_that_goes_away_isnt_chosen_again_when_it_returns() {
    let mut launcher = opened("repos");
    let mut load = |launcher: &mut Harness| {
        launcher.press(Key::Enter);
        launcher.settle();
    };
    load(&mut launcher);
    choose(&mut launcher, "ilao");
    assert_eq!(launcher.titles(), ["Showing ilao"]);

    load(&mut launcher);
    assert_eq!(launcher.titles(), ["Showing mine"]);
    load(&mut launcher);

    assert_eq!(shown_choice(&launcher).as_deref(), Some("My Repos"));
    assert_eq!(launcher.titles(), ["Showing mine"]);
}

#[test]
fn a_second_choice_made_before_the_first_is_drawn_wins() {
    let mut launcher = opened("pulls");
    for option in ["closed", "open"] {
        open_dropdown(&mut launcher);
        launcher.type_text(option);
        launcher.press(Key::Enter);
    }
    launcher.settle();

    assert_eq!(shown_choice(&launcher).as_deref(), Some("Open"));
    assert_eq!(launcher.titles(), ["Add tabs"]);
}

#[test]
fn ctrl_p_leaves_the_action_panel_open_where_there_is_no_dropdown() {
    let mut launcher = opened("plain");
    launcher.press_shortcut(Shortcut::ctrl("K"));

    launcher.press_shortcut(Shortcut::ctrl("P"));

    assert!(launcher.screen().action_panel.is_some());
}

#[test]
fn the_dropdown_works_while_practising_in_the_setup() {
    let (deliver, received) = plugin_inbox();
    let manifest: Manifest = serde_json::from_str(MANIFEST).unwrap();
    let plugin = TypeScriptPlugin::new(manifest, SOURCE.into(), deliver);
    let mut launcher = Harness::new(vec![Box::new(plugin)]).receiving_from(received);
    launcher.first_start();
    for _ in 0..3 {
        launcher.press(Key::Enter);
    }
    launcher.type_text("pulls ");
    launcher.settle();

    choose(&mut launcher, "closed");

    assert_eq!(launcher.titles(), ["Fix crash", "Add sounds"]);
    assert!(launcher.screen().setup.is_some());
}
