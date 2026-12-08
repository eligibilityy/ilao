mod common;

use std::{
    sync::{Arc, Mutex, mpsc},
    time::{Duration, Instant},
};

use common::{FakeCatalog, START_MENU};
use spotlight_core::{Effect, Key, Toast, protocol::Manifest, testing::Harness};
use spotlight_plugin_host::{
    rust_plugins,
    typescript::{Deliver, Limits, TypeScriptPlugin},
};

fn launcher_running(manifest: &str, source: &str, limits: Limits) -> Harness {
    let (inbox, received) = mpsc::channel();
    let inbox = Mutex::new(inbox);
    let deliver: Deliver = Arc::new(move |input| {
        let _ = inbox.lock().unwrap().send(input);
    });
    let manifest: Manifest = serde_json::from_str(manifest).unwrap();
    let mut plugins = rust_plugins(Box::new(FakeCatalog::with(START_MENU)));
    plugins.push(Box::new(TypeScriptPlugin::with_limits(manifest, source.into(), deliver, limits)));
    let mut launcher = Harness::new(plugins).receiving_from(received);
    launcher.hotkey();
    launcher
}

const BROKEN: &str = r#"{ "id": "broken", "name": "Broken", "apiVersion": 1,
    "commands": [{ "id": "go", "title": "Break Everything" }] }"#;

fn run_break_everything(launcher: &mut Harness) {
    launcher.type_text("break everything");
    launcher.press(Key::Enter);
    launcher.wait_for_run_answer();
}

fn toast(title: &str, message: &str) -> Option<Toast> {
    Some(Toast { title: title.into(), message: message.into() })
}

#[test]
fn an_exception_in_a_command_shows_a_toast_and_leaves_the_launcher_open() {
    let source = r#"export default { commands: { go: () => { throw new TypeError("x is undefined"); } } };"#;
    let mut launcher = launcher_running(BROKEN, source, Limits::default());

    run_break_everything(&mut launcher);

    let screen = launcher.screen();
    assert_eq!(screen.toast, toast("Broken failed", "TypeError: x is undefined"));
    assert!(screen.visible);
    assert_eq!(screen.root_search().query, "break everything");
    assert!(!screen.busy);
}

const THROWS: &str = r#"export default { commands: { go: () => { throw new Error("nope"); } } };"#;

#[test]
fn the_toast_goes_away_at_the_next_key() {
    let mut launcher = launcher_running(BROKEN, THROWS, Limits::default());
    run_break_everything(&mut launcher);
    assert!(launcher.screen().toast.is_some());

    launcher.press(Key::Down);

    assert_eq!(launcher.screen().toast, None);
}

#[test]
fn the_toast_goes_away_when_the_query_changes() {
    let mut launcher = launcher_running(BROKEN, THROWS, Limits::default());
    run_break_everything(&mut launcher);

    launcher.type_text("!");

    assert_eq!(launcher.screen().toast, None);
}

#[test]
fn the_toast_is_gone_after_hiding_and_reopening() {
    let mut launcher = launcher_running(BROKEN, THROWS, Limits::default());
    run_break_everything(&mut launcher);

    launcher.press(Key::Escape);
    launcher.hotkey();

    assert_eq!(launcher.screen().toast, None);
}

const LOOPS: &str = r#"export default { commands: { go: () => { for (;;) {} } } };"#;

fn quick() -> Limits {
    Limits { root_search: Duration::from_millis(100), run: Duration::from_millis(200), ..Limits::default() }
}

#[test]
fn a_command_that_loops_forever_is_stopped_after_its_time_limit() {
    let mut launcher = launcher_running(BROKEN, LOOPS, quick());
    let started = Instant::now();

    run_break_everything(&mut launcher);

    assert!(started.elapsed() < Duration::from_secs(2));
    assert_eq!(launcher.screen().toast, toast("Broken stopped", "It took longer than 200 ms."));
    launcher.type_over("disc");
    assert_eq!(launcher.titles(), ["Discord"]);
}

#[test]
fn catching_errors_does_not_stop_the_time_limit() {
    let source = r#"export default { commands: { go: () => { for (;;) { try { for (;;) {} } catch (e) {} } } } };"#;
    let mut launcher = launcher_running(BROKEN, source, quick());

    run_break_everything(&mut launcher);

    assert_eq!(launcher.screen().toast, toast("Broken stopped", "It took longer than 200 ms."));
}

#[test]
fn a_command_that_allocates_without_limit_is_stopped_at_the_memory_cap() {
    let source = r#"export default { commands: { go: () => {
        const hoard = [];
        for (;;) { hoard.push(new Array(10000).fill("spotlight")); }
    } } };"#;
    let limits = Limits { memory: 16 * 1024 * 1024, run: Duration::from_secs(30), ..Limits::default() };
    let mut launcher = launcher_running(BROKEN, source, limits);

    run_break_everything(&mut launcher);

    assert_eq!(launcher.screen().toast, toast("Broken stopped", "It used more than 16 MB of memory."));
}

#[test]
fn calling_an_api_without_its_permission_shows_which_permission_is_missing() {
    let source = r#"export default { commands: { go: () => __spotlight.open("https://out.example") } };"#;
    let mut launcher = launcher_running(BROKEN, source, Limits::default());

    run_break_everything(&mut launcher);

    assert_eq!(launcher.screen().toast, toast("Broken failed", "Error: missing Permission: open"));
}

#[test]
fn a_stopped_plugin_starts_afresh_on_its_next_use() {
    let manifest = r#"{ "id": "counter", "name": "Counter", "apiVersion": 1,
        "commands": [{ "id": "count", "title": "Count Up" }, { "id": "hog", "title": "Hog the CPU" }] }"#;
    let source = r#"let count = 0;
        export default { commands: {
            count: () => __spotlight.setQuery(`counted ${++count}`),
            hog: () => { for (;;) {} },
        } };"#;
    let mut launcher = launcher_running(manifest, source, quick());
    let run = |launcher: &mut Harness, query: &str| {
        launcher.type_over(query);
        launcher.press(Key::Enter);
        launcher.wait_for_answer();
    };
    run(&mut launcher, "count up");
    run(&mut launcher, "count up");
    assert_eq!(launcher.screen().root_search().query, "counted 2");

    run(&mut launcher, "hog the cpu");
    assert_eq!(launcher.screen().toast, toast("Counter stopped", "It took longer than 200 ms."));

    run(&mut launcher, "count up");
    assert_eq!(launcher.screen().root_search().query, "counted 1");
}

#[test]
fn pasting_without_the_paste_permission_is_refused() {
    let source = r#"export default { commands: { go: () => __spotlight.paste("hello") } };"#;
    let mut launcher = launcher_running(BROKEN, source, Limits::default());

    run_break_everything(&mut launcher);

    assert_eq!(launcher.screen().toast, toast("Broken failed", "Error: missing Permission: paste"));
    assert!(!launcher.effects().iter().any(|e| matches!(e, Effect::Paste { .. })));
}

#[test]
fn shutting_down_without_the_system_permission_is_refused() {
    let source = r#"export default { commands: { go: () => __spotlight.system("shut-down") } };"#;
    let mut launcher = launcher_running(BROKEN, source, Limits::default());

    run_break_everything(&mut launcher);

    assert_eq!(launcher.screen().toast, toast("Broken failed", "Error: missing Permission: system"));
    assert!(!launcher.effects().iter().any(|e| matches!(e, Effect::System { .. })));
}

const SEARCHER: &str = r#"{ "id": "searcher", "name": "Searcher", "apiVersion": 1, "rootSearch": true }"#;

#[test]
fn a_root_search_that_loops_forever_adds_nothing_quietly_and_search_goes_on() {
    let source = r#"export default { rootSearch: (query) => {
        if (query === "stuck") { for (;;) {} }
        return [{ id: "echo", title: `Echo ${query}`, ranking: "fromQuery" }];
    } };"#;
    let mut launcher = launcher_running(SEARCHER, source, quick());

    launcher.type_over("stuck");
    launcher.wait_for_answer();
    assert_eq!(launcher.screen().toast, None);

    launcher.type_over("disc");
    launcher.wait_for_answer();
    let titles = launcher.titles();
    assert!(titles.contains(&"Discord".into()) && titles.contains(&"Echo disc".into()), "{titles:?}");
}

#[test]
fn a_plugin_that_loops_while_loading_is_stopped() {
    let source = r#"for (;;) {} export default { commands: { go: () => {} } };"#;
    let mut launcher = launcher_running(BROKEN, source, quick());

    run_break_everything(&mut launcher);

    assert_eq!(launcher.screen().toast, toast("Broken stopped", "It took longer than 200 ms."));
}

const STUCK_BANGS: &str = r#"{ "id": "stuck-bangs", "name": "Stuck Bangs", "apiVersion": 1, "bangs": true,
    "permissions": ["open"] }"#;
const LOOPING_BANGS: &str = r#"export default {
    rootSearch: () => { for (;;) {} },
    runAction: () => __spotlight.open("https://never.example"),
};"#;

#[test]
fn enter_held_for_a_bang_ends_with_a_toast_when_bangs_fails() {
    let mut launcher = launcher_running(STUCK_BANGS, LOOPING_BANGS, quick());

    launcher.type_over("!yt lofi");
    launcher.press(Key::Enter);
    launcher.wait_for_answer();

    assert_eq!(launcher.screen().toast, toast("Stuck Bangs stopped", "It took longer than 100 ms."));
    assert!(launcher.screen().visible);
    assert!(!launcher.effects().iter().any(|e| matches!(e, Effect::Open { .. })));
}

#[test]
fn a_bang_query_that_fails_without_enter_is_quiet() {
    let mut launcher = launcher_running(STUCK_BANGS, LOOPING_BANGS, quick());

    launcher.type_over("!yt lofi");
    launcher.wait_for_answer();

    assert_eq!(launcher.screen().toast, None);
    assert_eq!(launcher.titles(), Vec::<String>::new());
}

#[test]
fn endless_recursion_fails_without_taking_the_launcher_down() {
    let source = r#"const dive = (n) => dive(n + 1) + 1;
        export default { commands: { go: () => dive(0) } };"#;
    let mut launcher = launcher_running(BROKEN, source, Limits::default());

    run_break_everything(&mut launcher);

    assert_eq!(launcher.screen().toast, toast("Broken failed", "RangeError: Maximum call stack size exceeded"));
}

#[test]
fn an_error_that_only_mentions_memory_is_an_ordinary_failure() {
    let source = r#"export default { commands: { go: () => { throw new Error("out of memory"); } } };"#;
    let mut launcher = launcher_running(BROKEN, source, Limits::default());

    run_break_everything(&mut launcher);

    assert_eq!(launcher.screen().toast, toast("Broken failed", "Error: out of memory"));
}

#[test]
fn a_plugin_that_catches_running_out_of_memory_is_still_stopped() {
    let source = r#"const hoard = [];
        export default { commands: { go: () => {
            try { for (;;) { hoard.push(new Array(10000).fill("spotlight")); } } catch (e) {}
            throw new Error("gave up");
        } } };"#;
    let limits = Limits { memory: 16 * 1024 * 1024, run: Duration::from_secs(30), ..Limits::default() };
    let mut launcher = launcher_running(BROKEN, source, limits);

    run_break_everything(&mut launcher);

    assert_eq!(launcher.screen().toast, toast("Broken stopped", "It used more than 16 MB of memory."));
}
