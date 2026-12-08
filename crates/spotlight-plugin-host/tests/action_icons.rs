mod common;

use common::{FakeCatalog, FakeDesktop, START_MENU, plugin_inbox, wait_until};
use spotlight_core::{Copied, Key, Layout, Shortcut, Target, View, protocol::FieldValue, testing::Harness};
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

#[test]
fn every_action_on_a_settings_row_has_an_icon() {
    let mut launcher = launcher();
    launcher.settings_file(
        r#"{ "hotkey": "Ctrl+Space", "keywords": { "clipboard-history/clipboard-history": "cb" },
            "hotkeys": { "clipboard-history/pause-clipboard-history": "Ctrl+Alt+P" },
            "plugins": { "clipboard-history": { "retentionDays": 7 } } }"#,
    );
    launcher.hotkey_registered("Ctrl+Space");
    search(&mut launcher, "Open Settings");
    launcher.press(Key::Enter);
    let mut missing = vec![];
    for page in ["General", "Clipboard History"] {
        launcher.type_over(page);
        launcher.press(Key::Enter);
        let list = launcher.screen().list().clone();
        for (at, row) in list.results.iter().enumerate() {
            launcher.click(Target::Result(at));
            launcher.press_shortcut(Shortcut::ctrl("K"));
            let Some(panel) = launcher.screen().action_panel else { continue };
            let title = &row.title;
            missing.extend(panel.actions.iter().filter(|a| a.icon.is_none()).map(|a| format!("{title}: {}", a.title)));
            launcher.press(Key::Escape);
        }
    }
    assert!(missing.is_empty(), "Actions without an icon in Settings: {missing:#?}");
}
