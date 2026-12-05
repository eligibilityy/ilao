mod common;

use common::launcher_with_builtins;
use spotlight_core::{Effect, Key, Shortcut, View, testing::Harness};

fn title(launcher: &Harness) -> Option<String> {
    match launcher.screen().view {
        View::Command(view) => Some(view.title),
        View::RootSearch(_) => None,
    }
}

fn in_snippets(launcher: &mut Harness, query: &str) {
    launcher.hotkey();
    launcher.type_text(&format!("snip {query}"));
    launcher.wait_for_answer();
}

#[test]
fn the_keyword_opens_the_snippets_list() {
    let mut launcher = launcher_with_builtins();

    in_snippets(&mut launcher, "");

    assert_eq!(title(&launcher), Some("Search Snippets".into()));
    assert_eq!(launcher.titles(), ["Thank you", "Meeting follow-up", "Shrug"]);
}

#[test]
fn typing_filters_by_name() {
    let mut launcher = launcher_with_builtins();
    in_snippets(&mut launcher, "");

    launcher.type_over("shr");
    launcher.wait_for_answer();

    assert_eq!(launcher.titles(), ["Shrug"]);
}

#[test]
fn typing_also_finds_words_in_a_snippets_text() {
    let mut launcher = launcher_with_builtins();

    in_snippets(&mut launcher, "summary agreed");

    assert_eq!(launcher.screen().list().query, "summary agreed");
    assert_eq!(launcher.titles(), ["Meeting follow-up"]);
}

#[test]
fn deleting_the_search_brings_every_snippet_back() {
    let mut launcher = launcher_with_builtins();
    in_snippets(&mut launcher, "shrug");

    launcher.type_over("");
    launcher.wait_for_answer();

    assert_eq!(launcher.titles(), ["Thank you", "Meeting follow-up", "Shrug"]);
}

const SHRUG: &str = r"¯\_(ツ)_/¯";

#[test]
fn enter_pastes_the_snippet_into_the_app_the_user_was_in() {
    let mut launcher = launcher_with_builtins();
    in_snippets(&mut launcher, "shrug");

    launcher.press(Key::Enter);
    launcher.wait_for_answer();

    let effects = launcher.effects();
    let hide = effects.iter().position(|e| *e == Effect::Hide { give_focus_back: true });
    let paste = effects.iter().position(|e| *e == Effect::Paste { text: SHRUG.into() });
    assert!(hide.is_some() && paste > hide, "{effects:?}");
    assert!(!launcher.screen().visible);
    launcher.hotkey();
    assert_eq!(title(&launcher), None);
}

#[test]
fn ctrl_enter_copies_the_snippet_instead() {
    let mut launcher = launcher_with_builtins();
    in_snippets(&mut launcher, "shrug");

    launcher.press_shortcut(Shortcut::ctrl("Enter"));
    launcher.wait_for_answer();

    assert!(launcher.effects().contains(&Effect::CopyToClipboard { text: SHRUG.into() }));
    assert!(!launcher.effects().iter().any(|e| matches!(e, Effect::Paste { .. })));
}

#[test]
fn the_action_panel_offers_paste_and_copy() {
    let mut launcher = launcher_with_builtins();
    in_snippets(&mut launcher, "shrug");

    launcher.press_shortcut(Shortcut::ctrl("K"));

    let actions: Vec<String> = launcher.screen().action_panel.unwrap().actions.into_iter().map(|a| a.title).collect();
    assert_eq!(actions, ["Paste", "Copy to Clipboard"]);
}

#[test]
fn the_selected_snippets_full_text_shows_in_a_detail_pane() {
    let mut launcher = launcher_with_builtins();

    in_snippets(&mut launcher, "meeting");

    let detail = launcher.screen().list().detail.clone().expect("a detail pane");
    assert!(detail.markdown.contains("Here is a quick summary of what we agreed:"), "{}", detail.markdown);
}
