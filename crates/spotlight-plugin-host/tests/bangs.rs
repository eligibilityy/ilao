mod common;

use common::launcher_with_builtins;
use spotlight_core::{Effect, Key, Shortcut, testing::Harness};

fn type_bang(query: &str) -> Harness {
    let mut launcher = launcher_with_builtins();
    launcher.hotkey();
    launcher.type_text(query);
    launcher.wait_for_answer();
    launcher
}

fn run_selected(launcher: &mut Harness) {
    launcher.press(Key::Enter);
    launcher.wait_for_answer();
}

fn opened(launcher: &Harness) -> Vec<String> {
    let opened = launcher.effects().iter().filter_map(|e| match e {
        Effect::Open { target } => Some(target.clone()),
        _ => None,
    });
    opened.collect()
}

#[test]
fn a_bang_searches_its_site() {
    let mut launcher = type_bang("!yt lofi beats");
    assert_eq!(launcher.titles(), ["Search YouTube for lofi beats"]);

    run_selected(&mut launcher);

    assert_eq!(opened(&launcher), ["https://www.youtube.com/results?search_query=lofi%20beats"]);
    assert!(!launcher.screen().visible);
}

#[test]
fn a_bang_with_nothing_after_it_opens_the_site() {
    let mut launcher = type_bang("!gh ");
    assert_eq!(launcher.titles(), ["Open GitHub"]);

    run_selected(&mut launcher);

    assert_eq!(opened(&launcher), ["https://github.com"]);
}

#[test]
fn bang_names_ignore_case() {
    let launcher = type_bang("!YT lofi");

    assert_eq!(launcher.titles(), ["Search YouTube for lofi"]);
}

#[test]
fn an_unknown_bang_says_so_and_enter_does_nothing() {
    let mut launcher = type_bang("!zzz lofi");
    assert_eq!(launcher.titles(), ["No Bang !zzz"]);

    launcher.press(Key::Enter);

    assert_eq!(opened(&launcher), Vec::<String>::new());
    assert!(launcher.screen().visible);
}

#[test]
fn a_lone_bang_mark_lists_every_bang() {
    let launcher = type_bang("!");

    assert_eq!(
        launcher.titles(),
        ["Google", "DuckDuckGo", "YouTube", "GitHub", "Wikipedia", "Reddit", "Amazon", "Google Maps", "IMDb", "npm"]
    );
}

#[test]
fn before_the_space_bangs_are_suggested_and_tab_fills_one_in() {
    let mut launcher = type_bang("!y");
    assert_eq!(launcher.titles(), ["YouTube"]);

    launcher.press(Key::Tab);
    launcher.wait_for_answer();

    assert_eq!(launcher.screen().root_search().query, "!yt ");
    assert_eq!(launcher.titles(), ["Open YouTube"]);
}

#[test]
fn enter_on_a_suggestion_fills_it_in_too() {
    let mut launcher = type_bang("!gh");
    run_selected(&mut launcher);

    assert_eq!(launcher.screen().root_search().query, "!gh ");
    assert!(launcher.screen().visible);
}

#[test]
fn ctrl_enter_copies_the_url() {
    let mut launcher = type_bang("!w rust");

    launcher.press_shortcut(Shortcut::ctrl("Enter"));
    launcher.wait_for_answer();

    let copied: Vec<&Effect> =
        launcher.effects().iter().filter(|e| matches!(e, Effect::CopyToClipboard { .. })).collect();
    assert_eq!(
        copied,
        [&Effect::CopyToClipboard { text: "https://en.wikipedia.org/wiki/Special:Search?search=rust".into() }]
    );
}

#[test]
fn search_google_ends_every_root_search() {
    let mut launcher = launcher_with_builtins();
    launcher.hotkey();
    launcher.type_text("disc");
    assert_eq!(launcher.titles(), ["Discord", "Search Google for disc"]);

    launcher.press(Key::Down);
    run_selected(&mut launcher);

    assert_eq!(opened(&launcher), ["https://www.google.com/search?q=disc"]);
}

#[test]
fn bang_searches_are_never_remembered() {
    let mut launcher = type_bang("!yt lofi");
    run_selected(&mut launcher);

    launcher.hotkey();

    assert_eq!(launcher.titles(), Vec::<String>::new());
}
