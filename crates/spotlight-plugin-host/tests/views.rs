mod common;

use std::time::Duration;

use common::{FakeCatalog, START_MENU, plugin_inbox};
use spotlight_core::{Key, Toast, View, protocol::Manifest, testing::Harness};
use spotlight_plugin_host::{
    rust_plugins,
    typescript::{Limits, TypeScriptPlugin},
};

const GREEK: &str = r#"{ "id": "greek", "name": "Greek", "apiVersion": 1,
    "commands": [{ "id": "browse", "title": "Browse Greek", "mode": "view", "keyword": "greek" }] }"#;

// Speaks the View protocol directly, the way @spotlight/api's runtime does. Its one Action
// adds a letter at the top and sends the View again.
const LETTERS: &str = r#"
    let letters = ["Alpha", "Beta", "Gamma"];
    const list = () => JSON.stringify({
        results: letters.map((title) => ({ id: title, title, actions: [{ id: "0", title: "Add Zeta" }] })),
        filtering: true,
    });
    export default { commands: { browse: null }, __view: {
        open: () => list(),
        search: () => JSON.stringify({ results: [{ id: "asked", title: "Asked the Plugin" }], filtering: false }),
        act: () => { letters = ["Zeta", ...letters]; return list(); },
        close: () => {},
    } };"#;

fn launcher_with_greek() -> Harness {
    launcher_running(LETTERS)
}

fn launcher_running(source: &str) -> Harness {
    launcher_with_limits(source, Limits::default())
}

fn launcher_with_limits(source: &str, limits: Limits) -> Harness {
    let (deliver, received) = plugin_inbox();
    let manifest: Manifest = serde_json::from_str(GREEK).unwrap();
    let mut plugins = rust_plugins(Box::new(FakeCatalog::with(START_MENU)));
    plugins.push(Box::new(TypeScriptPlugin::with_limits(manifest, source.into(), deliver, limits)));
    let mut launcher = Harness::new(plugins).receiving_from(received);
    launcher.hotkey();
    launcher.type_text("greek ");
    launcher.wait_for_answer();
    launcher
}

fn selected_title(launcher: &Harness) -> String {
    let list = launcher.screen().list().clone();
    list.results[list.selected.unwrap()].title.clone()
}

#[test]
fn the_launcher_filters_a_list_that_does_not_search_for_itself() {
    let mut launcher = launcher_with_greek();
    assert_eq!(launcher.titles(), ["Alpha", "Beta", "Gamma"]);

    launcher.type_over("gam");

    assert_eq!(launcher.titles(), ["Gamma"]);
}

#[test]
fn a_view_sent_again_keeps_the_selected_result_and_the_search() {
    let mut launcher = launcher_with_greek();
    launcher.type_over("a");
    launcher.press(Key::Down);
    assert_eq!(selected_title(&launcher), "Beta");

    launcher.press(Key::Enter);
    launcher.wait_for_answer();
    launcher.wait_for_answer();

    assert!(matches!(launcher.screen().view, View::Command(_)));
    assert_eq!(launcher.screen().list().query, "a");
    assert_eq!(launcher.titles(), ["Zeta", "Alpha", "Beta", "Gamma"]);
    assert_eq!(selected_title(&launcher), "Beta");
}

#[test]
fn a_view_that_throws_shows_a_toast() {
    let source = r#"export default { commands: { browse: null }, __view: {
        open: () => { throw new TypeError("snippets is undefined"); }, close: () => {} } };"#;

    let launcher = launcher_running(source);

    let toast = Toast { title: "Greek failed".into(), message: "TypeError: snippets is undefined".into() };
    assert_eq!(launcher.screen().toast, Some(toast));
    assert!(matches!(launcher.screen().view, View::Command(_)));
}

#[test]
fn a_view_whose_plugin_was_stopped_opens_again_and_keeps_working() {
    let source = r#"export default { commands: { browse: null }, __view: {
        open: () => JSON.stringify({ results: [{ id: "spin", title: "Spin", actions: [{ id: "0", title: "Spin Forever" }] }],
            filtering: true }),
        act: () => { for (;;) {} },
        close: () => {},
    } };"#;
    let quick = Limits { run: Duration::from_millis(200), ..Limits::default() };
    let mut launcher = launcher_with_limits(source, quick);
    let stopped = Some(Toast { title: "Greek stopped".into(), message: "It took longer than 200 ms.".into() });

    launcher.press(Key::Enter);
    launcher.wait_for_answer();
    launcher.wait_for_answer();
    assert_eq!(launcher.screen().toast, stopped);
    assert_eq!(launcher.titles(), ["Spin"]);

    launcher.press(Key::Enter);
    launcher.wait_for_answer();
    assert_eq!(launcher.screen().toast, stopped);
}
