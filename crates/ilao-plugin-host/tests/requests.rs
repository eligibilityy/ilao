mod common;

use std::time::Duration;

use common::{FakeCatalog, FakeNetwork, START_MENU, plugin_inbox, wait_until};
use ilao_core::{Effect, Key, Layout, Reload, Toast, View, protocol::Manifest, testing::Harness};
use ilao_plugin_host::{
    rust_plugins,
    typescript::{Deliver, Limits, Options, TypeScriptPlugin},
};

const MANIFEST: &str = include_str!("plugins/feed/manifest.json");
const SOURCE: &str = include_str!(concat!(env!("OUT_DIR"), "/test-plugins/feed.js"));

fn site(path: &str) -> String {
    format!("https://example.test/{path}")
}

fn network() -> FakeNetwork {
    let network = FakeNetwork::default();
    for (path, body) in [
        ("news", "calm"),
        ("weather", "sunny"),
        ("save", "saved/7"),
        ("saved/7", "the link to 7"),
        ("details", "# Details"),
        ("token", "secret"),
    ] {
        network.answer(&site(path), 200, body);
    }
    network
}

fn launcher(network: &FakeNetwork) -> Harness {
    launcher_with_limits(network, Limits::default())
}

fn launcher_with_limits(network: &FakeNetwork, limits: Limits) -> Harness {
    launcher_and_inbox(network, limits).0
}

fn launcher_and_inbox(network: &FakeNetwork, limits: Limits) -> (Harness, Deliver) {
    let (deliver, received) = plugin_inbox();
    let mut plugins = rust_plugins(Box::new(FakeCatalog::with(START_MENU)));
    plugins.push(Box::new(feed(network, deliver.clone(), limits)));
    let mut launcher = Harness::new(plugins).receiving_from(received);
    launcher.hotkey();
    (launcher, deliver)
}

fn feed(network: &FakeNetwork, deliver: Deliver, limits: Limits) -> TypeScriptPlugin {
    let options = Options { limits, network: network.shared(), ..Options::default() };
    let manifest: Manifest = serde_json::from_str(MANIFEST).unwrap();
    TypeScriptPlugin::with_options(manifest, SOURCE.into(), deliver, options)
}

fn launcher_searching(network: &FakeNetwork, manifest: &str, source: &str) -> Harness {
    let (deliver, received) = plugin_inbox();
    let options = Options { network: network.shared(), ..Options::default() };
    let manifest: Manifest = serde_json::from_str(manifest).unwrap();
    let plugin = TypeScriptPlugin::with_options(manifest, source.into(), deliver, options);
    let mut launcher = Harness::new(vec![Box::new(plugin)]).receiving_from(received);
    launcher.hotkey();
    launcher
}

fn run_action(launcher: &mut Harness, title: &str) {
    launcher.press_shortcut(ilao_core::Shortcut::ctrl("K"));
    launcher.type_text(title);
    launcher.press(Key::Enter);
}

fn selected(launcher: &Harness) -> String {
    let list = launcher.screen().list().clone();
    list.results[list.selected.expect("a selected Result")].title.clone()
}

fn copied(launcher: &Harness) -> Option<String> {
    launcher.effects().iter().rev().find_map(|e| match e {
        Effect::CopyToClipboard { text } => Some(text.clone()),
        _ => None,
    })
}

fn open_feed(launcher: &mut Harness) {
    launcher.type_text("feed ");
    launcher.wait_for_answer();
}

fn wait_for_title(launcher: &mut Harness, title: &str) {
    wait_until(launcher, |l| l.titles().iter().any(|t| t == title));
}

#[test]
fn a_view_shows_before_its_requests_are_answered_then_draws_each_answer() {
    let network = network();
    network.hold(&site("news"));
    network.hold(&site("weather"));
    let mut launcher = launcher(&network);

    open_feed(&mut launcher);
    assert_eq!(launcher.titles(), ["News: loading", "Weather: loading", "Count: 0"]);

    network.release(&site("weather"));
    wait_for_title(&mut launcher, "Weather: sunny");
    assert_eq!(launcher.titles(), ["News: loading", "Weather: sunny", "Count: 0"]);

    network.release(&site("news"));
    wait_for_title(&mut launcher, "News: calm");
    assert_eq!(launcher.titles(), ["News: calm", "Weather: sunny", "Count: 0"]);
}

#[test]
fn two_requests_started_together_run_side_by_side() {
    let network = network();
    network.hold(&site("news"));
    network.hold(&site("weather"));
    let mut launcher = launcher(&network);

    open_feed(&mut launcher);

    network.wait_for_request_to(&site("news"));
    network.wait_for_request_to(&site("weather"));
}

#[test]
fn actions_answer_while_a_request_is_running() {
    let network = network();
    network.hold(&site("news"));
    let mut launcher = launcher(&network);
    open_feed(&mut launcher);

    launcher.press(Key::Enter);

    wait_for_title(&mut launcher, "Count: 1");
    assert_eq!(launcher.titles()[0], "News: loading");
}

#[test]
fn typing_is_answered_while_a_request_is_running_and_late_answers_keep_the_search() {
    let network = network();
    network.answer(&site("find/ab"), 200, "Above,Abroad");
    network.hold(&site("find/ab"));
    let mut launcher = launcher(&network);
    launcher.type_text("find ");
    launcher.wait_for_answer();

    launcher.type_over("ab");
    wait_for_title(&mut launcher, "Typed: ab");
    launcher.type_over("abo");
    wait_for_title(&mut launcher, "Typed: abo");
    assert_eq!(launcher.titles(), ["Typed: abo"]);

    network.release(&site("find/ab"));
    wait_for_title(&mut launcher, "Above");
    assert_eq!(launcher.titles(), ["Typed: abo", "Above", "Abroad"]);
    assert_eq!(launcher.screen().list().query, "abo");
}

#[test]
fn the_selection_stays_on_the_same_result_when_an_answer_puts_others_above_it() {
    let network = network();
    network.hold(&site("news"));
    let mut launcher = launcher(&network);
    open_feed(&mut launcher);
    launcher.press(Key::Down);
    launcher.press(Key::Down);
    assert_eq!(selected(&launcher), "Count: 0");

    network.answer(&site("news"), 200, "busy");
    network.release(&site("news"));
    wait_for_title(&mut launcher, "Breaking");

    assert_eq!(launcher.titles()[0], "Breaking");
    assert_eq!(selected(&launcher), "Count: 0");
}

#[test]
fn an_answer_for_a_view_that_has_closed_does_not_bring_it_back() {
    let network = network();
    network.hold(&site("news"));
    let mut launcher = launcher(&network);
    open_feed(&mut launcher);
    wait_for_title(&mut launcher, "Weather: sunny");

    launcher.press(Key::Escape);
    network.release(&site("news"));
    launcher.settle();

    assert!(matches!(launcher.screen().view, View::RootSearch(_)));
    assert_eq!(launcher.screen().toast, None);
}

#[test]
fn a_request_that_fails_after_its_view_closed_is_not_reported() {
    let network = network();
    network.fail(&site("news"), "there is no network");
    network.hold(&site("news"));
    let mut launcher = launcher(&network);
    open_feed(&mut launcher);

    launcher.press(Key::Escape);
    open_feed(&mut launcher);
    launcher.press(Key::Escape);
    network.release(&site("news"));
    launcher.settle();

    assert_eq!(launcher.screen().toast, None);
}

#[test]
fn a_request_that_fails_in_an_open_view_is_a_toast_and_the_view_stays() {
    let network = network();
    network.fail(&site("news"), "there is no network");
    let mut launcher = launcher(&network);
    open_feed(&mut launcher);

    wait_until(&mut launcher, |l| l.screen().toast.is_some());

    assert_eq!(launcher.screen().toast, Some(Toast::problem("Feed failed", "Error: there is no network")));
    assert_eq!(launcher.titles()[0], "News: loading");
}

#[test]
fn an_action_started_before_esc_finishes_what_it_does_after_its_request() {
    let network = network();
    network.hold(&site("save"));
    let mut launcher = launcher(&network);
    open_feed(&mut launcher);
    run_action(&mut launcher, "Save");
    network.wait_for_request_to(&site("save"));

    launcher.press(Key::Escape);
    launcher.type_text("disc");
    network.release(&site("save"));
    wait_until(&mut launcher, |l| copied(l).is_some());

    assert_eq!(copied(&launcher).as_deref(), Some("the link to 7"));
    assert!(launcher.effects().contains(&Effect::Hud { message: "Copied to Clipboard".into() }));
    assert!(launcher.screen().visible);
    assert_eq!(launcher.screen().root_search().query, "disc");
    assert_eq!(launcher.titles(), ["Discord"]);
}

#[test]
fn an_action_finishes_after_the_launcher_is_hidden() {
    let network = network();
    network.hold(&site("save"));
    let mut launcher = launcher(&network);
    open_feed(&mut launcher);
    run_action(&mut launcher, "Save");

    launcher.lose_focus();
    network.release(&site("save"));
    wait_until(&mut launcher, |l| copied(l).is_some());

    assert!(!launcher.screen().visible);
}

#[test]
fn an_action_finishes_after_another_one_is_run() {
    let network = network();
    network.hold(&site("save"));
    let mut launcher = launcher(&network);
    open_feed(&mut launcher);
    run_action(&mut launcher, "Save");
    launcher.press(Key::Enter);
    wait_for_title(&mut launcher, "Count: 1");

    network.release(&site("save"));
    wait_until(&mut launcher, |l| copied(l).is_some());

    assert!(matches!(launcher.screen().view, View::Command(_)));
}

#[test]
fn an_action_that_finishes_after_esc_opens_no_view_and_pastes_nothing() {
    for action in ["Details", "Paste"] {
        let network = network();
        network.hold(&site("details"));
        let mut launcher = launcher(&network);
        open_feed(&mut launcher);
        run_action(&mut launcher, action);

        launcher.press(Key::Escape);
        network.release(&site("details"));
        launcher.settle();

        assert!(matches!(launcher.screen().view, View::RootSearch(_)), "{action}");
        assert!(launcher.screen().visible, "{action}");
        assert!(!launcher.effects().iter().any(|e| matches!(e, Effect::Paste { .. })), "{action}");

        open_feed(&mut launcher);
        wait_for_title(&mut launcher, "News: calm");
        assert_eq!(launcher.titles()[2], "Count: 0", "{action}");
    }
}

#[test]
fn an_action_that_pushes_after_esc_goes_on_to_its_end() {
    let network = network();
    network.hold(&site("details"));
    let mut launcher = launcher(&network);
    open_feed(&mut launcher);
    run_action(&mut launcher, "Show and Copy");

    launcher.press(Key::Escape);
    network.release(&site("details"));
    launcher.settle();

    assert_eq!(copied(&launcher).as_deref(), Some("# Details"));
    assert!(matches!(launcher.screen().view, View::RootSearch(_)));
}

#[test]
fn typing_while_an_action_waits_keeps_the_view_it_would_have_pushed_away() {
    let network = network();
    network.hold(&site("details"));
    let mut launcher = launcher(&network);
    open_feed(&mut launcher);
    wait_for_title(&mut launcher, "News: calm");
    run_action(&mut launcher, "Details");

    launcher.type_over("new");
    network.release(&site("details"));
    launcher.settle();
    launcher.press(Key::Enter);
    launcher.settle();
    launcher.type_over("");

    assert_eq!(launcher.titles(), ["News: calm", "Weather: sunny", "Count: 1"]);
}

#[test]
fn an_action_pushes_a_view_after_its_request_and_esc_goes_back() {
    let network = network();
    let mut launcher = launcher(&network);
    open_feed(&mut launcher);
    run_action(&mut launcher, "Details");
    wait_until(&mut launcher, |l| l.screen().list().detail.is_some());
    assert_eq!(launcher.screen().list().layout, Layout::Detail);

    launcher.press(Key::Escape);
    launcher.settle();

    assert_eq!(launcher.titles(), ["News: calm", "Weather: sunny", "Count: 0"]);
}

#[test]
fn what_an_action_does_without_waiting_for_its_request_still_happens() {
    let mut launcher = launcher(&network());
    open_feed(&mut launcher);

    run_action(&mut launcher, "Copy Without Waiting");
    wait_until(&mut launcher, |l| copied(l).is_some());

    assert_eq!(copied(&launcher).as_deref(), Some("# Details"));
}

#[test]
fn a_plugin_that_loops_forever_after_its_request_is_stopped() {
    let limits = Limits { run: Duration::from_millis(200), ..Limits::default() };
    let network = network();
    let mut launcher = launcher_with_limits(&network, limits);
    open_feed(&mut launcher);
    wait_for_title(&mut launcher, "News: calm");

    run_action(&mut launcher, "Spin After");
    wait_until(&mut launcher, |l| l.screen().toast.is_some());

    assert_eq!(launcher.screen().toast, Some(Toast::problem("Feed stopped", "It took longer than 200 ms.")));
    wait_for_title(&mut launcher, "News: calm");
}

#[test]
fn an_action_waiting_for_nothing_fails_instead_of_staying_busy() {
    let mut launcher = launcher(&network());
    open_feed(&mut launcher);
    wait_for_title(&mut launcher, "News: calm");
    wait_for_title(&mut launcher, "Weather: sunny");

    run_action(&mut launcher, "Wait Forever");
    wait_until(&mut launcher, |l| l.screen().toast.is_some());

    let message = "It waits for something that never happens.";
    assert_eq!(launcher.screen().toast, Some(Toast::problem("Feed failed", message)));
}

#[test]
fn reloading_a_plugin_with_requests_running_starts_its_view_afresh() {
    let network = network();
    network.hold(&site("news"));
    network.hold(&site("save"));
    let (mut launcher, deliver) = launcher_and_inbox(&network, Limits::default());
    open_feed(&mut launcher);
    run_action(&mut launcher, "Save");
    network.wait_for_request_to(&site("save"));

    launcher.reload(Reload::Loaded(Box::new(feed(&network, deliver, Limits::default()))));
    wait_until(&mut launcher, |l| l.screen().toast.is_some());
    assert!(!launcher.screen().busy);
    network.release(&site("save"));
    network.release(&site("news"));
    wait_for_title(&mut launcher, "News: calm");
    launcher.settle();

    assert_eq!(launcher.titles(), ["News: calm", "Weather: sunny", "Count: 0"]);
    assert_eq!(copied(&launcher), None);
}

#[test]
fn a_plugin_turned_off_while_its_action_waits_does_nothing_more() {
    let network = network();
    network.hold(&site("save"));
    let mut launcher = launcher(&network);
    open_feed(&mut launcher);
    run_action(&mut launcher, "Save");

    launcher.press(Key::Escape);
    launcher.settings_file(r#"{ "disabled": ["feed"] }"#);
    network.release(&site("save"));
    launcher.settle();

    assert_eq!(copied(&launcher), None);
    assert_eq!(launcher.screen().toast, None);
}

#[test]
fn a_root_search_waiting_for_a_request_learns_that_the_user_typed_on() {
    let manifest = r#"{ "id": "suggest", "name": "Suggest", "apiVersion": 1, "rootSearch": true,
        "permissions": ["network"] }"#;
    let source = r#"let first;
        export default {
            rootSearch: (query, { signal }) => {
                if (first) return [{ id: "seen", title: `Aborted: ${first.aborted}`, ranking: "fromQuery" }];
                first = signal;
                __ilao.fetch(JSON.stringify({ url: "https://example.test/news" }));
                return new Promise(() => {});
            },
        };"#;
    let network = network();
    network.hold(&site("news"));
    let mut launcher = launcher_searching(&network, manifest, source);
    launcher.type_text("a");
    network.wait_for_request_to(&site("news"));

    launcher.type_text("b");

    wait_for_title(&mut launcher, "Aborted: true");
}

#[test]
fn a_plugin_turned_off_while_its_view_is_open_does_nothing_more() {
    let network = network();
    network.hold(&site("save"));
    let mut launcher = launcher(&network);
    open_feed(&mut launcher);
    run_action(&mut launcher, "Save");

    launcher.settings_file(r#"{ "disabled": ["feed"] }"#);
    network.release(&site("save"));
    launcher.settle();

    assert_eq!(copied(&launcher), None);
    assert!(!launcher.screen().busy);
}

#[test]
fn a_request_of_a_closed_pushed_view_that_fails_is_not_reported_over_the_view_beneath() {
    let network = network();
    network.fail(&site("closing"), "there is no network");
    network.hold(&site("closing"));
    let mut launcher = launcher(&network);
    open_feed(&mut launcher);
    run_action(&mut launcher, "Open Closing");
    wait_until(&mut launcher, |l| l.screen().list().detail.is_some());
    network.wait_for_request_to(&site("closing"));

    launcher.press(Key::Escape);
    launcher.settle();
    network.release(&site("closing"));
    launcher.settle();

    assert_eq!(launcher.screen().toast, None);
    assert_eq!(launcher.titles()[0], "News: calm");
}

#[test]
fn a_view_that_loops_is_reported_though_a_run_the_launcher_dropped_is_still_going() {
    let limits = Limits { run: Duration::from_millis(200), ..Limits::default() };
    let network = network();
    network.hold(&site("save"));
    network.hold(&site("news"));
    let mut launcher = launcher_with_limits(&network, limits);
    launcher.type_text("refresh feed");
    launcher.press(Key::Enter);
    network.wait_for_request_to(&site("save"));

    launcher.type_over("looping ");
    wait_for_title(&mut launcher, "About to loop");
    network.release(&site("news"));
    wait_until(&mut launcher, |l| l.screen().toast.is_some());

    assert_eq!(launcher.screen().toast, Some(Toast::problem("Feed stopped", "It took longer than 200 ms.")));
    network.release(&site("save"));
}

#[test]
fn state_set_after_a_redraw_that_changed_nothing_is_still_drawn() {
    let network = network();
    network.answer(&site("hidden"), 200, "");
    network.hold(&site("hidden"));
    let mut launcher = launcher(&network);
    open_feed(&mut launcher);
    launcher.settle();

    network.release(&site("hidden"));

    wait_for_title(&mut launcher, "Count: 0late");
}

#[test]
fn an_action_waiting_for_a_request_its_view_sent_still_does_what_follows() {
    let network = network();
    network.hold(&site("token"));
    let mut launcher = launcher(&network);
    open_feed(&mut launcher);
    run_action(&mut launcher, "Copy Token");

    network.release(&site("token"));
    wait_until(&mut launcher, |l| copied(l).is_some());

    assert_eq!(copied(&launcher).as_deref(), Some("secret"));
}

#[test]
fn the_view_that_opens_is_the_one_its_own_action_pushed() {
    let network = network();
    network.hold(&site("details"));
    network.hold(&site("save"));
    let mut launcher = launcher(&network);
    open_feed(&mut launcher);
    run_action(&mut launcher, "Details");
    run_action(&mut launcher, "Push Then Wait");
    network.wait_for_request_to(&site("save"));

    network.release(&site("details"));
    launcher.settle();
    network.release(&site("save"));
    wait_until(&mut launcher, |l| l.screen().list().detail.is_some());

    assert_eq!(launcher.screen().list().detail.clone().unwrap().markdown, "First pushed");
}

#[test]
fn a_root_search_shows_what_it_has_while_it_goes_on_fetching() {
    let manifest = r#"{ "id": "cached", "name": "Cached", "apiVersion": 1, "rootSearch": true,
        "permissions": ["network"] }"#;
    let source = r#"export default { rootSearch: () => {
        __ilao.fetch(JSON.stringify({ url: "https://example.test/news" }));
        return [{ id: "saved", title: "Saved last time", ranking: "fromQuery" }];
    } };"#;
    let network = network();
    network.hold(&site("news"));
    let mut launcher = launcher_searching(&network, manifest, source);

    launcher.type_text("a");

    wait_for_title(&mut launcher, "Saved last time");
    network.release(&site("news"));
}

#[test]
fn something_that_could_not_be_opened_in_the_background_is_named_by_its_result() {
    let network = network();
    network.hold(&site("details"));
    let mut launcher = launcher(&network);
    open_feed(&mut launcher);
    run_action(&mut launcher, "Open Link");

    launcher.press(Key::Escape);
    network.release(&site("details"));
    wait_until(&mut launcher, |l| l.effects().contains(&Effect::Open { target: "# Details".into() }));
    launcher.open_failed("# Details");

    let title = launcher.effects().iter().find_map(|e| match e {
        Effect::Notify { title, .. } => Some(title.clone()),
        _ => None,
    });
    assert!(title.as_deref().is_some_and(|t| t.starts_with("Couldn't open News")), "{title:?}");
}

const LONG_ENOUGH: Duration = Duration::from_millis(150);

#[test]
fn the_loading_bar_shows_while_a_request_of_the_open_view_is_running() {
    let network = network();
    network.hold(&site("news"));
    let mut launcher = launcher(&network);
    open_feed(&mut launcher);
    wait_for_title(&mut launcher, "Weather: sunny");
    launcher.settle();

    launcher.advance(LONG_ENOUGH);
    assert!(launcher.screen().busy);

    network.release(&site("news"));
    wait_for_title(&mut launcher, "News: calm");
    assert!(!launcher.screen().busy);
}

#[test]
fn a_request_answered_quickly_never_shows_the_loading_bar() {
    let network = network();
    network.hold(&site("news"));
    let mut launcher = launcher(&network);
    open_feed(&mut launcher);

    launcher.advance(LONG_ENOUGH - Duration::from_millis(1));
    assert!(!launcher.screen().busy);
    network.release(&site("news"));
    launcher.settle();
    launcher.advance(LONG_ENOUGH);

    assert!(!launcher.screen().busy);
}

#[test]
fn the_loading_bar_goes_away_when_an_answer_changes_nothing_or_the_request_fails() {
    for fails in [false, true] {
        let network = network();
        match fails {
            true => network.fail(&site("news"), "there is no network"),
            false => network.answer(&site("news"), 200, "loading"),
        }
        network.hold(&site("news"));
        let mut launcher = launcher(&network);
        open_feed(&mut launcher);
        launcher.settle();
        launcher.advance(LONG_ENOUGH);
        assert!(launcher.screen().busy, "fails: {fails}");

        network.release(&site("news"));
        launcher.settle();

        assert!(!launcher.screen().busy, "fails: {fails}");
        assert_eq!(launcher.screen().toast.is_some(), fails);
        assert_eq!(launcher.titles(), ["News: loading", "Weather: sunny", "Count: 0"]);
    }
}

#[test]
fn the_loading_bar_is_about_the_view_on_top() {
    let network = network();
    network.hold(&site("news"));
    let mut launcher = launcher(&network);
    open_feed(&mut launcher);
    launcher.settle();
    launcher.advance(LONG_ENOUGH);
    run_action(&mut launcher, "Details");
    wait_until(&mut launcher, |l| l.screen().list().detail.is_some());
    launcher.settle();
    launcher.advance(LONG_ENOUGH);
    assert!(!launcher.screen().busy);

    launcher.press(Key::Escape);
    launcher.settle();
    launcher.advance(LONG_ENOUGH);
    assert!(launcher.screen().busy);

    launcher.press(Key::Escape);
    assert!(!launcher.screen().busy);
}

#[test]
fn the_loading_bar_stays_while_an_action_of_the_view_waits_though_the_user_types_on() {
    let network = network();
    network.hold(&site("save"));
    let mut launcher = launcher(&network);
    open_feed(&mut launcher);
    launcher.settle();
    run_action(&mut launcher, "Save");
    launcher.settle();
    launcher.advance(LONG_ENOUGH);

    launcher.type_over("new");
    launcher.settle();
    assert!(launcher.screen().busy);

    network.release(&site("save"));
    wait_until(&mut launcher, |l| copied(l).is_some());
    launcher.settle();
    assert!(!launcher.screen().busy);
}

#[test]
fn is_loading_wins_over_what_the_launcher_sees() {
    let layouts = [
        ("list", Layout::List { detail_pane: false }),
        ("grid", Layout::Grid { columns: 5 }),
        ("detail", Layout::Detail),
        ("form", Layout::Form),
    ];
    for (kind, layout) in layouts {
        for loading in [true, false] {
            let network = network();
            network.hold(&site("news"));
            let mut launcher = launcher(&network);

            launcher.type_text(&format!("loads {kind} {loading}"));
            launcher.settle();
            launcher.advance(LONG_ENOUGH);

            assert_eq!(launcher.screen().list().layout, layout);
            assert_eq!(launcher.screen().busy, loading, "{kind}");
            assert_eq!(network.sent_to().is_empty(), loading, "{kind}");
            network.release(&site("news"));
        }
    }
}

#[test]
fn an_empty_list_says_there_are_no_results_only_once_its_requests_are_answered() {
    let network = network();
    network.answer(&site("find/ab"), 200, "");
    network.hold(&site("find/ab"));
    let mut launcher = launcher(&network);
    launcher.type_text("archive ");
    launcher.settle();

    launcher.type_over("ab");
    assert!(!launcher.screen().list().no_results);
    launcher.settle();
    assert!(!launcher.screen().list().no_results);

    network.release(&site("find/ab"));
    launcher.settle();
    assert!(launcher.screen().list().no_results);
}

#[test]
fn a_list_the_launcher_filters_says_there_are_no_results_unless_it_is_loading() {
    let network = network();
    network.hold(&site("news"));
    let mut launcher = launcher(&network);
    open_feed(&mut launcher);
    launcher.settle();

    launcher.type_over("zzz");
    assert!(!launcher.screen().list().no_results);

    network.release(&site("news"));
    launcher.settle();
    assert!(launcher.screen().list().no_results);
    launcher.type_over("news");
    assert!(!launcher.screen().list().no_results);
    launcher.type_over("zz");
    assert!(launcher.screen().list().no_results);
}

#[test]
fn the_loading_bar_stays_until_every_request_of_a_failed_action_is_answered() {
    let network = network();
    network.fail(&site("save"), "there is no network");
    network.hold(&site("details"));
    let mut launcher = launcher(&network);
    open_feed(&mut launcher);
    launcher.settle();
    run_action(&mut launcher, "Read Both");
    wait_until(&mut launcher, |l| l.screen().toast.is_some());
    launcher.settle();
    launcher.advance(LONG_ENOUGH);
    assert!(launcher.screen().busy);

    network.release(&site("details"));
    launcher.settle();
    assert!(!launcher.screen().busy);
}

#[test]
fn a_view_starting_afresh_after_a_reload_does_not_say_there_are_no_results() {
    let network = network();
    network.answer(&site("find/ab"), 200, "Above");
    let (mut launcher, deliver) = launcher_and_inbox(&network, Limits::default());
    launcher.type_text("archive ab");
    wait_for_title(&mut launcher, "Above");

    launcher.reload(Reload::Loaded(Box::new(feed(&network, deliver, Limits::default()))));

    assert!(launcher.titles().is_empty());
    assert!(!launcher.screen().list().no_results);
    wait_for_title(&mut launcher, "Above");
}
