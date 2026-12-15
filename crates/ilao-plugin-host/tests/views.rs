mod common;

use std::time::Duration;

use common::{FakeCatalog, START_MENU, plugin_inbox, wait_until};
use ilao_core::{Accessory, Icon, Key, Symbol, Toast, View, protocol::Manifest, testing::Harness};
use ilao_plugin_host::{
    rust_plugins,
    typescript::{Limits, TypeScriptPlugin},
};

const GREEK: &str = r#"{ "id": "greek", "name": "Greek", "apiVersion": 1,
    "commands": [{ "id": "browse", "title": "Browse Greek", "mode": "view", "keyword": "greek" }] }"#;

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

    let toast = Toast::problem("Greek failed", "TypeError: snippets is undefined");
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
    let stopped = Some(Toast::problem("Greek stopped", "It took longer than 200 ms."));

    launcher.press(Key::Enter);
    wait_until(&mut launcher, |l| l.screen().toast.is_some());
    assert_eq!(launcher.screen().toast, stopped);
    wait_until(&mut launcher, |l| l.titles() == ["Spin"]);

    launcher.press(Key::Enter);
    wait_until(&mut launcher, |l| l.screen().toast.is_some());
    assert_eq!(launcher.screen().toast, stopped);
}

fn launcher_showing_icon(icon: &str) -> Harness {
    launcher_running(&format!(
        r#"export default {{ commands: {{ browse: null }}, __view: {{
            open: () => JSON.stringify({{ results: [{{ id: "a", title: "Alpha", icon: {icon} }}], filtering: true }}),
            close: () => {{}} }} }};"#
    ))
}

#[test]
fn a_row_shows_a_symbol_on_a_tile_of_the_colour_its_plugin_chose() {
    let launcher = launcher_showing_icon(r##"{ type: "symbol", symbol: "clipboard", color: "#8e4ec6" }"##);

    let icon = Icon::Symbol { symbol: Symbol::Clipboard, color: Some("#8e4ec6".parse().unwrap()), tile: None };
    assert_eq!(launcher.screen().list().results[0].icon, Some(icon));
}

#[test]
fn a_view_naming_a_symbol_that_does_not_exist_fails_and_says_which() {
    let launcher = launcher_showing_icon(r#"{ type: "symbol", symbol: "clipbaord" }"#);

    let toast = launcher.screen().toast.clone().expect("a toast");
    assert_eq!(toast.title, "Greek failed");
    assert!(toast.message.contains("clipbaord"), "{}", toast.message);
}

#[test]
fn a_view_with_a_colour_that_is_not_hex_fails_and_says_how_to_write_one() {
    let launcher = launcher_showing_icon(r#"{ type: "symbol", symbol: "clipboard", color: "purple" }"#);

    let toast = launcher.screen().toast.clone().expect("a toast");
    assert_eq!(toast.title, "Greek failed");
    assert!(toast.message.contains("#rrggbb"), "{}", toast.message);
}

fn launcher_showing_accessories(accessories: &str) -> Harness {
    launcher_running(&format!(
        r#"export default {{ commands: {{ browse: null }}, __view: {{
            open: () => JSON.stringify({{ results: [{{ id: "a", title: "Alpha", accessories: {accessories} }}], filtering: true }}),
            close: () => {{}} }} }};"#
    ))
}

#[test]
fn a_rows_accessories_reach_the_screen_in_order() {
    let launcher = launcher_showing_accessories(
        r##"[{ type: "text", text: "12 MB" }, { type: "tag", text: "New", color: "#30a46c" },
            { type: "keys", keys: ["Ctrl", "Alt", "V"] }, { type: "state", on: false }]"##,
    );

    assert_eq!(
        launcher.screen().list().results[0].accessories,
        [
            Accessory::Text { text: "12 MB".into() },
            Accessory::Tag { text: "New".into(), color: Some("#30a46c".parse().unwrap()) },
            Accessory::Keys { keys: vec!["Ctrl".into(), "Alt".into(), "V".into()] },
            Accessory::State { on: false },
        ]
    );
}

#[test]
fn a_tag_with_a_colour_that_is_not_hex_fails_the_view() {
    let launcher = launcher_showing_accessories(r#"[{ type: "tag", text: "New", color: "green" }]"#);

    let toast = launcher.screen().toast.clone().expect("a toast");
    assert_eq!(toast.title, "Greek failed");
    assert!(toast.message.contains("#rrggbb"), "{}", toast.message);
}
