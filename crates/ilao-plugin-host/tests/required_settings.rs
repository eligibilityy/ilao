mod common;

use common::{plugin_inbox, wait_until};
use ilao_core::{
    Effect, Field, Key, Reload, Shortcut, View,
    protocol::{FieldKind, FieldValue, Manifest, Plugin, SettingKind, SettingSpec, SettingValue},
    testing::Harness,
};
use ilao_plugin_host::typescript::{Deliver, TypeScriptPlugin};

const MANIFEST: &str = include_str!("plugins/tracker/manifest.json");
const TRACKER: &str = include_str!(concat!(env!("OUT_DIR"), "/test-plugins/tracker.js"));
const FOUND: &str = "me@example.com with 7 characters";
const ISSUES_HOTKEY: &str = "Ctrl+Alt+I";
const SYNC_HOTKEY: &str = "Ctrl+Alt+S";
const WIPE_HOTKEY: &str = "Ctrl+Alt+W";
const HOTKEYS: &str = r#""hotkeys": {
    "tracker/issues": "Ctrl+Alt+I", "tracker/sync": "Ctrl+Alt+S", "tracker/wipe": "Ctrl+Alt+W"
}"#;

fn manifest() -> Manifest {
    serde_json::from_str(MANIFEST).unwrap()
}

fn tracker_with(manifest: Manifest) -> (Harness, Deliver) {
    let (deliver, received) = plugin_inbox();
    let plugin = TypeScriptPlugin::new(manifest, TRACKER.into(), deliver.clone());
    let mut launcher = Harness::new(vec![Box::new(plugin) as Box<dyn Plugin>]).receiving_from(received);
    launcher.settings_file(&format!("{{ {HOTKEYS} }}"));
    for hotkey in [ISSUES_HOTKEY, SYNC_HOTKEY, WIPE_HOTKEY] {
        launcher.command_hotkey_registered(hotkey);
    }
    (launcher, deliver)
}

fn tracker() -> Harness {
    tracker_with(manifest()).0
}

fn open_tracker() -> Harness {
    let mut launcher = tracker();
    launcher.hotkey();
    launcher
}

fn title(launcher: &Harness) -> String {
    match launcher.screen().view {
        View::Command(view) => view.title,
        View::RootSearch(_) => "Root Search".into(),
    }
}

fn fields(launcher: &Harness) -> Vec<Field> {
    launcher.screen().list().form.clone().map(|f| f.fields).unwrap_or_default()
}

fn asked(launcher: &Harness) -> Vec<String> {
    fields(launcher).into_iter().map(|f| f.title).collect()
}

fn errors(launcher: &Harness) -> Vec<Option<String>> {
    fields(launcher).into_iter().map(|f| f.error).collect()
}

fn save(launcher: &mut Harness) {
    launcher.press_shortcut(Shortcut::ctrl("Enter"));
}

fn fill_in(launcher: &mut Harness) {
    assert_eq!(asked(launcher), ["Token", "Owner"]);
    launcher.fill("token", FieldValue::text("hunter2"));
    launcher.fill("owner", FieldValue::text("me"));
    save(launcher);
}

fn run_titled(launcher: &mut Harness, query: &str, title: &str) {
    launcher.type_over(query);
    launcher.settle();
    let at = launcher.titles().iter().position(|t| t == title);
    for _ in 0..at.unwrap_or_else(|| panic!("no {title} in {:?}", launcher.titles())) {
        launcher.press(Key::Down);
    }
    launcher.press(Key::Enter);
}

fn shows_found(launcher: &mut Harness) {
    wait_until(launcher, |l| l.titles() == [FOUND]);
    assert_eq!(title(launcher), "My Issues");
}

fn huds(launcher: &Harness) -> Vec<String> {
    let huds = launcher.effects().iter().filter_map(|e| match e {
        Effect::Hud { message, .. } => Some(message.clone()),
        _ => None,
    });
    huds.collect()
}

#[test]
fn only_the_missing_settings_are_asked_for_with_their_descriptions() {
    let mut launcher = open_tracker();

    run_titled(&mut launcher, "my issues", "My Issues");

    assert_eq!(title(&launcher), "Set Up Tracker");
    let fields = fields(&launcher);
    let shown: Vec<_> = fields.iter().map(|f| (f.title.as_str(), f.description.as_deref(), f.kind.clone())).collect();
    let about_token = "Made under Settings → Developer on the website.";
    assert_eq!(shown, [("Token", Some(about_token), FieldKind::Password), ("Owner", None, FieldKind::Text)]);
    assert_eq!(fields[0].placeholder.as_deref(), Some("ghp_…"));
    assert_eq!(fields[1].placeholder.as_deref(), Some("octocat"));
    assert_eq!(launcher.screen().list().primary_action.as_deref(), Some("Save and Continue"));
}

#[test]
fn saving_goes_on_to_the_command_and_keeps_the_settings() {
    let mut launcher = open_tracker();
    run_titled(&mut launcher, "my issues", "My Issues");

    fill_in(&mut launcher);

    shows_found(&mut launcher);
    let saved = launcher.saved_settings().unwrap();
    assert_eq!(saved.plugins["tracker"], [("owner".to_string(), SettingValue::text("me"))].into());
    let passwords: Vec<_> = launcher.effects().iter().filter(|e| matches!(e, Effect::SavePassword { .. })).collect();
    assert_eq!(passwords.len(), 1);

    launcher.press(Key::Escape);
    assert_eq!((title(&launcher).as_str(), launcher.screen().list().query.as_str()), ("Root Search", "my issues"));
    launcher.press(Key::Enter);
    shows_found(&mut launcher);
}

#[test]
fn a_no_view_command_runs_with_what_was_typed_for_it() {
    let mut launcher = open_tracker();
    run_titled(&mut launcher, "sync", "Sync Issues");
    assert_eq!(huds(&launcher), [] as [String; 0]);

    fill_in(&mut launcher);

    wait_until(&mut launcher, |l| !huds(l).is_empty());
    assert_eq!(huds(&launcher), [format!("{FOUND} for sync")]);
}

#[test]
fn a_fallback_command_gets_what_was_typed_after_asking() {
    let mut launcher = open_tracker();
    run_titled(&mut launcher, "login bug", "Find Issue");

    fill_in(&mut launcher);

    shows_found(&mut launcher);
    assert_eq!(launcher.screen().list().query, "login bug");
}

#[test]
fn a_keyword_asks_too_and_keeps_what_follows_it() {
    let mut launcher = open_tracker();
    launcher.type_over("issues ");
    launcher.type_over("issues login");

    fill_in(&mut launcher);

    shows_found(&mut launcher);
    assert_eq!(launcher.screen().list().query, "login");
}

#[test]
fn a_hotkey_asks_too() {
    let mut launcher = tracker();
    launcher.press_command_hotkey(ISSUES_HOTKEY);
    assert!(launcher.screen().visible);

    fill_in(&mut launcher);

    shows_found(&mut launcher);
}

#[test]
fn a_no_view_commands_hotkey_shows_the_launcher_only_to_ask() {
    let mut launcher = tracker();
    launcher.press_command_hotkey(SYNC_HOTKEY);
    assert!(launcher.screen().visible);

    fill_in(&mut launcher);

    assert!(!launcher.screen().visible);
    wait_until(&mut launcher, |l| !huds(l).is_empty());
    assert_eq!(huds(&launcher), [FOUND]);
    assert!(!launcher.screen().visible);
}

#[test]
fn the_same_hotkey_hides_the_form_and_shows_it_again() {
    for hotkey in [ISSUES_HOTKEY, SYNC_HOTKEY] {
        let mut launcher = tracker();
        launcher.press_command_hotkey(hotkey);
        launcher.press_command_hotkey(hotkey);
        assert!(!launcher.screen().visible);

        launcher.press_command_hotkey(hotkey);

        assert!(launcher.screen().visible);
        assert_eq!(asked(&launcher), ["Token", "Owner"]);
        launcher.press(Key::Escape);
        assert!(fields(&launcher).is_empty());
    }
}

#[test]
fn esc_goes_back_without_running_the_command() {
    let mut launcher = open_tracker();
    run_titled(&mut launcher, "sync", "Sync Issues");
    launcher.fill("owner", FieldValue::text("me"));
    launcher.press(Key::Escape);
    assert_eq!((title(&launcher).as_str(), launcher.screen().list().query.as_str()), ("Root Search", "sync"));

    launcher.type_over("issues login");
    launcher.press(Key::Escape);
    assert_eq!((title(&launcher).as_str(), launcher.screen().list().query.as_str()), ("Root Search", ""));
    assert!(launcher.screen().visible);

    launcher.press(Key::Escape);
    launcher.press_command_hotkey(SYNC_HOTKEY);
    launcher.press(Key::Escape);
    assert!(!launcher.screen().visible);

    launcher.settle();
    assert_eq!(huds(&launcher), [] as [String; 0]);
    assert!(launcher.saved_settings().is_none());
}

#[test]
fn saving_with_a_field_empty_points_at_it() {
    let mut launcher = open_tracker();
    launcher.type_over("issues ");
    launcher.fill("token", FieldValue::text("hunter2"));
    launcher.fill("owner", FieldValue::text("  "));

    save(&mut launcher);

    assert_eq!(errors(&launcher), [None, Some("Needed to continue".into())]);
    assert_eq!(launcher.screen().list().form.as_ref().unwrap().focused, 1);
    assert!(launcher.saved_settings().is_none());

    launcher.fill("owner", FieldValue::text("me"));
    assert_eq!(errors(&launcher), [None, None]);
    save(&mut launcher);
    shows_found(&mut launcher);
}

#[test]
fn a_confirmation_comes_after_the_missing_settings() {
    let mut launcher = tracker();
    launcher.press_command_hotkey(WIPE_HOTKEY);
    assert!(launcher.screen().confirmation.is_none());

    fill_in(&mut launcher);
    assert!(launcher.screen().visible && launcher.screen().confirmation.is_some());
    launcher.press(Key::Enter);

    wait_until(&mut launcher, |l| !huds(l).is_empty());
    assert_eq!(huds(&launcher), ["Wiped"]);
}

#[test]
fn a_setting_with_a_default_is_never_asked_for() {
    let (mut launcher, _) = tracker_with(manifest());
    launcher.passwords(&[("tracker", "token", "hunter2")]);
    launcher.settings_file(r#"{ "plugins": { "tracker": { "owner": "me", "host": "" } } }"#);
    launcher.hotkey();

    launcher.type_over("issues ");

    wait_until(&mut launcher, |l| l.titles() == ["me@ with 7 characters"]);
}

fn required(id: &str, kind: SettingKind) -> SettingSpec {
    serde_json::from_value(serde_json::json!({ "id": id, "title": id, "kind": { "type": "text" }, "required": true }))
        .map(|spec| SettingSpec { kind, ..spec })
        .unwrap()
}

#[test]
fn a_number_and_a_dropdown_are_asked_for_until_chosen_and_a_checkbox_never() {
    let option = |value: &str| ilao_core::protocol::DropdownOption { value: value.into(), title: value.into() };
    let mut manifest = manifest();
    manifest.settings = vec![
        required("port", SettingKind::Number { min: Some(1.0), max: None }),
        required("level", SettingKind::Dropdown { options: vec![option("low"), option("high")] }),
        required("loud", SettingKind::Checkbox { label: None }),
    ];
    let (mut launcher, _) = tracker_with(manifest);
    launcher.hotkey();
    launcher.type_over("issues ");
    assert_eq!(asked(&launcher), ["port", "level"]);
    assert_eq!(fields(&launcher)[0].value, FieldValue::text(""));

    for (typed, error) in [("", "Needed to continue"), ("many", "Enter a number"), ("0", "Should be at least 1")] {
        launcher.fill("port", FieldValue::text(typed));
        save(&mut launcher);
        assert_eq!(errors(&launcher), [Some(error.into()), None]);
    }
    launcher.fill("port", FieldValue::text("1"));
    save(&mut launcher);

    assert_eq!(title(&launcher), "My Issues");
    launcher.press(Key::Escape);
    launcher.type_over("issues ");
    assert_eq!(title(&launcher), "My Issues");
}

#[test]
fn a_half_typed_password_is_forgotten_but_the_rest_is_kept_while_hidden() {
    let mut launcher = open_tracker();
    launcher.type_over("issues ");
    launcher.fill("token", FieldValue::text("hunt"));
    launcher.fill("owner", FieldValue::text("me"));

    launcher.lose_focus();
    launcher.hotkey();
    assert_eq!(fields(&launcher)[1].value, FieldValue::text("me"));
    save(&mut launcher);

    assert_eq!(errors(&launcher), [Some("Needed to continue".into()), None]);
}

#[test]
fn a_plugin_reloaded_while_it_asks_still_goes_on() {
    let (mut launcher, deliver) = tracker_with(manifest());
    launcher.hotkey();
    launcher.type_over("issues ");

    let plugin = TypeScriptPlugin::new(manifest(), TRACKER.into(), deliver);
    launcher.reload(Reload::Loaded(Box::new(plugin)));

    fill_in(&mut launcher);
    shows_found(&mut launcher);
}

fn turn_on_loud(launcher: &mut Harness) {
    launcher.open_settings_from_tray();
    while launcher.titles().last().map(String::as_str) != Some("loud") {
        launcher.press(Key::Down);
    }
    launcher.press(Key::Tab);
    for _ in launcher.titles() {
        launcher.press(Key::Down);
    }
    launcher.press(Key::Space);
}

#[test]
fn changing_another_setting_doesnt_choose_a_required_number() {
    let mut manifest = manifest();
    manifest.settings = vec![
        required("port", SettingKind::Number { min: Some(1.0), max: None }),
        SettingSpec { required: false, ..required("loud", SettingKind::Checkbox { label: None }) },
    ];
    let (mut launcher, _) = tracker_with(manifest);
    turn_on_loud(&mut launcher);
    assert_eq!(
        launcher.saved_settings().unwrap().plugins["tracker"],
        [("loud".into(), SettingValue::Checked(true))].into()
    );

    launcher.press_command_hotkey(ISSUES_HOTKEY);

    assert_eq!(asked(&launcher), ["port"]);
}

#[test]
fn another_commands_hotkey_replaces_the_form() {
    let mut launcher = tracker();
    launcher.press_command_hotkey(ISSUES_HOTKEY);
    launcher.press_command_hotkey(WIPE_HOTKEY);

    fill_in(&mut launcher);

    assert!(launcher.screen().confirmation.is_some());
    launcher.press(Key::Escape);
    launcher.hotkey();
    assert_eq!(title(&launcher), "Root Search");
}

#[test]
fn a_replaced_form_still_hides_the_launcher_it_was_shown_by() {
    let mut launcher = tracker();
    launcher.press_command_hotkey(SYNC_HOTKEY);
    launcher.press_command_hotkey(WIPE_HOTKEY);
    assert_eq!(asked(&launcher), ["Token", "Owner"]);

    launcher.press(Key::Escape);

    assert!(!launcher.screen().visible);
}

#[test]
fn a_setting_set_in_the_settings_file_while_asking_isnt_asked_for_any_more() {
    let mut launcher = open_tracker();
    run_titled(&mut launcher, "my issues", "My Issues");

    launcher.settings_file(r#"{ "plugins": { "tracker": { "owner": "me" } } }"#);
    assert_eq!(asked(&launcher), ["Token"]);

    launcher.fill("token", FieldValue::text("hunter2"));
    save(&mut launcher);
    shows_found(&mut launcher);
}

#[test]
fn the_form_closes_when_nothing_is_missing_any_more() {
    let mut launcher = tracker();
    launcher.passwords(&[("tracker", "token", "hunter2")]);
    launcher.hotkey();
    run_titled(&mut launcher, "my issues", "My Issues");
    assert_eq!(asked(&launcher), ["Owner"]);

    launcher.settings_file(r#"{ "plugins": { "tracker": { "owner": "me" } } }"#);

    assert_eq!((title(&launcher).as_str(), launcher.screen().list().query.as_str()), ("Root Search", "my issues"));
}

#[test]
fn the_form_closes_when_its_command_is_turned_off() {
    for off in ["tracker/sync", "tracker"] {
        let mut launcher = open_tracker();
        run_titled(&mut launcher, "sync", "Sync Issues");

        launcher.settings_file(&format!(r#"{{ "disabled": ["{off}"] }}"#));

        assert_eq!(title(&launcher), "Root Search");
    }
}

#[test]
fn changing_another_setting_doesnt_choose_a_number_that_doesnt_fit() {
    let mut manifest = manifest();
    manifest.settings = vec![
        required("port", SettingKind::Number { min: Some(1.0), max: None }),
        SettingSpec { required: false, ..required("loud", SettingKind::Checkbox { label: None }) },
    ];
    let (mut launcher, _) = tracker_with(manifest);
    launcher.settings_file(&format!(r#"{{ {HOTKEYS}, "plugins": {{ "tracker": {{ "port": 0 }} }} }}"#));
    turn_on_loud(&mut launcher);

    launcher.press_command_hotkey(ISSUES_HOTKEY);

    assert_eq!(asked(&launcher), ["port"]);
}

#[test]
fn esc_from_the_command_selects_the_row_it_was_opened_from() {
    let (mut launcher, _) = tracker_with(Manifest { root_search: true, ..manifest() });
    launcher.hotkey();
    run_titled(&mut launcher, "issues", "Find Issue");
    fill_in(&mut launcher);
    wait_until(&mut launcher, |l| l.titles() == [FOUND]);

    launcher.press(Key::Escape);
    launcher.settle();

    let at = launcher.titles().iter().position(|t| t == "Find Issue");
    assert!(at > Some(0));
    assert_eq!(launcher.screen().list().selected, at);
}
