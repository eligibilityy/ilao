mod common;

use common::{launcher_with_builtins, wait_until};
use spotlight_core::{Effect, Icon, Key, Layout, Shortcut, testing::Harness};

fn emoji_search(query: &str) -> Harness {
    let mut launcher = launcher_with_builtins();
    open_emoji(&mut launcher, query);
    launcher
}

fn open_emoji(launcher: &mut Harness, query: &str) {
    if !launcher.screen().visible {
        launcher.hotkey();
    }
    launcher.type_over(&format!("e {query}"));
    wait_until(launcher, |l| {
        let list = l.screen().list().clone();
        list.query == query && matches!(list.layout, Layout::Grid { .. }) && !list.results.is_empty()
    });
}

fn selected_icon(launcher: &Harness) -> Option<Icon> {
    let list = launcher.screen().list().clone();
    list.results[list.selected.unwrap()].icon.clone()
}

fn emoji(emoji: &str) -> Option<Icon> {
    Some(Icon::Emoji { emoji: emoji.into() })
}

#[test]
fn typing_after_the_keyword_finds_emoji_in_a_grid() {
    let launcher = emoji_search("smile");

    assert!(matches!(launcher.screen().list().layout, Layout::Grid { .. }));
    let found = launcher.screen().list().results.iter().find(|r| r.icon == emoji("😄")).cloned();
    assert_eq!(found.map(|r| r.title).as_deref(), Some("grinning face with smiling eyes"));
}

#[test]
fn an_emojis_whole_name_puts_it_first() {
    let launcher = emoji_search("grinning face with smiling eyes");

    assert_eq!(selected_icon(&launcher), emoji("😄"));
}

#[test]
fn emoji_are_also_found_by_their_keywords() {
    let launcher = emoji_search("lol");

    assert!(launcher.screen().list().results.iter().any(|r| r.icon == emoji("😂")));
}

#[test]
fn enter_pastes_the_emoji() {
    let mut launcher = emoji_search("grinning face with smiling eyes");

    launcher.press(Key::Enter);
    launcher.wait_for_run_answer();

    assert!(launcher.effects().contains(&Effect::Paste { text: "😄".into() }));
}

#[test]
fn ctrl_enter_copies_the_emoji() {
    let mut launcher = emoji_search("grinning face with smiling eyes");

    launcher.press_shortcut(Shortcut::ctrl("Enter"));
    launcher.wait_for_run_answer();

    assert!(launcher.effects().contains(&Effect::CopyToClipboard { text: "😄".into() }));
}

#[test]
fn an_emoji_used_before_comes_first_with_nothing_typed() {
    let mut launcher = emoji_search("party popper");
    assert_eq!(selected_icon(&launcher), emoji("🎉"));
    launcher.press(Key::Enter);
    launcher.wait_for_run_answer();

    open_emoji(&mut launcher, "");

    assert_eq!(launcher.screen().list().results[0].icon, emoji("🎉"));
}
