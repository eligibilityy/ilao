mod common;

use std::time::Duration;

use common::launcher;
use spotlight_core::{Effect, Key, testing::Harness};

fn type_in(launcher: &mut Harness, query: &str) {
    if !launcher.screen().visible {
        launcher.hotkey();
    }
    launcher.type_over(query);
}

fn start(launcher: &mut Harness, query: &str) {
    type_in(launcher, query);
    launcher.press(Key::Enter);
}

fn reminders(launcher: &Harness) -> Vec<(String, String)> {
    launcher
        .effects()
        .iter()
        .filter_map(|e| match e {
            Effect::Remind { title, message } => Some((title.clone(), message.clone())),
            _ => None,
        })
        .collect()
}

fn last_hud(launcher: &Harness) -> Option<String> {
    launcher.effects().iter().rev().find_map(|e| match e {
        Effect::Hud { message } => Some(message.clone()),
        _ => None,
    })
}

#[test]
fn a_timer_query_offers_to_start_one() {
    let mut launcher = launcher();
    for (query, title) in [
        ("timer 5m tea", "Start 5 minute timer: tea"),
        ("timer 10", "Start 10 minute timer"),
        ("Timer 1h30m Pasta water", "Start 1 hour 30 minute timer: Pasta water"),
        ("timer 90s", "Start 1 minute 30 second timer"),
        ("timer 45s", "Start 45 second timer"),
        ("timer 2h", "Start 2 hour timer"),
    ] {
        type_in(&mut launcher, query);
        assert_eq!(launcher.titles().first().map(String::as_str), Some(title), "{query}");
    }
}

#[test]
fn anything_but_a_duration_starts_nothing() {
    let mut launcher = launcher();
    for query in ["timer", "timer ", "timer tea", "timer 0", "timer 5x", "timers 5m", "5m"] {
        type_in(&mut launcher, query);
        assert!(!launcher.titles().iter().any(|t| t.starts_with("Start ")), "{query}: {:?}", launcher.titles());
    }
}

#[test]
fn enter_starts_the_timer_and_says_so() {
    let mut launcher = launcher();

    start(&mut launcher, "timer 5m tea");

    assert_eq!(last_hud(&launcher).as_deref(), Some("Started 5 minute timer: tea"));
    assert!(!launcher.screen().visible);
}

#[test]
fn a_notification_comes_when_the_time_is_up_and_not_before() {
    let mut launcher = launcher();
    start(&mut launcher, "timer 5m tea");

    launcher.advance(Duration::from_secs(5 * 60 - 1));
    assert_eq!(reminders(&launcher), []);

    launcher.advance(Duration::from_secs(1));
    assert_eq!(reminders(&launcher), [("Timer done: tea".to_string(), "5 minute timer".to_string())]);
}

#[test]
fn a_timer_without_a_name_is_just_a_timer() {
    let mut launcher = launcher();
    start(&mut launcher, "timer 90s");

    launcher.advance(Duration::from_secs(90));

    assert_eq!(reminders(&launcher), [("Timer done".to_string(), "1 minute 30 second timer".to_string())]);
}

#[test]
fn timers_run_side_by_side() {
    let mut launcher = launcher();
    start(&mut launcher, "timer 10m eggs");
    launcher.advance(Duration::from_secs(60));
    start(&mut launcher, "timer 2m tea");

    launcher.advance(Duration::from_secs(10 * 60));

    let titles: Vec<String> = reminders(&launcher).into_iter().map(|(title, _)| title).collect();
    assert_eq!(titles, ["Timer done: tea", "Timer done: eggs"]);
}

#[test]
fn starting_a_timer_is_not_remembered_in_recent() {
    let mut launcher = launcher();
    start(&mut launcher, "timer 5m tea");

    launcher.hotkey();

    assert!(launcher.recent().is_empty(), "{:?}", launcher.recent());
}
