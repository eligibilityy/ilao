mod common;

use common::{FakeCatalog, START_MENU, plugin_inbox};
use spotlight_core::{Effect, Key, Shortcut, protocol::Manifest, testing::Harness};
use spotlight_plugin_host::{rust_plugins, typescript::TypeScriptPlugin};

const MANIFEST: &str = include_str!("plugins/later/manifest.json");
const SOURCE: &str = include_str!(concat!(env!("OUT_DIR"), "/test-plugins/later.js"));

fn in_later() -> Harness {
    let (deliver, received) = plugin_inbox();
    let manifest: Manifest = serde_json::from_str(MANIFEST).unwrap();
    let mut plugins = rust_plugins(Box::new(FakeCatalog::with(START_MENU)));
    plugins.push(Box::new(TypeScriptPlugin::new(manifest, SOURCE.into(), deliver)));
    let mut launcher = Harness::new(plugins).receiving_from(received);
    launcher.hotkey();
    launcher.type_text("later ");
    launcher.wait_for_answer();
    launcher
}

#[test]
fn state_set_when_an_effects_promise_settles_shows_at_once() {
    let launcher = in_later();

    assert_eq!(launcher.titles(), ["Count 0", "Loaded"]);
}

#[test]
fn an_async_action_that_sets_state_sends_the_view_again() {
    let mut launcher = in_later();

    launcher.press(Key::Enter);
    launcher.wait_for_answer();
    launcher.wait_for_answer();

    assert_eq!(launcher.titles(), ["Count 1", "Loaded"]);
}

#[test]
fn an_async_action_can_still_paste() {
    let mut launcher = in_later();

    launcher.press_shortcut(Shortcut::ctrl("Enter"));
    launcher.wait_for_answer();

    assert!(launcher.effects().contains(&Effect::Paste { text: "pasted later".into() }));
}
