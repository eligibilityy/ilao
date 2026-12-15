mod common;

use std::time::Duration;

use common::{FakeNetwork, plugin_inbox, wait_until};
use ilao_core::{Effect, Key, Reload, Shortcut, Toast, ToastKind, View, protocol::Manifest, testing::Harness};
use ilao_plugin_host::typescript::{Deliver, Limits, Options, TypeScriptPlugin};

const MANIFEST: &str = include_str!("plugins/toaster/manifest.json");
const SOURCE: &str = include_str!(concat!(env!("OUT_DIR"), "/test-plugins/toaster.js"));
const CREATE: &str = "https://example.test/create";
const SYNC: &str = "https://example.test/sync";

fn network() -> FakeNetwork {
    let network = FakeNetwork::default();
    for url in [CREATE, SYNC] {
        network.answer(url, 200, "#7");
        network.hold(url);
    }
    network
}

fn toaster(network: &FakeNetwork, deliver: Deliver) -> TypeScriptPlugin {
    let limits = Limits { run: Duration::from_millis(500), ..Limits::default() };
    let options = Options { limits, network: network.shared(), ..Options::default() };
    TypeScriptPlugin::with_options(serde_json::from_str(MANIFEST).unwrap(), SOURCE.into(), deliver, options)
}

fn opened(network: &FakeNetwork) -> (Harness, Deliver) {
    let (deliver, received) = plugin_inbox();
    let plugin = toaster(network, deliver.clone());
    let mut launcher = Harness::new(vec![Box::new(plugin)]).receiving_from(received);
    launcher.hotkey();
    launcher.type_text("issues ");
    launcher.wait_for_answer();
    (launcher, deliver)
}

fn started(network: &FakeNetwork, action: &str) -> Harness {
    let (mut launcher, _) = opened(network);
    run(&mut launcher, action);
    launcher
}

fn run(launcher: &mut Harness, action: &str) {
    launcher.press_shortcut(Shortcut::ctrl("K"));
    launcher.type_text(action);
    launcher.press(Key::Enter);
    launcher.settle();
}

fn release(launcher: &mut Harness, network: &FakeNetwork, url: &str) {
    network.release(url);
    launcher.settle();
}

fn toast(launcher: &Harness) -> Option<Toast> {
    launcher.screen().toast
}

fn title(launcher: &Harness) -> Option<String> {
    toast(launcher).map(|t| t.title)
}

fn huds(launcher: &Harness) -> Vec<(String, ToastKind)> {
    let hud = |e: &Effect| match e {
        Effect::Hud { message, kind } => Some((message.clone(), *kind)),
        _ => None,
    };
    launcher.effects().iter().filter_map(hud).collect()
}

#[test]
fn a_working_toast_stays_while_the_user_goes_on_then_turns_into_done() {
    let network = network();
    let mut launcher = started(&network, "Create");
    let working = Toast { title: "Creating issue…".into(), message: "".into(), kind: ToastKind::Working };
    assert_eq!(toast(&launcher), Some(working.clone()));

    launcher.press(Key::Down);
    launcher.type_over("iss");
    launcher.press(Key::Escape);
    launcher.type_text("a");
    assert_eq!(toast(&launcher), Some(working));

    release(&mut launcher, &network, CREATE);
    assert_eq!(toast(&launcher), Some(Toast::done("Issue created", "#7")));
    launcher.press(Key::Down);
    assert_eq!(toast(&launcher), None);
    assert_eq!(huds(&launcher), []);
}

#[test]
fn a_working_toast_turns_into_a_problem() {
    let network = network();
    network.fail(CREATE, "there is no network");
    let mut launcher = started(&network, "Create");

    release(&mut launcher, &network, CREATE);

    assert_eq!(toast(&launcher), Some(Toast::problem("Couldn't create the issue", "")));
}

#[test]
fn a_working_toast_that_turns_after_the_launcher_closed_is_a_hud() {
    let network = network();
    let mut launcher = started(&network, "Create");

    launcher.lose_focus();
    release(&mut launcher, &network, CREATE);

    assert_eq!(huds(&launcher), [("Issue created: #7".into(), ToastKind::Done)]);
    launcher.hotkey();
    assert_eq!(toast(&launcher), None);
}

#[test]
fn a_problem_after_the_launcher_closed_is_a_hud_that_says_so() {
    let network = network();
    network.fail(CREATE, "there is no network");
    let mut launcher = started(&network, "Create");

    launcher.lose_focus();
    release(&mut launcher, &network, CREATE);

    assert_eq!(huds(&launcher), [("Couldn't create the issue".into(), ToastKind::Problem)]);
}

#[test]
fn a_working_toast_is_still_there_when_the_launcher_is_opened_again() {
    let network = network();
    let mut launcher = started(&network, "Create");

    launcher.lose_focus();
    launcher.hotkey();

    assert_eq!(title(&launcher).as_deref(), Some("Creating issue…"));
}

#[test]
fn a_working_toast_whose_action_fails_turns_into_the_failure() {
    let failure = Toast::problem("Toaster failed", "Error: there is no network");
    for closed in [false, true] {
        let network = network();
        network.fail(CREATE, "there is no network");
        let mut launcher = started(&network, "Create Carelessly");
        if closed {
            launcher.lose_focus();
        }
        release(&mut launcher, &network, CREATE);

        if closed {
            let message = "Toaster failed: Error: there is no network".into();
            assert_eq!(huds(&launcher), [(message, ToastKind::Problem)]);
            launcher.hotkey();
        } else {
            assert_eq!(toast(&launcher), Some(failure.clone()));
            launcher.press(Key::Down);
        }
        assert_eq!(toast(&launcher), None, "closed: {closed}");
    }
}

#[test]
fn a_working_toast_of_a_closed_view_turns_into_the_failure() {
    let network = network();
    network.fail(SYNC, "there is no network");
    let mut launcher = started(&network, "Open Syncing");
    assert_eq!(title(&launcher).as_deref(), Some("Reading sync…"));

    launcher.press(Key::Escape);
    launcher.settle();
    release(&mut launcher, &network, SYNC);

    assert_eq!(toast(&launcher), Some(Toast::problem("Toaster failed", "Error: there is no network")));
    launcher.press(Key::Down);
    assert_eq!(toast(&launcher), None);
}

#[test]
fn a_working_toast_whose_plugin_is_stopped_turns_into_the_failure() {
    let network = network();
    let mut launcher = started(&network, "Loop");
    assert_eq!(title(&launcher).as_deref(), Some("Looping"));

    launcher.press(Key::Escape);
    network.release(CREATE);
    wait_until(&mut launcher, |l| title(l).as_deref() != Some("Looping"));
    launcher.settle();

    assert_eq!(toast(&launcher), Some(Toast::problem("Toaster stopped", "It took longer than 500 ms.")));
}

#[test]
fn a_reloaded_plugins_working_toast_goes() {
    let network = network();
    let (mut launcher, deliver) = opened(&network);
    run(&mut launcher, "Create");
    launcher.press(Key::Escape);
    assert_eq!(title(&launcher).as_deref(), Some("Creating issue…"));

    launcher.reload(Reload::Loaded(Box::new(toaster(&network, deliver))));
    assert_eq!(toast(&launcher), None);

    release(&mut launcher, &network, CREATE);
    assert_eq!(toast(&launcher), None);
}

#[test]
fn a_plugin_turned_off_shows_no_more_toasts() {
    let network = network();
    let mut launcher = started(&network, "Create");
    launcher.press(Key::Escape);

    launcher.settings_file(r#"{ "disabled": ["toaster"] }"#);
    assert_eq!(toast(&launcher), None);

    release(&mut launcher, &network, CREATE);
    assert_eq!(toast(&launcher), None);
}

#[test]
fn a_working_toast_goes_once_nothing_is_left_to_change_it() {
    let launcher = started(&network(), "Forget");

    assert_eq!(toast(&launcher), None);
    assert_eq!(huds(&launcher), []);
}

#[test]
fn a_toast_can_be_turned_by_a_view_after_its_action_ended() {
    let network = network();
    let mut launcher = started(&network, "Share");
    assert_eq!(title(&launcher).as_deref(), Some("Sharing"));

    release(&mut launcher, &network, SYNC);

    assert_eq!(toast(&launcher), Some(Toast::done("Synced", "")));
}

#[test]
fn the_newest_working_toast_shows_and_the_older_one_comes_back_after_it() {
    let network = network();
    let mut launcher = started(&network, "Create");
    run(&mut launcher, "Read Sync");
    assert_eq!(title(&launcher).as_deref(), Some("Reading sync…"));

    release(&mut launcher, &network, SYNC);
    assert_eq!(title(&launcher).as_deref(), Some("Read sync"));
    launcher.press(Key::Down);

    assert_eq!(title(&launcher).as_deref(), Some("Creating issue…"));
}

#[test]
fn changing_a_toast_the_user_has_dismissed_doesnt_bring_it_back() {
    for dismissed in [false, true] {
        let network = network();
        let mut launcher = started(&network, "Rename Later");
        assert_eq!(title(&launcher).as_deref(), Some("First name"));
        if dismissed {
            launcher.press(Key::Down);
        }

        release(&mut launcher, &network, CREATE);

        assert_eq!(title(&launcher).as_deref(), (!dismissed).then_some("Second name"));
    }
}

#[test]
fn the_outcome_wins_over_the_hud_of_a_copy() {
    for closed in [false, true] {
        let network = network();
        let mut launcher = started(&network, "Done and Copy");
        if closed {
            launcher.lose_focus();
        }
        release(&mut launcher, &network, CREATE);

        assert!(!launcher.screen().visible);
        assert_eq!(huds(&launcher).last(), Some(&("Issue created: #7".into(), ToastKind::Done)), "closed: {closed}");
    }
}

#[test]
fn a_plugin_with_no_permissions_can_show_a_toast() {
    let (deliver, received) = plugin_inbox();
    let manifest = Manifest { permissions: vec![], ..serde_json::from_str(MANIFEST).unwrap() };
    let plugin = TypeScriptPlugin::new(manifest, SOURCE.into(), deliver);
    let mut launcher = Harness::new(vec![Box::new(plugin)]).receiving_from(received);
    launcher.hotkey();
    launcher.type_text("tell me");
    launcher.press(Key::Enter);
    launcher.settle();

    assert_eq!(toast(&launcher), Some(Toast::done("Told", "you")));
    assert!(matches!(launcher.screen().view, View::RootSearch(_)));

    launcher.type_text("issues ");
    launcher.settle();
    run(&mut launcher, "Show Problem");
    assert_eq!(toast(&launcher), Some(Toast::problem("Oh no", "")));
}

const NO_NETWORK: &str = "Toaster failed: Error: there is no network";

#[test]
fn an_action_that_fails_with_another_request_running_turns_its_toast_into_the_failure() {
    for closed in [false, true] {
        let network = network();
        network.fail(CREATE, "there is no network");
        let mut launcher = started(&network, "Read Both");
        if closed {
            launcher.lose_focus();
        }

        release(&mut launcher, &network, CREATE);

        if closed {
            assert_eq!(huds(&launcher), [(NO_NETWORK.into(), ToastKind::Problem)]);
        } else {
            assert_eq!(title(&launcher).as_deref(), Some("Toaster failed"));
            launcher.press(Key::Down);
        }
        release(&mut launcher, &network, SYNC);
        assert_eq!(toast(&launcher), None);
        assert_eq!(huds(&launcher).len(), usize::from(closed));
    }
}

#[test]
fn a_view_that_fails_to_draw_turns_its_toast_into_the_failure() {
    let network = network();
    let mut launcher = started(&network, "Open Breaking");
    assert_eq!(title(&launcher).as_deref(), Some("Breaking"));

    launcher.lose_focus();
    release(&mut launcher, &network, SYNC);

    assert_eq!(huds(&launcher), [("Toaster failed: Error: can't draw this".into(), ToastKind::Problem)]);
}

#[test]
fn an_outcome_is_a_hud_while_only_a_question_shows() {
    let network = network();
    let mut launcher = started(&network, "Create");
    launcher.lose_focus();
    launcher.settings_file(r#"{ "hotkeys": { "toaster/ask": "Ctrl+Alt+A" } }"#);
    launcher.command_hotkey_registered("Ctrl+Alt+A");
    launcher.press_command_hotkey("Ctrl+Alt+A");
    assert!(launcher.screen().only_confirmation);

    release(&mut launcher, &network, CREATE);

    assert_eq!(huds(&launcher), [("Issue created: #7".into(), ToastKind::Done)]);
}

#[test]
fn a_failure_that_showed_as_a_hud_isnt_shown_again_when_the_launcher_opens() {
    let network = network();
    network.fail(CREATE, "there is no network");
    let (mut launcher, _) = opened(&network);
    launcher.lose_focus();
    launcher.settings_file(r#"{ "hotkeys": { "toaster/fail": "Ctrl+Alt+F" } }"#);
    launcher.command_hotkey_registered("Ctrl+Alt+F");
    launcher.press_command_hotkey("Ctrl+Alt+F");
    launcher.settle();
    release(&mut launcher, &network, CREATE);
    assert_eq!(huds(&launcher), [(NO_NETWORK.into(), ToastKind::Problem)]);

    launcher.hotkey();

    assert_eq!(toast(&launcher), None);
}

#[test]
fn a_new_working_toast_replaces_an_older_outcome() {
    let launcher = started(&network(), "Save then Sync");

    assert_eq!(title(&launcher).as_deref(), Some("Reading sync…"));
}

#[test]
fn a_toast_that_arrives_after_its_plugin_was_reloaded_isnt_a_failure() {
    let network = network();
    let (mut launcher, deliver) = opened(&network);
    launcher.press(Key::Enter);
    network.wait_for_request_to(CREATE);
    std::thread::sleep(Duration::from_millis(50));
    launcher.press(Key::Escape);

    launcher.reload(Reload::Loaded(Box::new(toaster(&network, deliver))));
    launcher.settle();

    assert_eq!(toast(&launcher), None);
}

#[test]
fn an_outcome_said_just_before_the_plugin_is_stopped_still_shows() {
    let network = network();
    let mut launcher = started(&network, "Turn then Spin");
    launcher.lose_focus();

    network.release(CREATE);
    wait_until(&mut launcher, |l| !huds(l).is_empty());
    launcher.settle();

    assert_eq!(huds(&launcher), [("Turned".into(), ToastKind::Done)]);
}
