mod common;

use common::{launcher_with_builtins, wait_until};
use spotlight_core::{Effect, Key, Shortcut, View, protocol::FieldValue, testing::Harness};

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
fn the_action_panel_offers_paste_copy_and_managing_snippets() {
    let mut launcher = launcher_with_builtins();
    in_snippets(&mut launcher, "shrug");

    launcher.press_shortcut(Shortcut::ctrl("K"));

    let actions: Vec<String> = launcher.screen().action_panel.unwrap().actions.into_iter().map(|a| a.title).collect();
    assert_eq!(actions, ["Paste", "Copy to Clipboard", "Create Snippet", "Edit Snippet", "Delete Snippet"]);
}

#[test]
fn the_selected_snippets_full_text_shows_in_a_detail_pane() {
    let mut launcher = launcher_with_builtins();

    in_snippets(&mut launcher, "meeting");

    let detail = launcher.screen().list().detail.clone().expect("a detail pane");
    assert!(detail.markdown.contains("Here is a quick summary of what we agreed:"), "{}", detail.markdown);
}

fn in_form(launcher: &Harness) -> bool {
    launcher.screen().list().form.is_some()
}

// Goes back to the list, and waits for it to show the saved Snippet.
fn save_form(launcher: &mut Harness, then_shown: &[&str]) {
    launcher.press_shortcut(Shortcut::ctrl("Enter"));
    wait_until(launcher, |l| !in_form(l) && l.titles() == then_shown);
}

#[test]
fn a_new_snippet_is_created_through_a_form_and_shows_in_the_list() {
    let mut launcher = launcher_with_builtins();
    in_snippets(&mut launcher, "");

    launcher.press_shortcut(Shortcut::ctrl("N"));
    wait_until(&mut launcher, in_form);
    assert_eq!(title(&launcher), Some("Create Snippet".into()));
    launcher.fill("name", FieldValue::text("Sign-off"));
    launcher.fill("text", FieldValue::text("Best wishes, Ada"));
    save_form(&mut launcher, &["Thank you", "Meeting follow-up", "Shrug", "Sign-off"]);

    assert_eq!(title(&launcher), Some("Search Snippets".into()));
}

#[test]
fn a_snippet_needs_a_name_and_text() {
    let mut launcher = launcher_with_builtins();
    in_snippets(&mut launcher, "");
    launcher.press_shortcut(Shortcut::ctrl("N"));
    wait_until(&mut launcher, in_form);

    launcher.press_shortcut(Shortcut::ctrl("Enter"));
    wait_until(&mut launcher, |l| l.screen().list().form.as_ref().is_some_and(|f| f.fields[0].error.is_some()));

    let form = launcher.screen().list().form.clone().unwrap();
    let errors: Vec<_> = form.fields.iter().map(|f| f.error.as_deref()).collect();
    assert_eq!(errors, [Some("Enter a name"), Some("Enter the text to paste")]);
}

#[test]
fn editing_a_snippet_starts_from_what_it_says_and_saves_the_change() {
    let mut launcher = launcher_with_builtins();
    in_snippets(&mut launcher, "");
    launcher.press(Key::Down);
    launcher.press(Key::Down);

    launcher.press_shortcut(Shortcut::ctrl("E"));
    wait_until(&mut launcher, in_form);
    let form = launcher.screen().list().form.clone().unwrap();
    assert_eq!(form.fields[0].value, FieldValue::text("Shrug"));
    launcher.fill("name", FieldValue::text("Whatever"));
    save_form(&mut launcher, &["Thank you", "Meeting follow-up", "Whatever"]);

    assert_eq!(launcher.screen().list().selected, Some(2), "the edited Snippet stays selected");
}

#[test]
fn deleting_a_snippet_asks_first() {
    let mut launcher = launcher_with_builtins();
    in_snippets(&mut launcher, "");

    launcher.press_shortcut(Shortcut::ctrl_shift("X"));
    assert!(launcher.screen().confirmation.is_some());
    launcher.press(Key::Enter);
    wait_until(&mut launcher, |l| l.titles().len() == 2);

    assert_eq!(launcher.titles(), ["Meeting follow-up", "Shrug"]);
}

#[test]
fn hiding_before_a_form_opens_leaves_the_list_as_it_was() {
    let mut launcher = launcher_with_builtins();
    in_snippets(&mut launcher, "");

    launcher.press_shortcut(Shortcut::ctrl("N"));
    launcher.lose_focus();
    launcher.hotkey();
    // The Action's answer, its View for the old query, then the list asked for on showing.
    for _ in 0..3 {
        launcher.wait_for_answer();
    }

    assert!(!in_form(&launcher));
    assert_eq!(launcher.titles(), ["Thank you", "Meeting follow-up", "Shrug"]);
}

#[test]
fn when_nothing_matches_a_snippet_can_be_created_from_the_search() {
    let mut launcher = launcher_with_builtins();
    in_snippets(&mut launcher, "sign-off");
    assert_eq!(launcher.titles(), ["Create Snippet"]);

    launcher.press(Key::Enter);
    wait_until(&mut launcher, in_form);

    let form = launcher.screen().list().form.clone().unwrap();
    assert_eq!(form.fields[0].value, FieldValue::text("sign-off"));
}
