mod common;

use std::time::Duration;

use common::{AppData, launcher_with_builtins, wait_until};
use ilao_core::{
    Accessory, Effect, KEEP_PLACE_FOR, Key, Layout, Shortcut, ToastKind, View, protocol::FieldValue, testing::Harness,
};

const SEED_MANIFEST: &str = r#"{ "id": "notes", "name": "Seed", "apiVersion": 1,
    "commands": [{ "id": "seed", "title": "Seed" }] }"#;

const THREE: &str = r##"[
    { text: "Groceries #home\nmilk and eggs", changed: daysAgo(1) },
    { text: "# Standup\nAsk about the #work laptop", changed: daysAgo(0) },
    { text: "Wi-Fi password\nhunter2", changed: daysAgo(2), pinned: true },
    { text: "Old plan\n#work", changed: daysAgo(3), archived: true },
]"##;

fn seeded(test: &str, notes: &str) -> (AppData, Harness) {
    let app_data = AppData::new(&format!("notes-{test}"));
    let source = format!(
        r#"const daysAgo = (days) => Date.now() - days * 24 * 60 * 60 * 1000;
        export default {{ commands: {{ seed: () => {{
            const all = {notes}.map((note, i) => ({{ id: `n${{i}}`, ...note }}));
            __ilao.storageSet("notes", JSON.stringify(all));
            __ilao.hud("Seeded");
        }} }} }};"#
    );
    app_data.add("seed", SEED_MANIFEST, &source);
    let (mut launcher, problems) = app_data.start();
    assert_eq!(problems, [] as [String; 0]);
    launcher.type_text("seed");
    launcher.press(Key::Enter);
    launcher.wait_for_run_answer();
    app_data.remove("seed");
    let mut launcher = app_data.start().0;
    open(&mut launcher);
    (app_data, launcher)
}

fn open(launcher: &mut Harness) {
    launcher.type_over("notes ");
    wait_until(launcher, listed);
    launcher.settle();
}

fn listed(launcher: &Harness) -> bool {
    let screen = launcher.screen();
    screen.list().dropdown.is_some()
}

fn read(launcher: &mut Harness) {
    launcher.press(Key::Enter);
    wait_until(launcher, |l| l.screen().list().detail.is_some());
}

fn search(launcher: &mut Harness, text: &str) {
    launcher.type_over(text);
    launcher.settle();
}

fn shortcut(launcher: &mut Harness, shortcut: Shortcut) {
    launcher.press_shortcut(shortcut);
    launcher.settle();
}

fn enter(launcher: &mut Harness) {
    launcher.press(Key::Enter);
    launcher.settle();
}

fn in_form(launcher: &Harness) -> bool {
    launcher.screen().list().form.is_some()
}

fn write(launcher: &mut Harness, text: &str) {
    wait_until(launcher, in_form);
    launcher.fill("text", FieldValue::text(text));
    shortcut(launcher, Shortcut::ctrl("Enter"));
}

fn choose(launcher: &mut Harness, option: &str) {
    launcher.press_shortcut(Shortcut::ctrl("P"));
    launcher.type_text(option);
    enter(launcher);
}

fn headings(launcher: &Harness) -> Vec<String> {
    launcher.screen().list().sections.iter().map(|s| s.title.clone()).collect()
}

fn markdown(launcher: &Harness) -> String {
    let screen = launcher.screen();
    assert_eq!(screen.list().layout, Layout::Detail);
    screen.list().detail.clone().expect("the note").markdown
}

fn toast(launcher: &Harness) -> Option<(ToastKind, String)> {
    launcher.screen().toast.map(|t| (t.kind, t.title))
}

fn said(launcher: &Harness, hud: &str) -> bool {
    launcher.effects().iter().any(|e| matches!(e, Effect::Hud { message, .. } if message == hud))
}

#[test]
fn pinned_notes_come_first_then_the_latest_changed() {
    let (_data, launcher) = seeded("order", THREE);

    assert_eq!(launcher.titles(), ["Wi-Fi password", "Standup", "Groceries #home"]);
    assert_eq!(headings(&launcher), ["Pinned", "Notes"]);
}

#[test]
fn a_row_shows_the_next_line_the_tags_and_when_it_changed() {
    let (_data, launcher) = seeded("row", THREE);
    let row = launcher.screen().list().results[1].clone();

    assert_eq!(row.subtitle, "Ask about the #work laptop");
    let tag = Accessory::Tag { text: "#work".into(), color: None };
    assert_eq!(row.accessories, [tag, Accessory::Text { text: "Today".into() }]);
}

#[test]
fn search_looks_through_the_whole_text_and_shows_the_line_it_found() {
    let (_data, mut launcher) =
        seeded("search", r#"[{ text: "Trip\nhotel\nflight at nine", changed: 1 }, { text: "Other", changed: 2 }]"#);

    search(&mut launcher, "NINE trip");

    assert_eq!(launcher.titles(), ["Trip"]);
    assert_eq!(launcher.screen().list().results[0].subtitle, "flight at nine");
}

#[test]
fn enter_opens_a_note_to_read_and_escape_goes_back() {
    let (_data, mut launcher) = seeded("read", r#"[{ text: "Plan\none\ntwo\n```\na  b\n```", changed: 1 }]"#);

    read(&mut launcher);
    assert_eq!(markdown(&launcher), "# Plan  \none  \ntwo  \n```\na  b\n```");

    launcher.press(Key::Escape);
    launcher.settle();
    assert_eq!(launcher.titles(), ["Plan"]);
}

#[test]
fn editing_while_reading_shows_the_new_text() {
    let (_data, mut launcher) = seeded("edit", THREE);
    search(&mut launcher, "standup");
    enter(&mut launcher);

    shortcut(&mut launcher, Shortcut::ctrl("E"));
    wait_until(&mut launcher, in_form);
    let form = launcher.screen().list().form.clone().unwrap();
    assert_eq!(form.fields[0].value, FieldValue::text("# Standup\nAsk about the #work laptop"));
    write(&mut launcher, "Retro\ncake");

    assert_eq!(markdown(&launcher), "# Retro  \ncake  ");
    launcher.press(Key::Escape);
    launcher.settle();
    search(&mut launcher, "");
    assert_eq!(launcher.titles(), ["Wi-Fi password", "Retro", "Groceries #home"]);
}

#[test]
fn saving_a_note_unchanged_keeps_its_place() {
    let (_data, mut launcher) = seeded("unchanged", THREE);
    search(&mut launcher, "groceries");
    shortcut(&mut launcher, Shortcut::ctrl("E"));
    wait_until(&mut launcher, in_form);
    shortcut(&mut launcher, Shortcut::ctrl("Enter"));
    search(&mut launcher, "");

    assert_eq!(launcher.titles(), ["Wi-Fi password", "Standup", "Groceries #home"]);
}

#[test]
fn copying_a_note_copies_what_was_written() {
    let (_data, mut launcher) = seeded("copy", THREE);
    search(&mut launcher, "standup");
    enter(&mut launcher);

    shortcut(&mut launcher, Shortcut::ctrl_shift("C"));

    let text = "# Standup\nAsk about the #work laptop".into();
    assert!(launcher.effects().contains(&Effect::CopyToClipboard { text }), "{:?}", launcher.effects());
}

#[test]
fn with_no_notes_enter_writes_one() {
    let mut launcher = launcher_with_builtins();
    launcher.hotkey();
    open(&mut launcher);
    assert_eq!(launcher.screen().list().empty.clone().unwrap().title, "No notes");

    enter(&mut launcher);
    write(&mut launcher, "First\nnote\n\n");

    assert_eq!(launcher.titles(), ["First"]);
    assert_eq!(toast(&launcher), Some((ToastKind::Done, "Note saved".into())));
    read(&mut launcher);
    assert_eq!(markdown(&launcher), "# First  \nnote  ");
}

#[test]
fn a_note_starts_with_what_was_searched_for_and_shows_once_saved() {
    let (_data, mut launcher) = seeded("found-none", THREE);
    choose(&mut launcher, "Archive");
    search(&mut launcher, "Call Ada");
    assert_eq!(launcher.screen().list().empty.clone().unwrap().title, "No notes found");

    enter(&mut launcher);
    wait_until(&mut launcher, in_form);
    assert_eq!(launcher.screen().list().form.clone().unwrap().fields[0].value, FieldValue::text("Call Ada"));
    shortcut(&mut launcher, Shortcut::ctrl("Enter"));

    assert_eq!(launcher.titles(), ["Wi-Fi password", "Call Ada", "Standup", "Groceries #home"]);
}

#[test]
fn an_empty_note_is_not_saved() {
    let mut launcher = launcher_with_builtins();
    launcher.hotkey();
    open(&mut launcher);
    enter(&mut launcher);

    write(&mut launcher, " \n ");

    let form = launcher.screen().list().form.clone().expect("still the Form");
    assert_eq!(form.fields[0].error.as_deref(), Some("Write something first"));
}

#[test]
fn a_new_note_from_root_search_is_saved_and_hides_the_launcher() {
    let mut launcher = launcher_with_builtins();
    launcher.hotkey();
    search(&mut launcher, "new note");
    enter(&mut launcher);
    launcher.selected_text(None);
    launcher.settle();

    write(&mut launcher, "Quick one");
    assert!(said(&launcher, "Note saved"), "{:?}", launcher.effects());
    assert!(!launcher.screen().visible);

    launcher.hotkey();
    open(&mut launcher);
    assert_eq!(launcher.titles(), ["Quick one"]);
}

#[test]
fn a_new_note_starts_with_the_selected_text_and_saves_nothing_by_itself() {
    let mut launcher = launcher_with_builtins();
    launcher.hotkey();
    search(&mut launcher, "new note");
    enter(&mut launcher);
    launcher.selected_text(Some("Ada's number\n555 0100"));
    wait_until(&mut launcher, in_form);

    assert_eq!(written(&launcher), Some(FieldValue::text("Ada's number\n555 0100")));
    assert!(!said(&launcher, "Note saved"));
}

#[test]
fn what_was_typed_in_root_search_can_be_saved_as_a_note() {
    let mut launcher = launcher_with_builtins();
    launcher.hotkey();
    search(&mut launcher, "ask ada about lunch");
    let at = launcher.titles().iter().position(|t| t == "Save as Note \"ask ada about lunch\"").expect("the Fallback");
    for _ in 0..at {
        launcher.press(Key::Down);
    }
    enter(&mut launcher);
    assert!(said(&launcher, "Note saved"), "{:?}", launcher.effects());

    launcher.hotkey();
    open(&mut launcher);
    assert_eq!(launcher.titles(), ["ask ada about lunch"]);
}

#[test]
fn pinning_moves_a_note_to_the_top_and_back() {
    let (_data, mut launcher) = seeded("pin", THREE);
    search(&mut launcher, "groceries");

    shortcut(&mut launcher, Shortcut::ctrl_shift("P"));
    assert_eq!(headings(&launcher), ["Pinned"]);

    shortcut(&mut launcher, Shortcut::ctrl_shift("P"));
    assert_eq!(headings(&launcher), ["Notes"]);
}

#[test]
fn the_dropdown_narrows_to_a_tag() {
    let (_data, mut launcher) = seeded("tags", THREE);
    launcher.press_shortcut(Shortcut::ctrl("P"));
    let list = launcher.screen().list().dropdown.clone().unwrap().list.unwrap();
    let options: Vec<_> = list.options.iter().map(|o| o.title.as_str()).collect();
    assert_eq!(options, ["All Notes", "Archive", "#home", "#work"]);
    launcher.press(Key::Escape);

    choose(&mut launcher, "#work");

    assert_eq!(launcher.titles(), ["Standup"], "not the archived one");
}

#[test]
fn tags_are_words_after_a_hash_outside_code() {
    let (_data, mut launcher) = seeded(
        "tag-words",
        r##"[{ text: "#Work and (#work), #été-2\nissue #12, a.com/#top, C# x#y\n```\n#include\n```", changed: 1 }]"##,
    );
    launcher.press_shortcut(Shortcut::ctrl("P"));

    let list = launcher.screen().list().dropdown.clone().unwrap().list.unwrap();
    let options: Vec<_> = list.options.iter().map(|o| o.title.as_str()).collect();
    assert_eq!(options, ["All Notes", "Archive", "#work", "#été-2"]);
}

#[test]
fn archiving_puts_a_note_away_until_it_is_taken_out() {
    let (_data, mut launcher) = seeded("archive", THREE);
    enter(&mut launcher);

    shortcut(&mut launcher, Shortcut::ctrl_shift("A"));
    assert_eq!(launcher.titles(), ["Standup", "Groceries #home"], "back in the list");
    assert_eq!(toast(&launcher), Some((ToastKind::Done, "Note archived".into())));

    choose(&mut launcher, "Archive");
    assert_eq!(launcher.titles(), ["Wi-Fi password", "Old plan"]);
    assert_eq!(headings(&launcher), ["Archive"]);

    shortcut(&mut launcher, Shortcut::ctrl_shift("A"));
    assert_eq!(launcher.titles(), ["Old plan"]);
    choose(&mut launcher, "All Notes");
    assert_eq!(launcher.titles(), ["Standup", "Groceries #home", "Wi-Fi password"]);
}

#[test]
fn deleting_a_note_asks_first() {
    let (_data, mut launcher) = seeded("delete", THREE);
    enter(&mut launcher);

    launcher.press_shortcut(Shortcut::ctrl_shift("X"));
    assert_eq!(launcher.screen().confirmation.unwrap().title, "Delete \"Wi-Fi password\"?");
    enter(&mut launcher);

    assert_eq!(launcher.titles(), ["Standup", "Groceries #home"]);
}

#[test]
fn notes_stay_out_of_root_search() {
    let (_data, mut launcher) = seeded("root", THREE);
    launcher.press(Key::Escape);
    assert!(matches!(launcher.screen().view, View::RootSearch(_)));

    search(&mut launcher, "groceries");

    assert!(!launcher.titles().contains(&"Groceries #home".to_string()));
}

#[test]
fn a_long_note_is_kept_whole() {
    let mut launcher = launcher_with_builtins();
    launcher.hotkey();
    open(&mut launcher);
    enter(&mut launcher);
    let long = "A long line of text, again and again.\n".repeat(5000);

    write(&mut launcher, &long);
    wait_until(&mut launcher, |l| !l.titles().is_empty());
    read(&mut launcher);

    assert_eq!(markdown(&launcher).lines().count(), 5000);
}

fn half_written(hotkey: &str) -> Harness {
    let mut launcher = launcher_with_builtins();
    launcher.settings_file(&format!(r#"{{ "hotkeys": {{ "{hotkey}": "Ctrl+Shift+J" }} }}"#));
    launcher.command_hotkey_registered("Ctrl+Shift+J");
    launcher.hotkey();
    open(&mut launcher);
    launcher.press(Key::Enter);
    wait_until(&mut launcher, in_form);
    launcher.fill("text", FieldValue::text("Half a thou"));
    launcher
}

fn written(launcher: &Harness) -> Option<FieldValue> {
    launcher.screen().list().form.as_ref().map(|form| form.fields[0].value.clone())
}

fn asks_to_discard(launcher: &Harness) -> bool {
    launcher.screen().confirmation.is_some_and(|c| c.title == "Discard what you entered?")
}

#[test]
fn opening_settings_or_another_view_asks_before_losing_a_half_written_note() {
    let mut launcher = half_written("clipboard-history/clipboard-history");
    launcher.press_shortcut(Shortcut::ctrl(","));
    assert!(asks_to_discard(&launcher));
    launcher.press(Key::Escape);

    launcher.lose_focus();
    launcher.press_command_hotkey("Ctrl+Shift+J");
    assert!(launcher.screen().visible);
    assert!(asks_to_discard(&launcher));
    launcher.press(Key::Escape);

    launcher.lose_focus();
    launcher.open_settings_from_tray();
    assert!(asks_to_discard(&launcher));
    launcher.press(Key::Escape);

    assert_eq!(written(&launcher), Some(FieldValue::text("Half a thou")));
}

#[test]
fn a_command_run_by_its_hotkey_leaves_a_half_written_note_alone() {
    for hotkey in ["system/lock-screen", "system/shut-down"] {
        let mut launcher = half_written(hotkey);
        launcher.lose_focus();

        launcher.press_command_hotkey("Ctrl+Shift+J");
        launcher.settle();
        if launcher.screen().confirmation.is_some() {
            launcher.press(Key::Escape);
        }
        assert!(!launcher.screen().visible, "{hotkey}");

        launcher.hotkey();
        assert_eq!(written(&launcher), Some(FieldValue::text("Half a thou")), "{hotkey}");
    }
}

#[test]
fn escape_while_a_note_is_being_saved_does_not_ask() {
    let mut launcher = half_written("system/lock-screen");
    launcher.press_shortcut(Shortcut::ctrl("Enter"));

    launcher.press(Key::Escape);

    assert_eq!(launcher.screen().confirmation, None);
    assert_eq!(written(&launcher), None);
    launcher.settle();
    open_again(&mut launcher);
    assert_eq!(launcher.titles(), ["Half a thou"]);
}

#[test]
fn a_note_saved_while_the_launcher_hides_is_not_kept_as_unsaved() {
    let mut launcher = half_written("system/lock-screen");
    launcher.press_shortcut(Shortcut::ctrl("Enter"));
    launcher.lose_focus();
    launcher.settle();

    launcher.advance(KEEP_PLACE_FOR + Duration::from_secs(1));
    launcher.hotkey();

    assert_eq!(written(&launcher), None);
}

fn open_again(launcher: &mut Harness) {
    launcher.press(Key::Escape);
    open(launcher);
}

#[test]
fn a_note_refused_for_being_empty_is_still_asked_about() {
    let mut launcher = half_written("system/lock-screen");
    write(&mut launcher, "  ");

    launcher.press(Key::Escape);

    assert!(asks_to_discard(&launcher));
}

#[test]
fn code_within_a_line_is_neither_a_code_block_nor_a_tag() {
    let (_data, mut launcher) = seeded(
        "inline-code",
        r##"[{ text: "```ls``` lists files\n`#include` [x](#top) #हिन्दी\n- one\n    ```\n    #define\n    ```", changed: 1 }]"##,
    );

    assert_eq!(launcher.titles(), ["```ls``` lists files"]);
    let tags: Vec<_> = launcher.screen().list().results[0].accessories.clone();
    assert_eq!(tags[0], Accessory::Tag { text: "#हिन्दी".into(), color: None });
    assert_eq!(tags.len(), 2);
    read(&mut launcher);
    assert!(markdown(&launcher).starts_with("# ```ls``` lists files  \n"), "{}", markdown(&launcher));
}
