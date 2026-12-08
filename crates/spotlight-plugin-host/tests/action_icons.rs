mod common;

use common::{FakeCatalog, FakeDesktop, START_MENU, plugin_inbox, wait_until};
use spotlight_core::{Accessory, Copied, Key, Layout, Shortcut, Target, View, protocol::FieldValue, testing::Harness};
use spotlight_plugin_host::{FileIndex, FoundFile, IndexUnavailable, builtin_plugins};

struct SomeFiles;

impl FileIndex for SomeFiles {
    fn search(&self, _query: &str, _limit: usize) -> Result<Vec<FoundFile>, IndexUnavailable> {
        Ok(vec![FoundFile { path: r"C:\Users\me\report.pdf".into() }])
    }
}

fn launcher() -> Harness {
    let (deliver, received) = plugin_inbox();
    let desktop = FakeDesktop::with_windows(&[(11, "Inbox - Mail", "Outlook", 200)]).shared();
    let plugins = builtin_plugins(
        Box::new(FakeCatalog::with(START_MENU)),
        Box::new(SomeFiles),
        desktop,
        common::offline(),
        deliver,
    );
    Harness::new(plugins).receiving_from(received)
}

fn search(launcher: &mut Harness, query: &str) {
    if !launcher.screen().visible {
        launcher.hotkey();
    }
    launcher.type_over(query);
}

fn search_answered_later(launcher: &mut Harness, query: &str) {
    search(launcher, query);
    launcher.wait_for_answer();
}

fn view_title(launcher: &Harness) -> String {
    match launcher.screen().view {
        View::Command(view) => view.title,
        View::RootSearch(_) => "Root Search".into(),
    }
}

fn actions_without_icons(launcher: &mut Harness) -> Vec<String> {
    let list = launcher.screen().list().clone();
    let row_count = if list.layout == Layout::Form { 1 } else { list.results.len() };
    assert!(row_count > 0, "nothing to check in {}", view_title(launcher));
    let mut missing = vec![];
    for at in 0..row_count {
        if list.layout != Layout::Form {
            launcher.click(Target::Result(at));
        }
        launcher.press_shortcut(Shortcut::ctrl("K"));
        let panel = launcher.screen().action_panel.expect("the Action Panel is open");
        let title = &list.results[at].title;
        assert!(!panel.actions.is_empty(), "{title} has no Actions to check");
        missing.extend(panel.actions.iter().filter(|a| a.icon.is_none()).map(|a| format!("{title}: {}", a.title)));
        launcher.press(Key::Escape);
    }
    missing
}

fn assert_all_have_icons(launcher: &mut Harness, view: &str) {
    assert_eq!(view_title(launcher), view);
    let missing = actions_without_icons(launcher);
    assert!(missing.is_empty(), "Actions without an icon in {view}: {missing:#?}");
}

#[test]
fn every_action_on_a_root_search_row_has_an_icon() {
    let mut launcher = launcher();

    for query in ["quit", "paint", "display", "2+2", "!g cats", "!", "zzqx"] {
        search_answered_later(&mut launcher, query);
        assert_all_have_icons(&mut launcher, "Root Search");
    }
}

#[test]
fn every_action_in_the_rust_built_in_views_has_an_icon() {
    let mut clipboard = launcher();
    clipboard.copied(Copied::Text { text: "hello".into() });
    search(&mut clipboard, "clip ");
    assert_all_have_icons(&mut clipboard, "Clipboard History");

    let mut files = launcher();
    search_answered_later(&mut files, "f report");
    assert_all_have_icons(&mut files, "Search Files");

    let mut windows = launcher();
    search(&mut windows, "w ");
    assert_all_have_icons(&mut windows, "Switch Windows");

    let mut quit_apps = launcher();
    search(&mut quit_apps, "quit apps");
    quit_apps.press(Key::Enter);
    assert_all_have_icons(&mut quit_apps, "Quit Apps");
}

#[test]
fn every_action_in_the_typescript_built_in_views_has_an_icon() {
    for (query, view) in
        [("snip ", "Search Snippets"), ("bangs ", "Manage Bangs"), ("e smile", "Search Emoji & Symbols")]
    {
        let mut launcher = launcher();
        search_answered_later(&mut launcher, query);
        assert_all_have_icons(&mut launcher, view);
    }
}

#[test]
fn every_action_on_a_custom_bang_has_an_icon() {
    let mut launcher = launcher();
    search_answered_later(&mut launcher, "bangs ");
    launcher.press_shortcut(Shortcut::ctrl("N"));
    wait_until(&mut launcher, |l| l.screen().list().layout == Layout::Form);
    launcher.fill("keyword", FieldValue::text("mine"));
    launcher.fill("name", FieldValue::text("My Wiki"));
    launcher.fill("url", FieldValue::text("https://wiki.example/search?q={query}"));
    launcher.press_shortcut(Shortcut::ctrl("Enter"));
    wait_until(&mut launcher, |l| l.titles().first().is_some_and(|t| t == "My Wiki"));

    assert_all_have_icons(&mut launcher, "Manage Bangs");
}

#[test]
fn every_action_in_the_built_in_forms_has_an_icon() {
    for (query, form) in [("snip ", "Create Snippet"), ("bangs ", "Add Bang")] {
        let mut launcher = launcher();
        search_answered_later(&mut launcher, query);
        launcher.press_shortcut(Shortcut::ctrl("N"));
        wait_until(&mut launcher, |l| l.screen().list().layout == Layout::Form);
        assert_all_have_icons(&mut launcher, form);
    }
}

fn open_in_settings(launcher: &mut Harness, title: &str) {
    launcher.type_over(title);
    let at = launcher.titles().iter().position(|t| t == title);
    let at = at.unwrap_or_else(|| panic!("no {title} in {:?}", launcher.titles()));
    launcher.click(Target::Result(at));
    launcher.press(Key::Enter);
}

fn in_settings(path: &[&str]) -> Harness {
    let mut launcher = launcher();
    search(&mut launcher, "Open Settings");
    launcher.press(Key::Enter);
    for title in path {
        open_in_settings(&mut launcher, title);
    }
    launcher
}

#[test]
fn every_action_in_the_settings_views_has_an_icon() {
    for (path, view) in [
        (&[][..], "Settings"),
        (&["Theme"], "Theme"),
        (&["Clipboard History"], "Clipboard History"),
        (&["Bangs"], "Bangs"),
        (&["Hotkey"], "Change Hotkey"),
        (&["Clipboard History", "Clipboard History Settings"], "Clipboard History Settings"),
    ] {
        let mut launcher = in_settings(path);
        assert_all_have_icons(&mut launcher, view);
    }
}

#[test]
fn enabling_a_disabled_plugin_has_an_icon() {
    let mut launcher = in_settings(&[]);
    launcher.type_over("Calculator");
    launcher.press_shortcut(Shortcut::ctrl("K"));
    launcher.type_text("Disable Plugin");
    launcher.press(Key::Enter);
    launcher.type_over("Calculator");
    launcher.press_shortcut(Shortcut::ctrl("K"));

    let panel = launcher.screen().action_panel.expect("the Action Panel is open");
    let enable = panel.actions.iter().find(|a| a.title == "Enable Plugin").expect("the Plugin is disabled");
    assert!(enable.icon.is_some());
}

#[test]
fn the_keyword_form_has_an_icon_on_its_action() {
    let mut launcher = in_settings(&["Clipboard History"]);
    let rows = launcher.screen().list().results.clone();
    let has_keyword =
        |r: &&spotlight_core::ResultRow| r.accessories.iter().any(|a| matches!(a, Accessory::Keys { .. }));
    let command = rows.iter().position(|r| has_keyword(&r)).expect("a Command with a Keyword");
    launcher.click(Target::Result(command));
    launcher.press_shortcut(Shortcut::ctrl("K"));
    launcher.type_text("Change Keyword");
    launcher.press(Key::Enter);

    assert_all_have_icons(&mut launcher, "Keyword for Clipboard History");
}
