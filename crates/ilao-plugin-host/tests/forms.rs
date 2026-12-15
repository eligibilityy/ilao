mod common;

use std::time::Duration;

use common::{FakeCatalog, START_MENU, plugin_inbox};
use ilao_core::{
    DropdownList, Effect, KEEP_PLACE_FOR, Key, Layout, Shortcut, Target,
    protocol::{FieldValue, Manifest},
    testing::Harness,
};
use ilao_plugin_host::{rust_plugins, typescript::TypeScriptPlugin};

const MANIFEST: &str = include_str!("plugins/forms/manifest.json");
const SOURCE: &str = include_str!(concat!(env!("OUT_DIR"), "/test-plugins/forms.js"));

fn opened(keyword: &str) -> Harness {
    let (deliver, received) = plugin_inbox();
    let manifest: Manifest = serde_json::from_str(MANIFEST).unwrap();
    let mut plugins = rust_plugins(Box::new(FakeCatalog::with(START_MENU)));
    plugins.push(Box::new(TypeScriptPlugin::new(manifest, SOURCE.into(), deliver)));
    let mut launcher = Harness::new(plugins).receiving_from(received);
    launcher.hotkey();
    launcher.type_text(&format!("{keyword} "));
    launcher.wait_for_answer();
    launcher
}

fn field_titles(launcher: &Harness) -> Vec<String> {
    let form = launcher.screen().list().form.clone().expect("a Form");
    form.fields.iter().map(|f| f.title.clone()).collect()
}

fn submit(launcher: &mut Harness) {
    launcher.press_shortcut(Shortcut::ctrl("Enter"));
    launcher.wait_for_answer();
}

#[test]
fn a_form_shows_its_fields_and_submits_what_was_entered() {
    let mut launcher = opened("survey");
    assert_eq!(launcher.screen().list().layout, Layout::Form);
    assert_eq!(field_titles(&launcher), ["Name", "Notes", "Color", "Newsletter", "When", "Files"]);

    launcher.fill("name", FieldValue::text("Ada"));
    launcher.fill("subscribe", FieldValue::Checked(true));
    submit(&mut launcher);

    let sent = r#"{"color":"blue","files":[],"name":"Ada","notes":"none","subscribe":true,"when":""}"#;
    assert!(launcher.effects().contains(&Effect::CopyToClipboard { text: sent.into() }), "{:?}", launcher.effects());
}

fn focused(launcher: &Harness) -> String {
    let form = launcher.screen().list().form.clone().expect("a Form");
    form.fields[form.focused].title.clone()
}

#[test]
fn tab_and_shift_tab_move_between_fields() {
    let mut launcher = opened("survey");
    assert_eq!(focused(&launcher), "Name");

    launcher.press(Key::Tab);
    launcher.press(Key::Tab);
    assert_eq!(focused(&launcher), "Color");

    launcher.press_shortcut(Shortcut::shift("Tab"));
    assert_eq!(focused(&launcher), "Notes");
}

#[test]
fn a_field_error_shows_next_to_it_and_keeps_the_form_open() {
    let mut launcher = opened("signup");
    launcher.fill("email", FieldValue::text("not an email"));

    submit(&mut launcher);
    launcher.wait_for_answer();

    let form = launcher.screen().list().form.clone().expect("still the Form");
    assert_eq!(form.fields[0].error.as_deref(), Some("Enter an email address"));
    assert_eq!(form.fields[0].value, FieldValue::text("not an email"), "what was typed stays");
    assert!(!launcher.effects().iter().any(|e| matches!(e, Effect::CopyToClipboard { .. })));

    launcher.fill("email", FieldValue::text("ada@example.com"));
    submit(&mut launcher);
    assert!(launcher.effects().contains(&Effect::CopyToClipboard { text: "ada@example.com".into() }));
}

#[test]
fn a_file_picker_opens_the_file_dialog_and_keeps_the_launcher_open_meanwhile() {
    let mut launcher = opened("survey");

    launcher.click(Target::Field(5));
    assert!(launcher.effects().contains(&Effect::ChooseFiles {
        field: "files".into(),
        multiple: false,
        folders: false
    }));
    launcher.lose_focus();
    launcher.hotkey();
    launcher.choose_files("files", &[r"C:\notes.txt"]);

    assert!(launcher.screen().visible);
    let form = launcher.screen().list().form.clone().unwrap();
    assert_eq!(form.fields[5].value, FieldValue::Files(vec![r"C:\notes.txt".into()]));
}

#[test]
fn escape_leaves_a_form() {
    let mut launcher = opened("survey");

    launcher.press(Key::Escape);

    assert!(launcher.screen().list().form.is_none());
}

#[test]
fn a_forms_action_panel_shows_ctrl_enter_for_submitting() {
    let mut launcher = opened("survey");

    launcher.press_shortcut(Shortcut::ctrl("K"));

    let panel = launcher.screen().action_panel.expect("the Action Panel");
    assert_eq!(panel.actions[0].title, "Send");
    assert_eq!(panel.actions[0].shortcut, Some(Shortcut::ctrl("Enter")));
    assert_eq!(launcher.screen().list().primary_shortcut, Shortcut::ctrl("Enter"), "and so does the footer");
}

fn hotkey_field(launcher: &Harness) -> ilao_core::Field {
    launcher.screen().list().form.clone().expect("a Form").fields[0].clone()
}

#[test]
fn a_hotkey_field_keeps_only_a_hotkey_and_says_why_it_refused_one() {
    let mut launcher = opened("bind");

    launcher.fill("hotkey", FieldValue::text("ctrl+shift+k"));
    assert_eq!(hotkey_field(&launcher).value, FieldValue::text("Ctrl+Shift+K"));

    launcher.fill("hotkey", FieldValue::text("Shift+K"));
    let field = hotkey_field(&launcher);
    assert_eq!(field.value, FieldValue::text("Ctrl+Shift+K"), "the last good one stays");
    assert!(field.error.as_deref().is_some_and(|e| e.contains("needs Ctrl, Alt or Win")), "{:?}", field.error);

    launcher.fill("hotkey", FieldValue::text("Alt+F2"));
    submit(&mut launcher);
    assert!(launcher.effects().contains(&Effect::CopyToClipboard { text: "Alt+F2".into() }));
}

#[test]
fn a_hotkey_field_can_be_cleared() {
    let mut launcher = opened("bind");
    launcher.fill("hotkey", FieldValue::text("Win+L"));
    assert!(hotkey_field(&launcher).error.is_some());

    launcher.fill("hotkey", FieldValue::text(""));

    let field = hotkey_field(&launcher);
    assert_eq!((field.value, field.error), (FieldValue::text(""), None));
}

#[test]
fn a_form_isnt_sent_while_a_hotkey_field_shows_why_it_refused_one() {
    let mut launcher = opened("bind");
    launcher.fill("hotkey", FieldValue::text("Ctrl+K"));
    launcher.fill("hotkey", FieldValue::text("K"));

    launcher.press_shortcut(Shortcut::ctrl("Enter"));
    launcher.fill("hotkey", FieldValue::text("Ctrl+J"));
    submit(&mut launcher);

    assert!(!launcher.effects().contains(&Effect::CopyToClipboard { text: "Ctrl+K".into() }));
    assert!(launcher.effects().contains(&Effect::CopyToClipboard { text: "Ctrl+J".into() }));
}

#[test]
fn a_refused_hotkey_stays_on_screen_until_changed() {
    let mut launcher = opened("bind");
    launcher.fill("hotkey", FieldValue::text("K"));
    launcher.press_shortcut(Shortcut::ctrl("Enter"));

    assert!(!launcher.effects().iter().any(|e| matches!(e, Effect::CopyToClipboard { .. })));
    assert!(hotkey_field(&launcher).error.is_some());
}

#[test]
fn a_folder_picker_asks_windows_for_a_folder() {
    let mut launcher = opened("folder");

    launcher.click(Target::Field(0));
    assert!(launcher.effects().contains(&Effect::ChooseFiles {
        field: "folder".into(),
        multiple: false,
        folders: true
    }));
    launcher.choose_files("folder", &[r"C:\Users\Eli\Reports"]);
    submit(&mut launcher);

    let sent = serde_json::to_string(&[r"C:\Users\Eli\Reports"]).unwrap();
    assert!(launcher.effects().contains(&Effect::CopyToClipboard { text: sent }), "{:?}", launcher.effects());
}

#[test]
fn ilaos_own_hotkey_is_recorded_in_a_focused_hotkey_field() {
    let mut launcher = opened("bind");
    launcher.hotkey_registered("Alt+Space");

    launcher.hotkey();

    assert!(launcher.screen().visible);
    assert_eq!(hotkey_field(&launcher).value, FieldValue::text("Alt+Space"));
}

fn name(launcher: &Harness) -> Option<FieldValue> {
    launcher.screen().list().form.as_ref().map(|form| form.fields[0].value.clone())
}

#[test]
fn leaving_a_form_asks_before_throwing_away_what_was_entered() {
    let mut launcher = opened("survey");
    launcher.fill("name", FieldValue::text("Ada"));

    launcher.press(Key::Escape);
    assert_eq!(launcher.screen().confirmation.map(|c| c.title), Some("Discard what you entered?".into()));
    launcher.press(Key::Escape);
    assert_eq!(launcher.screen().confirmation, None);
    assert_eq!(name(&launcher), Some(FieldValue::text("Ada")), "Esc again keeps the Form");

    launcher.click(Target::Back);
    assert!(launcher.screen().confirmation.is_some(), "the back button asks too");
    launcher.press(Key::Enter);
    assert_eq!(name(&launcher), None);
    assert_eq!(launcher.screen().confirmation, None);
}

#[test]
fn a_form_changed_back_to_how_it_started_is_left_without_asking() {
    let mut launcher = opened("survey");
    launcher.fill("name", FieldValue::text("Ada"));
    launcher.fill("name", FieldValue::text(""));

    launcher.press(Key::Escape);

    assert_eq!(launcher.screen().confirmation, None);
    assert_eq!(name(&launcher), None);
}

#[test]
fn what_was_entered_in_a_form_outlasts_a_long_time_hidden() {
    let mut launcher = opened("survey");
    launcher.fill("name", FieldValue::text("Ada"));

    launcher.lose_focus();
    launcher.advance(KEEP_PLACE_FOR + Duration::from_secs(1));
    launcher.hotkey();
    launcher.settle();

    assert_eq!(name(&launcher), Some(FieldValue::text("Ada")));
}

#[test]
fn a_form_nothing_was_entered_in_closes_after_a_long_time_hidden() {
    let mut launcher = opened("survey");

    launcher.lose_focus();
    launcher.advance(KEEP_PLACE_FOR + Duration::from_secs(1));
    launcher.hotkey();

    assert_eq!(name(&launcher), None);
}

fn choices(launcher: &Harness) -> Option<DropdownList> {
    launcher.screen().list().form.clone().expect("a Form").choosing
}

fn choice_titles(launcher: &Harness) -> Vec<String> {
    choices(launcher).expect("the options").options.into_iter().map(|o| o.title).collect()
}

fn color(launcher: &Harness) -> FieldValue {
    launcher.screen().list().form.clone().expect("a Form").fields[2].value.clone()
}

#[test]
fn a_dropdown_opens_at_its_value_and_enter_chooses() {
    let mut launcher = opened("survey");
    assert_eq!(choices(&launcher), None);

    launcher.click(Target::Field(2));
    assert_eq!(focused(&launcher), "Color");
    assert_eq!(choice_titles(&launcher), ["Red", "Blue"]);
    let list = choices(&launcher).unwrap();
    assert_eq!((list.selected, list.options[1].chosen), (Some(1), true));

    launcher.press(Key::Up);
    launcher.press(Key::Enter);
    assert_eq!((choices(&launcher), color(&launcher)), (None, FieldValue::text("red")));
    submit(&mut launcher);
    let sent = |e: &Effect| matches!(e, Effect::CopyToClipboard { text } if text.contains(r#""color":"red""#));
    assert!(launcher.effects().iter().any(sent), "{:?}", launcher.effects());
}

#[test]
fn typing_narrows_a_fields_options_and_a_click_chooses() {
    let mut launcher = opened("survey");
    launcher.click(Target::Field(2));

    launcher.type_text("re");
    assert_eq!(choice_titles(&launcher), ["Red"]);
    launcher.click(Target::DropdownOption(0));

    assert_eq!((choices(&launcher), color(&launcher)), (None, FieldValue::text("red")));
}

#[test]
fn esc_and_a_click_elsewhere_close_only_the_options() {
    for close in [|l: &mut Harness| l.press(Key::Escape), |l: &mut Harness| l.click(Target::Elsewhere)] {
        let mut launcher = opened("survey");
        launcher.click(Target::Field(2));
        launcher.press(Key::Up);

        close(&mut launcher);

        assert_eq!((choices(&launcher), color(&launcher)), (None, FieldValue::text("blue")));
    }
}

#[test]
fn ctrl_p_opens_and_closes_the_dropdown_that_has_the_focus() {
    let mut launcher = opened("survey");
    launcher.press_shortcut(Shortcut::ctrl("P"));
    assert_eq!(choices(&launcher), None);

    launcher.press(Key::Tab);
    launcher.press(Key::Tab);
    launcher.press_shortcut(Shortcut::ctrl("P"));
    assert!(choices(&launcher).is_some());

    launcher.press_shortcut(Shortcut::ctrl("P"));
    assert_eq!(choices(&launcher), None);
}

#[test]
fn hiding_the_launcher_closes_a_fields_options() {
    let mut launcher = opened("survey");
    launcher.click(Target::Field(2));

    launcher.hotkey();
    launcher.hotkey();

    assert_eq!(choices(&launcher), None);
}
