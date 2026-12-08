mod common;

use common::{launcher_with_builtins, run, wait_until};
use spotlight_core::{
    Accessory, AppFolder, Effect, Key, MetadataEntry, Shortcut, Target, View,
    protocol::{FieldKind, FieldValue},
    testing::Harness,
};

const CLIPBOARD: &str = "clipboard-history/clipboard-history";

fn view_title(launcher: &Harness) -> String {
    match launcher.screen().view {
        View::Command(view) => view.title,
        View::RootSearch(_) => "Root Search".into(),
    }
}

fn launcher_with_hotkeys(hotkeys: &[(&str, &str)]) -> Harness {
    let mut launcher = launcher_with_builtins();
    let hotkeys: Vec<String> = hotkeys.iter().map(|(command, hotkey)| format!(r#""{command}": "{hotkey}""#)).collect();
    launcher.settings_file(&format!(r#"{{ "hotkeys": {{ {} }} }}"#, hotkeys.join(", ")));
    launcher.hotkey_registered("Alt+Space");
    launcher
}

fn asked_for(launcher: &Harness) -> Vec<String> {
    let asked = launcher.effects().iter().filter_map(|e| match e {
        Effect::RegisterCommandHotkey { hotkey } => Some(hotkey.clone()),
        _ => None,
    });
    asked.collect()
}

fn let_go_of(launcher: &Harness) -> Vec<String> {
    let released = launcher.effects().iter().filter_map(|e| match e {
        Effect::UnregisterCommandHotkey { hotkey } => Some(hotkey.clone()),
        _ => None,
    });
    released.collect()
}

fn saved_hotkey(launcher: &Harness, command: &str) -> Option<String> {
    launcher.saved_settings().and_then(|s| s.hotkeys.get(command).cloned())
}

fn clipboard_command_in_settings(launcher: &mut Harness) {
    run(launcher, "Open Settings");
    launcher.type_over("Clipboard History");
    launcher.press(Key::Enter);
    assert_eq!(view_title(launcher), "Clipboard History");
    launcher.click(Target::Result(2));
    assert_eq!(launcher.screen().list().results[2].title, "Clipboard History");
}

fn hotkey_form_for_clipboard(launcher: &mut Harness) {
    clipboard_command_in_settings(launcher);
    launcher.press_shortcut(Shortcut::ctrl("Enter"));
    assert_eq!(view_title(launcher), "Hotkey for Clipboard History");
    let form = launcher.screen().list().form.clone().expect("a Form");
    assert_eq!(form.fields[0].kind, FieldKind::Hotkey);
}

fn field_error(launcher: &Harness) -> Option<String> {
    launcher.screen().list().form.clone().expect("a Form").fields[0].error.clone()
}

#[test]
fn a_hotkey_set_in_settings_is_registered_and_saved_once_windows_gives_it() {
    let mut launcher = launcher_with_hotkeys(&[]);
    hotkey_form_for_clipboard(&mut launcher);

    launcher.fill("hotkey", FieldValue::text("Ctrl+Alt+V"));
    launcher.press_shortcut(Shortcut::ctrl("Enter"));
    assert_eq!(asked_for(&launcher), ["Ctrl+Alt+V"]);
    assert_eq!(saved_hotkey(&launcher, CLIPBOARD), None, "not until Windows gives it");

    launcher.command_hotkey_registered("Ctrl+Alt+V");

    assert_eq!(saved_hotkey(&launcher, CLIPBOARD).as_deref(), Some("Ctrl+Alt+V"));
    let row = launcher.screen().list().results[2].clone();
    let keys = Accessory::Keys { keys: vec!["Ctrl".into(), "Alt".into(), "V".into()] };
    assert!(row.accessories.contains(&keys), "{:?}", row.accessories);
}

#[test]
fn a_hotkey_another_app_holds_is_refused_with_a_message() {
    let mut launcher = launcher_with_hotkeys(&[]);
    hotkey_form_for_clipboard(&mut launcher);
    launcher.fill("hotkey", FieldValue::text("Ctrl+Alt+V"));
    launcher.press_shortcut(Shortcut::ctrl("Enter"));

    launcher.command_hotkey_unavailable("Ctrl+Alt+V");

    let toast = launcher.screen().toast.expect("a message");
    assert_eq!(toast.title, "Ctrl+Alt+V is taken");
    assert_eq!(toast.message, "Another app uses it.");
    assert_eq!(saved_hotkey(&launcher, CLIPBOARD), None);
}

#[test]
fn a_hotkey_spotlight_already_uses_is_refused_naming_who_has_it() {
    let mut launcher = launcher_with_hotkeys(&[("clipboard-history/pause-clipboard-history", "Ctrl+Alt+P")]);
    launcher.command_hotkey_registered("Ctrl+Alt+P");
    hotkey_form_for_clipboard(&mut launcher);

    launcher.fill("hotkey", FieldValue::text("Alt+Space"));
    launcher.press_shortcut(Shortcut::ctrl("Enter"));
    assert_eq!(field_error(&launcher).as_deref(), Some("Already Spotlight's Hotkey"));

    launcher.fill("hotkey", FieldValue::text("ctrl+alt+p"));
    launcher.press_shortcut(Shortcut::ctrl("Enter"));
    assert_eq!(field_error(&launcher).as_deref(), Some("Already the Hotkey for Pause Clipboard History"));
    assert_eq!(asked_for(&launcher), ["Ctrl+Alt+P"], "only the one from the settings file");
}

#[test]
fn hotkeys_in_the_settings_file_are_registered_and_a_taken_one_is_told() {
    let mut launcher = launcher_with_hotkeys(&[(CLIPBOARD, "Ctrl+Alt+V"), ("spotlight/quit", "Ctrl+Alt+Q")]);
    assert_eq!(asked_for(&launcher), ["Ctrl+Alt+Q", "Ctrl+Alt+V"]);

    launcher.command_hotkey_unavailable("Ctrl+Alt+Q");

    assert!(launcher.effects().contains(&Effect::Notify {
        title: "Spotlight can't use Ctrl+Alt+Q".into(),
        message: "Another app is using it, so Quit Spotlight has no Hotkey.".into(),
    }));
}

#[test]
fn a_view_commands_hotkey_opens_the_launcher_on_its_view_and_hides_it_when_pressed_again() {
    let mut launcher = launcher_with_hotkeys(&[(CLIPBOARD, "Ctrl+Alt+V")]);
    launcher.command_hotkey_registered("Ctrl+Alt+V");

    launcher.press_command_hotkey("Ctrl+Alt+V");
    assert!(launcher.screen().visible);
    assert!(launcher.effects().contains(&Effect::Show));
    assert_eq!(view_title(&launcher), "Clipboard History");

    launcher.press_command_hotkey("Ctrl+Alt+V");
    assert!(!launcher.screen().visible);
}

#[test]
fn a_view_commands_hotkey_replaces_whatever_view_was_open() {
    let mut launcher = launcher_with_hotkeys(&[(CLIPBOARD, "Ctrl+Alt+V")]);
    launcher.command_hotkey_registered("Ctrl+Alt+V");
    launcher.hotkey();
    launcher.type_over("snip ");
    launcher.wait_for_answer();
    assert_eq!(view_title(&launcher), "Search Snippets");

    launcher.press_command_hotkey("Ctrl+Alt+V");
    assert_eq!(view_title(&launcher), "Clipboard History");
    assert!(launcher.screen().visible);

    launcher.press(Key::Escape);
    assert_eq!(view_title(&launcher), "Root Search");
    assert_eq!(launcher.screen().list().query, "");
}

#[test]
fn a_no_view_commands_hotkey_runs_it_without_showing_the_launcher() {
    let mut launcher = launcher_with_hotkeys(&[("spotlight/open-plugins-folder", "Ctrl+Alt+O")]);
    launcher.command_hotkey_registered("Ctrl+Alt+O");

    launcher.press_command_hotkey("Ctrl+Alt+O");

    assert!(launcher.effects().contains(&Effect::OpenFolder { folder: AppFolder::Plugins }));
    assert!(!launcher.effects().contains(&Effect::Show));
    assert!(!launcher.screen().visible);
}

#[test]
fn a_command_that_asks_first_shows_only_its_question_and_esc_hides_it() {
    let mut launcher = launcher_with_hotkeys(&[("system/shut-down", "Ctrl+Alt+End")]);
    launcher.command_hotkey_registered("Ctrl+Alt+End");

    launcher.press_command_hotkey("Ctrl+Alt+End");
    wait_until(&mut launcher, |l| l.screen().confirmation.is_some());
    assert!(launcher.screen().visible);
    assert_eq!(launcher.screen().confirmation.expect("a question").title, "Shut down your PC?");
    assert!(launcher.screen().only_confirmation);

    launcher.press(Key::Escape);
    assert!(!launcher.screen().visible);
    assert!(!launcher.effects().iter().any(|e| matches!(e, Effect::System { .. })));
}

#[test]
fn turning_a_command_off_lets_go_of_its_hotkey_but_keeps_it_for_later() {
    let mut launcher = launcher_with_hotkeys(&[(CLIPBOARD, "Ctrl+Alt+V")]);
    launcher.command_hotkey_registered("Ctrl+Alt+V");
    clipboard_command_in_settings(&mut launcher);

    launcher.press(Key::Enter);

    assert_eq!(let_go_of(&launcher), ["Ctrl+Alt+V"]);
    assert_eq!(saved_hotkey(&launcher, CLIPBOARD).as_deref(), Some("Ctrl+Alt+V"));
    let row = launcher.screen().list().results[2].clone();
    assert!(row.accessories.contains(&Accessory::Text { text: "Ctrl+Alt+V".into() }), "dimmed: {:?}", row.accessories);
    launcher.press_command_hotkey("Ctrl+Alt+V");
    assert_eq!(
        view_title(&launcher),
        "Clipboard History",
        "nothing happens: Settings' own Clipboard History page stays"
    );

    launcher.press(Key::Enter);
    assert_eq!(asked_for(&launcher), ["Ctrl+Alt+V", "Ctrl+Alt+V"]);
}

#[test]
fn a_commands_hotkey_can_be_removed() {
    let mut launcher = launcher_with_hotkeys(&[(CLIPBOARD, "Ctrl+Alt+V")]);
    launcher.command_hotkey_registered("Ctrl+Alt+V");
    clipboard_command_in_settings(&mut launcher);
    let detail = launcher.screen().list().detail.clone().expect("a detail pane");
    assert!(detail.metadata.contains(&MetadataEntry { label: "Hotkey".into(), text: "Ctrl+Alt+V".into() }));

    launcher.press_shortcut(Shortcut::ctrl("K"));
    launcher.type_text("Remove Hotkey");
    launcher.press(Key::Enter);

    assert_eq!(let_go_of(&launcher), ["Ctrl+Alt+V"]);
    assert_eq!(saved_hotkey(&launcher, CLIPBOARD), None);
}

#[test]
fn the_launchers_own_hotkey_cant_be_one_a_command_has() {
    let mut launcher = launcher_with_hotkeys(&[(CLIPBOARD, "Ctrl+Alt+V")]);
    launcher.command_hotkey_registered("Ctrl+Alt+V");
    run(&mut launcher, "Open Settings");
    launcher.type_over("Hotkey");
    launcher.press(Key::Enter);
    assert_eq!(view_title(&launcher), "Change Hotkey");

    launcher.fill("hotkey", FieldValue::text("Ctrl+Alt+V"));
    launcher.press_shortcut(Shortcut::ctrl("Enter"));

    assert_eq!(field_error(&launcher).as_deref(), Some("Already the Hotkey for Clipboard History"));
}

#[test]
fn a_hotkey_set_for_a_command_that_is_off_is_saved_without_asking_windows() {
    let mut launcher = launcher_with_hotkeys(&[]);
    clipboard_command_in_settings(&mut launcher);
    launcher.press(Key::Enter);
    launcher.press_shortcut(Shortcut::ctrl("Enter"));
    assert_eq!(view_title(&launcher), "Hotkey for Clipboard History");

    launcher.fill("hotkey", FieldValue::text("Ctrl+Alt+V"));
    launcher.press_shortcut(Shortcut::ctrl("Enter"));

    assert_eq!(saved_hotkey(&launcher, CLIPBOARD).as_deref(), Some("Ctrl+Alt+V"));
    assert_eq!(asked_for(&launcher), Vec::<String>::new());
}

fn notifications(launcher: &Harness) -> Vec<(String, String)> {
    let told = launcher.effects().iter().filter_map(|e| match e {
        Effect::Notify { title, message } => Some((title.clone(), message.clone())),
        _ => None,
    });
    told.collect()
}

#[test]
fn two_commands_given_one_hotkey_in_the_settings_file_are_told_once() {
    let pause = "clipboard-history/pause-clipboard-history";
    let mut launcher = launcher_with_hotkeys(&[(CLIPBOARD, "Ctrl+Alt+V"), (pause, "ctrl+alt+v")]);

    assert_eq!(asked_for(&launcher), ["Ctrl+Alt+V"]);
    let told = (
        "Spotlight can't use Ctrl+Alt+V".to_string(),
        "It's already the Hotkey for Clipboard History, so Pause Clipboard History has no Hotkey.".to_string(),
    );
    assert_eq!(notifications(&launcher), std::slice::from_ref(&told));

    launcher.settings_file(&format!(
        r#"{{ "keywords": {{ "{CLIPBOARD}": "cb" }}, "hotkeys": {{ "{CLIPBOARD}": "Ctrl+Alt+V", "{pause}": "Ctrl+Alt+V" }} }}"#
    ));
    assert_eq!(notifications(&launcher), std::slice::from_ref(&told), "not again for the same clash");

    launcher.settings_file(&format!(r#"{{ "hotkeys": {{ "{CLIPBOARD}": "Ctrl+Alt+V" }} }}"#));
    launcher.settings_file(&format!(r#"{{ "hotkeys": {{ "{CLIPBOARD}": "Ctrl+Alt+V", "{pause}": "Ctrl+Alt+V" }} }}"#));
    assert_eq!(notifications(&launcher), [told.clone(), told], "again once it comes back");
}

#[test]
fn a_command_given_spotlights_own_hotkey_in_the_settings_file_is_told() {
    let launcher = launcher_with_hotkeys(&[(CLIPBOARD, "Alt+Space")]);

    assert_eq!(asked_for(&launcher), Vec::<String>::new());
    assert_eq!(
        notifications(&launcher),
        [(
            "Spotlight can't use Alt+Space".to_string(),
            "It's already Spotlight's Hotkey, so Clipboard History has no Hotkey.".to_string()
        )]
    );
}

#[test]
fn settings_shows_a_hotkey_lost_to_a_clash_dimmed_and_says_who_has_it() {
    let pause = "clipboard-history/pause-clipboard-history";
    let mut launcher = launcher_with_hotkeys(&[(CLIPBOARD, "Ctrl+Alt+V"), (pause, "Ctrl+Alt+V")]);
    run(&mut launcher, "Open Settings");
    launcher.type_over("Pause Clipboard History");

    let row = launcher.screen().list().results[0].clone();
    assert_eq!(row.title, "Pause Clipboard History");
    assert!(row.accessories.contains(&Accessory::Text { text: "Ctrl+Alt+V".into() }), "dimmed: {:?}", row.accessories);
    let detail = launcher.screen().list().detail.clone().expect("a detail pane");
    let hotkey = detail.metadata.into_iter().find(|m| m.label == "Hotkey");
    assert_eq!(hotkey.map(|m| m.text), Some("Ctrl+Alt+V, already the Hotkey for Clipboard History".to_string()));
}

#[test]
fn a_question_asked_by_hotkey_with_the_launcher_open_shows_over_it() {
    let mut launcher = launcher_with_hotkeys(&[("system/shut-down", "Ctrl+Alt+End")]);
    launcher.command_hotkey_registered("Ctrl+Alt+End");
    launcher.hotkey();

    launcher.press_command_hotkey("Ctrl+Alt+End");
    wait_until(&mut launcher, |l| l.screen().confirmation.is_some());

    assert!(!launcher.screen().only_confirmation);
}
