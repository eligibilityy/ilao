mod common;

use std::sync::{Arc, Mutex};

use common::plugin_inbox;
use ilao_core::{
    Effect, Key,
    protocol::{Answer, CommandRun, Manifest, Plugin, Request, ViewAnswer, ViewQuery, ViewSpec},
    testing::Harness,
};
use ilao_plugin_host::typescript::TypeScriptPlugin;

const MANIFEST: &str = r#"{ "id": "words", "name": "Words", "apiVersion": 1, "permissions": ["selected-text"],
    "commands": [
        { "id": "count", "title": "Count Words", "selectedText": true },
        { "id": "read", "title": "Read Aloud", "mode": "view", "keyword": "say", "selectedText": true },
        { "id": "stop", "title": "Stop Reading" }
    ],
    "fallbacks": [{ "id": "count", "title": "Count {query}" }] }"#;

const HOTKEYS: &str = r#"{ "hotkeys": { "words/count": "Ctrl+Alt+C", "words/read": "Ctrl+Alt+R" } }"#;

type Started = (String, Option<String>);

#[derive(Clone, Default)]
struct Words(Arc<Mutex<Vec<Started>>>);

impl Plugin for Words {
    fn manifest(&self) -> Manifest {
        serde_json::from_str(MANIFEST).unwrap()
    }

    fn run_command(&mut self, run: &CommandRun) -> Answer {
        self.started(&run.command_id, run.selected_text.as_deref());
        Answer::Now(vec![Request::Hud { message: "Done".into() }])
    }

    fn view_results(&mut self, query: &ViewQuery) -> ViewAnswer {
        self.started(&query.command_id, query.selected_text.as_deref());
        ViewAnswer::Now(ViewSpec::default())
    }
}

impl Words {
    fn started(&self, command: &str, selected: Option<&str>) {
        self.0.lock().unwrap().push((command.into(), selected.map(String::from)));
    }

    fn got(&self) -> Vec<Started> {
        self.0.lock().unwrap().clone()
    }
}

fn got(command: &str, selected: Option<&str>) -> Started {
    (command.into(), selected.map(String::from))
}

fn hidden() -> (Harness, Words) {
    let words = Words::default();
    let mut launcher = Harness::new(vec![Box::new(words.clone())]);
    launcher.settings_file(HOTKEYS);
    launcher.command_hotkey_registered("Ctrl+Alt+C");
    launcher.command_hotkey_registered("Ctrl+Alt+R");
    (launcher, words)
}

fn found(title: &str) -> (Harness, Words) {
    let (mut launcher, words) = hidden();
    launcher.hotkey();
    launcher.type_text(title);
    assert_eq!(launcher.titles()[0], title);
    (launcher, words)
}

fn is_asked(launcher: &Harness) -> bool {
    launcher.effects().iter().any(|e| matches!(e, Effect::ReadSelectedText { .. }))
}

#[test]
fn a_hotkey_reads_the_text_before_the_view_shows() {
    let (mut launcher, words) = hidden();
    launcher.press_command_hotkey("Ctrl+Alt+R");
    assert!(is_asked(&launcher));
    assert!(!launcher.screen().visible);
    assert_eq!(words.got(), []);

    launcher.selected_text(Some("serendipity"));

    assert!(launcher.screen().visible);
    assert_eq!(words.got(), [got("read", Some("serendipity"))]);
}

#[test]
fn a_hotkey_runs_a_no_view_command_without_showing_the_launcher() {
    let (mut launcher, words) = hidden();
    launcher.press_command_hotkey("Ctrl+Alt+C");
    launcher.selected_text(Some("two words"));

    assert_eq!(words.got(), [got("count", Some("two words"))]);
    assert!(!launcher.effects().contains(&Effect::Show));
}

#[test]
fn from_root_search_a_view_opens_once_the_text_is_read() {
    let (mut launcher, words) = found("Read Aloud");
    launcher.press(Key::Enter);
    launcher.press(Key::Enter);
    assert_eq!(words.got(), []);
    assert!(launcher.screen().visible);

    launcher.selected_text(Some("serendipity"));

    assert_eq!(words.got(), [got("read", Some("serendipity"))]);
    assert!(launcher.screen().visible);
}

#[test]
fn from_root_search_a_no_view_command_runs_once_the_text_is_read() {
    let (mut launcher, words) = found("Count Words");
    launcher.press(Key::Enter);
    assert_eq!(words.got(), []);

    launcher.selected_text(Some("two words"));
    assert_eq!(words.got(), [got("count", Some("two words"))]);
    assert!(launcher.effects().contains(&Effect::hud("Done")));
    assert!(!launcher.screen().visible);
}

#[test]
fn nothing_selected_still_starts_the_command() {
    for nothing in [None, Some(""), Some(" \r\n")] {
        let (mut launcher, words) = hidden();
        launcher.press_command_hotkey("Ctrl+Alt+R");
        launcher.selected_text(nothing);
        assert_eq!(words.got(), [got("read", None)]);
    }
}

#[test]
fn a_command_that_does_not_use_it_never_reads_it() {
    let (mut launcher, words) = found("Stop Reading");
    launcher.press(Key::Enter);

    assert!(!is_asked(&launcher));
    assert_eq!(words.got(), [got("stop", None)]);
}

#[test]
fn typed_text_wins_and_nothing_is_read() {
    let (mut launcher, words) = hidden();
    launcher.hotkey();
    launcher.type_text("say hello");
    assert!(!is_asked(&launcher));
    assert_eq!(words.got(), [got("read", None)]);

    let (mut launcher, words) = hidden();
    launcher.hotkey();
    launcher.type_text("hello there");
    assert_eq!(launcher.titles()[0], "Count hello there");
    launcher.press(Key::Enter);
    assert!(!is_asked(&launcher));
    assert_eq!(words.got(), [got("count", None)]);
}

#[test]
fn an_answer_after_the_user_moved_on_is_dropped() {
    let moves: [fn(&mut Harness); 3] = [|l| l.type_text("x"), |l| l.press(Key::Escape), |l| l.press(Key::Down)];
    for moved_on in moves {
        let (mut launcher, words) = found("Read Aloud");
        launcher.press(Key::Enter);
        moved_on(&mut launcher);
        launcher.selected_text(Some("serendipity"));
        assert_eq!(words.got(), []);
    }

    let (mut launcher, words) = hidden();
    launcher.press_command_hotkey("Ctrl+Alt+R");
    launcher.hotkey();
    launcher.selected_text(Some("serendipity"));
    assert_eq!(words.got(), []);
}

#[test]
fn only_the_newest_reading_counts() {
    let (mut launcher, words) = hidden();
    launcher.press_command_hotkey("Ctrl+Alt+R");
    let first = launcher.reading().expect("a reading");
    launcher.press_command_hotkey("Ctrl+Alt+C");
    launcher.selected_text_read(first, Some("old"));
    assert_eq!(words.got(), []);

    launcher.selected_text(Some("new"));
    assert_eq!(words.got(), [got("count", Some("new"))]);
}

#[test]
fn using_it_without_the_permission_is_refused() {
    let without = MANIFEST.replace(r#""permissions": ["selected-text"],"#, "");
    let manifest: Manifest = serde_json::from_str(&without).unwrap();

    let problem = "Count Words uses Selected Text, so the Plugin needs the \"selected-text\" Permission.";
    assert_eq!(manifest.problem().as_deref(), Some(problem));
    assert_eq!(serde_json::from_str::<Manifest>(MANIFEST).unwrap().problem(), None);
}

fn typescript(source: &str, manifest: &str) -> Harness {
    let (deliver, received) = plugin_inbox();
    let plugin = TypeScriptPlugin::new(serde_json::from_str(manifest).unwrap(), source.into(), deliver);
    let mut launcher = Harness::new(vec![Box::new(plugin)]).receiving_from(received);
    launcher.settings_file(HOTKEYS);
    launcher.command_hotkey_registered("Ctrl+Alt+C");
    launcher
}

#[test]
fn a_typescript_command_asks_for_it_and_keeps_none_from_before() {
    let source = "export default { commands: { count: () => __ilao.hud(`${__ilao.selectedText()}`) } };";
    let mut launcher = typescript(source, MANIFEST);
    for (selected, said) in [(Some("two words"), "two words"), (None, "undefined")] {
        launcher.press_command_hotkey("Ctrl+Alt+C");
        launcher.selected_text(selected);
        launcher.wait_for_run_answer();
        assert!(launcher.effects().contains(&Effect::hud(said)), "{:?}", launcher.effects());
    }
}

#[test]
fn asking_for_it_without_the_permission_throws() {
    let manifest =
        MANIFEST.replace(r#""permissions": ["selected-text"],"#, "").replace(r#", "selectedText": true"#, "");
    let source = "export default { commands: { count() { \
        try { __ilao.selectedText() } catch (e) { __ilao.hud(e.message) } } } };";
    let mut launcher = typescript(source, &manifest);
    launcher.press_command_hotkey("Ctrl+Alt+C");
    launcher.wait_for_run_answer();

    let told = launcher.effects().iter().any(|e| format!("{e:?}").contains("selected-text"));
    assert!(told, "{:?}", launcher.effects());
}
