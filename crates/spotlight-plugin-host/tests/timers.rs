mod common;

use std::time::Duration;

use common::launcher;
use spotlight_core::{
    Accessory, Effect, Key, Shortcut,
    testing::{Harness, START},
};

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

fn open_timers(launcher: &mut Harness) {
    type_in(launcher, "Timers");
    let at = launcher.titles().iter().position(|t| t == "Timers").expect("the Timers Command");
    for _ in 0..at {
        launcher.press(Key::Down);
    }
    launcher.press(Key::Enter);
}

fn rows(launcher: &Harness) -> Vec<(String, Vec<Accessory>)> {
    launcher.screen().list().results.iter().map(|r| (r.title.clone(), r.accessories.clone())).collect()
}

fn counting_down_to(after: Duration) -> Vec<Accessory> {
    vec![Accessory::Countdown { until: START.plus(after) }]
}

fn paused_with(left: &str) -> Vec<Accessory> {
    vec![Accessory::Text { text: left.into() }, Accessory::Tag { text: "Paused".into(), color: None }]
}

fn act(launcher: &mut Harness, action: &str) {
    launcher.press_shortcut(Shortcut::ctrl("K"));
    launcher.type_text(action);
    launcher.press(Key::Enter);
}

#[test]
fn the_timers_view_lists_running_timers_soonest_first_with_a_countdown() {
    let mut launcher = launcher();
    start(&mut launcher, "timer 10m eggs");
    start(&mut launcher, "timer 3m");

    open_timers(&mut launcher);

    assert_eq!(
        rows(&launcher),
        [
            ("Timer".to_string(), counting_down_to(Duration::from_secs(180))),
            ("eggs".to_string(), counting_down_to(Duration::from_secs(600))),
        ]
    );
    assert_eq!(launcher.screen().list().results[1].subtitle, "10 minute timer");
}

#[test]
fn with_no_timers_the_view_says_how_to_start_one() {
    let mut launcher = launcher();

    open_timers(&mut launcher);

    assert_eq!(launcher.titles(), ["No timers running"]);
}

#[test]
fn pausing_stops_the_countdown_and_the_notification() {
    let mut launcher = launcher();
    start(&mut launcher, "timer 5m tea");
    launcher.advance(Duration::from_secs(60));
    open_timers(&mut launcher);

    launcher.press(Key::Enter);

    assert_eq!(rows(&launcher), [("tea".to_string(), paused_with("4:00"))]);
    launcher.advance(Duration::from_secs(3600));
    assert_eq!(reminders(&launcher), []);
}

#[test]
fn resuming_counts_down_what_was_left() {
    let mut launcher = launcher();
    start(&mut launcher, "timer 5m tea");
    launcher.advance(Duration::from_secs(60));
    open_timers(&mut launcher);
    launcher.press(Key::Enter);
    launcher.advance(Duration::from_secs(600));

    launcher.press(Key::Enter);

    assert_eq!(rows(&launcher), [("tea".to_string(), counting_down_to(Duration::from_secs(660 + 240)))]);
    launcher.advance(Duration::from_secs(239));
    assert_eq!(reminders(&launcher), []);
    launcher.advance(Duration::from_secs(1));
    assert_eq!(reminders(&launcher).len(), 1);
}

#[test]
fn restart_counts_the_whole_time_again() {
    let mut launcher = launcher();
    start(&mut launcher, "timer 5m tea");
    launcher.advance(Duration::from_secs(4 * 60));
    open_timers(&mut launcher);

    act(&mut launcher, "Restart");

    launcher.advance(Duration::from_secs(4 * 60));
    assert_eq!(reminders(&launcher), []);
    launcher.advance(Duration::from_secs(60));
    assert_eq!(reminders(&launcher).len(), 1);
}

#[test]
fn cancel_takes_the_timer_away_for_good() {
    let mut launcher = launcher();
    start(&mut launcher, "timer 5m tea");
    open_timers(&mut launcher);

    act(&mut launcher, "Cancel Timer");

    assert_eq!(launcher.titles(), ["No timers running"]);
    launcher.advance(Duration::from_secs(3600));
    assert_eq!(reminders(&launcher), []);
}

#[test]
fn a_finished_timer_leaves_the_list() {
    let mut launcher = launcher();
    start(&mut launcher, "timer 1m tea");
    start(&mut launcher, "timer 5m eggs");
    launcher.advance(Duration::from_secs(61));

    open_timers(&mut launcher);

    assert_eq!(launcher.titles(), ["eggs"]);
}

fn sections(launcher: &Harness) -> Vec<(String, Vec<String>)> {
    let list = launcher.screen().root_search().clone();
    let mut shown = vec![];
    for (i, section) in list.sections.iter().enumerate() {
        let end = list.sections.get(i + 1).map_or(list.results.len(), |s| s.start);
        let titles = list.results[section.start..end].iter().map(|r| r.title.clone()).collect();
        shown.push((section.title.clone(), titles));
    }
    shown
}

#[test]
fn running_timers_come_first_when_the_launcher_opens_above_favorites() {
    let mut launcher = launcher();
    type_in(&mut launcher, "Discord");
    launcher.press_shortcut(Shortcut::ctrl_shift("F"));
    start(&mut launcher, "timer 10m eggs");
    start(&mut launcher, "timer 3m tea");

    launcher.hotkey();

    let shown = sections(&launcher);
    assert_eq!(shown[0], ("Timers".to_string(), vec!["tea".to_string(), "eggs".to_string()]));
    assert_eq!(shown[1].0, "Favorites");
    assert_eq!(launcher.screen().root_search().results[0].accessories, counting_down_to(Duration::from_secs(180)));
}

#[test]
fn the_timers_section_goes_once_typing_starts_and_is_not_there_without_timers() {
    let mut launcher = launcher();
    launcher.hotkey();
    assert!(!sections(&launcher).iter().any(|(title, _)| title == "Timers"));

    start(&mut launcher, "timer 3m tea");
    launcher.hotkey();
    launcher.type_text("dis");

    assert!(!launcher.titles().contains(&"tea".to_string()), "{:?}", launcher.titles());
}

#[test]
fn a_timer_in_the_section_pauses_with_enter_and_stays_up_front() {
    let mut launcher = launcher();
    start(&mut launcher, "timer 3m tea");
    launcher.hotkey();

    launcher.press(Key::Enter);

    assert!(launcher.screen().visible);
    assert_eq!(sections(&launcher)[0], ("Timers".to_string(), vec!["tea".to_string()]));
    assert_eq!(launcher.screen().root_search().results[0].accessories, paused_with("3:00"));
}

#[test]
fn a_timer_that_ends_while_the_launcher_shows_leaves_the_section() {
    let mut launcher = launcher();
    start(&mut launcher, "timer 1m tea");
    launcher.hotkey();

    launcher.advance(Duration::from_secs(60));

    assert!(!sections(&launcher).iter().any(|(title, _)| title == "Timers"));
}

#[test]
fn a_timer_that_ends_while_the_timers_view_shows_leaves_it() {
    let mut launcher = launcher();
    start(&mut launcher, "timer 1m tea");
    open_timers(&mut launcher);

    launcher.advance(Duration::from_secs(60));

    assert_eq!(launcher.titles(), ["No timers running"]);
}
