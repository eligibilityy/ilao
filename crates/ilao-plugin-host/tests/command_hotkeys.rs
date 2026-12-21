use std::time::Duration;

mod common;

use common::{launcher_with_builtins, run, wait_until};
use ilao_core::{
    Accessory, AppFolder, ControlKind, Effect, HotkeyRecording, Key, RecordingVerdict, Shortcut, View,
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
    launcher.press(Key::Down);
    let row = launcher.screen().list().selected.expect("a focused row");
    assert_eq!(row, 1);
    assert_eq!(launcher.screen().list().results[row].title, "Clipboard History");
}

fn hotkey_control(launcher: &Harness) -> ilao_core::Control {
    let settings = launcher.screen().list().settings.clone().expect("Settings");
    let row = launcher.screen().list().selected.expect("a focused row");
    settings.controls[row].iter().find(|c| matches!(c.kind, ControlKind::Hotkey { .. })).cloned().expect("a Hotkey")
}

fn hotkey_form_for_clipboard(launcher: &mut Harness) {
    clipboard_command_in_settings(launcher);
    launcher.press(Key::Right);
    launcher.press(Key::Enter);
    let form = launcher.screen().list().form.clone().expect("the Hotkey being recorded");
    assert_eq!(form.fields[0].kind, FieldKind::Hotkey);
}

fn record(launcher: &mut Harness, field: &str, chord: &str) {
    if !launcher.screen().list().settings.clone().expect("Settings").editing {
        launcher.press(Key::Enter);
    }
    launcher.fill(field, FieldValue::text(chord));
}

fn said(verdict: Option<RecordingVerdict>) -> Option<String> {
    match verdict? {
        RecordingVerdict::Refused { problem } => Some(problem),
        RecordingVerdict::Clash { command, .. } => Some(format!("Already the Hotkey for {command}")),
        RecordingVerdict::Saved { warning, .. } => warning,
    }
}

fn field_error(launcher: &Harness) -> Option<String> {
    let settings = launcher.screen().list().settings.clone().expect("Settings");
    match settings.recording {
        Some(recording) => said(recording.verdict),
        None => {
            let row = launcher.screen().list().selected.expect("a focused row");
            settings.controls[row][settings.control].error.clone()
        }
    }
}

const CLIPBOARD_HOTKEY: &str = "command/clipboard-history/clipboard-history/hotkey";

#[test]
fn a_hotkey_set_in_settings_is_registered_and_saved_once_windows_gives_it() {
    let mut launcher = launcher_with_hotkeys(&[]);
    hotkey_form_for_clipboard(&mut launcher);

    record(&mut launcher, CLIPBOARD_HOTKEY, "Ctrl+Alt+V");
    assert_eq!(asked_for(&launcher), ["Ctrl+Alt+V"]);
    assert_eq!(saved_hotkey(&launcher, CLIPBOARD), None, "not until Windows gives it");

    launcher.command_hotkey_registered("Ctrl+Alt+V");

    assert_eq!(saved_hotkey(&launcher, CLIPBOARD).as_deref(), Some("Ctrl+Alt+V"));
    assert_eq!(hotkey_control(&launcher).kind, ControlKind::Hotkey { value: Some("Ctrl+Alt+V".into()), dimmed: false });
}

#[test]
fn a_hotkey_another_app_holds_is_refused_with_a_message() {
    let mut launcher = launcher_with_hotkeys(&[]);
    hotkey_form_for_clipboard(&mut launcher);
    record(&mut launcher, CLIPBOARD_HOTKEY, "Ctrl+Alt+V");

    launcher.command_hotkey_unavailable("Ctrl+Alt+V");

    assert_eq!(
        field_error(&launcher).as_deref(),
        Some("Another app uses Ctrl+Alt+V. Try another Hotkey"),
        "told while recording"
    );
    assert_eq!(launcher.screen().toast, None);
    assert_eq!(saved_hotkey(&launcher, CLIPBOARD), None);
}

#[test]
fn a_hotkey_ilao_already_uses_is_refused_naming_who_has_it() {
    let mut launcher = launcher_with_hotkeys(&[("clipboard-history/pause-clipboard-history", "Ctrl+Alt+P")]);
    launcher.command_hotkey_registered("Ctrl+Alt+P");
    hotkey_form_for_clipboard(&mut launcher);

    record(&mut launcher, CLIPBOARD_HOTKEY, "Alt+Space");
    assert_eq!(field_error(&launcher).as_deref(), Some("Already ilao's Hotkey"));

    record(&mut launcher, CLIPBOARD_HOTKEY, "ctrl+alt+p");
    assert_eq!(field_error(&launcher).as_deref(), Some("Already the Hotkey for Pause Clipboard History"));
    assert_eq!(asked_for(&launcher), ["Ctrl+Alt+P"], "only the one from the settings file");
}

#[test]
fn hotkeys_in_the_settings_file_are_registered_and_a_taken_one_is_told() {
    let mut launcher = launcher_with_hotkeys(&[(CLIPBOARD, "Ctrl+Alt+V"), ("ilao/quit", "Ctrl+Alt+Q")]);
    assert_eq!(asked_for(&launcher), ["Ctrl+Alt+Q", "Ctrl+Alt+V"]);

    launcher.command_hotkey_unavailable("Ctrl+Alt+Q");

    assert!(launcher.effects().contains(&Effect::Notify {
        title: "ilao can't use Ctrl+Alt+Q".into(),
        message: "Another app is using it, so Quit ilao has no Hotkey.".into(),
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
    let mut launcher = launcher_with_hotkeys(&[("ilao/open-plugins-folder", "Ctrl+Alt+O")]);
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

    launcher.press(Key::Space);

    assert_eq!(let_go_of(&launcher), ["Ctrl+Alt+V"]);
    assert_eq!(saved_hotkey(&launcher, CLIPBOARD).as_deref(), Some("Ctrl+Alt+V"));
    assert_eq!(hotkey_control(&launcher).kind, ControlKind::Hotkey { value: Some("Ctrl+Alt+V".into()), dimmed: true });
    launcher.press_command_hotkey("Ctrl+Alt+V");
    assert_eq!(view_title(&launcher), "Settings", "nothing happens: Settings' own Clipboard History page stays");

    launcher.press(Key::Space);
    assert_eq!(asked_for(&launcher), ["Ctrl+Alt+V", "Ctrl+Alt+V"]);
}

#[test]
fn a_commands_hotkey_can_be_removed() {
    let mut launcher = launcher_with_hotkeys(&[(CLIPBOARD, "Ctrl+Alt+V")]);
    launcher.command_hotkey_registered("Ctrl+Alt+V");
    clipboard_command_in_settings(&mut launcher);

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
    launcher.press(Key::Tab);

    record(&mut launcher, "hotkey", "Ctrl+Alt+V");

    assert_eq!(field_error(&launcher).as_deref(), Some("Already the Hotkey for Clipboard History"));
}

#[test]
fn a_hotkey_set_for_a_command_that_is_off_is_saved_without_asking_windows() {
    let mut launcher = launcher_with_hotkeys(&[]);
    clipboard_command_in_settings(&mut launcher);
    launcher.press(Key::Space);
    launcher.press(Key::Left);

    record(&mut launcher, CLIPBOARD_HOTKEY, "Ctrl+Alt+V");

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
        "ilao can't use Ctrl+Alt+V".to_string(),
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
fn a_command_given_ilaos_own_hotkey_in_the_settings_file_is_told() {
    let launcher = launcher_with_hotkeys(&[(CLIPBOARD, "Alt+Space")]);

    assert_eq!(asked_for(&launcher), Vec::<String>::new());
    assert_eq!(
        notifications(&launcher),
        [(
            "ilao can't use Alt+Space".to_string(),
            "It's already ilao's Hotkey, so Clipboard History has no Hotkey.".to_string()
        )]
    );
}

#[test]
fn settings_shows_a_hotkey_lost_to_a_clash_dimmed_and_says_who_has_it() {
    let pause = "clipboard-history/pause-clipboard-history";
    let mut launcher = launcher_with_hotkeys(&[(CLIPBOARD, "Ctrl+Alt+V"), (pause, "Ctrl+Alt+V")]);
    run(&mut launcher, "Open Settings");
    launcher.type_over("Pause Clipboard History");
    launcher.press(Key::Enter);

    let hotkey = hotkey_control(&launcher);
    assert_eq!(hotkey.kind, ControlKind::Hotkey { value: Some("Ctrl+Alt+V".into()), dimmed: true });
    assert_eq!(hotkey.error.as_deref(), Some("Already the Hotkey for Clipboard History"));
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

#[test]
fn ilaos_own_hotkey_pressed_while_recording_is_recorded_instead_of_hiding_ilao() {
    let mut launcher = launcher_with_hotkeys(&[]);
    hotkey_form_for_clipboard(&mut launcher);

    launcher.hotkey();

    assert!(launcher.screen().visible);
    assert_eq!(field_error(&launcher).as_deref(), Some("Already ilao's Hotkey"));

    launcher.press(Key::Escape);
    launcher.hotkey();
    assert!(!launcher.screen().visible, "it works again once the recording is over");
}

#[test]
fn a_commands_hotkey_pressed_while_recording_is_recorded_instead_of_running_it() {
    let mut launcher = launcher_with_hotkeys(&[(CLIPBOARD, "Ctrl+Alt+V")]);
    launcher.command_hotkey_registered("Ctrl+Alt+V");
    run(&mut launcher, "Open Settings");
    launcher.press(Key::Tab);
    launcher.press(Key::Enter);

    launcher.press_command_hotkey("Ctrl+Alt+V");

    assert_eq!(view_title(&launcher), "Settings");
    assert_eq!(field_error(&launcher).as_deref(), Some("Already the Hotkey for Clipboard History"));

    launcher.press(Key::Escape);
    launcher.press_command_hotkey("Ctrl+Alt+V");
    assert_eq!(view_title(&launcher), "Clipboard History", "it works again once the recording is over");
}

#[test]
fn pressing_the_hotkey_a_command_already_has_keeps_it() {
    let mut launcher = launcher_with_hotkeys(&[(CLIPBOARD, "Ctrl+Alt+V")]);
    launcher.command_hotkey_registered("Ctrl+Alt+V");
    hotkey_form_for_clipboard(&mut launcher);

    launcher.press_command_hotkey("Ctrl+Alt+V");

    assert_eq!(field_error(&launcher), None);
    assert_eq!(hotkey_control(&launcher).kind, ControlKind::Hotkey { value: Some("Ctrl+Alt+V".into()), dimmed: false });
    assert_eq!(let_go_of(&launcher), [] as [&str; 0]);
}

#[test]
fn hotkeys_work_as_usual_while_editing_a_keyword_and_after_cancelling_a_recording() {
    let mut launcher = launcher_with_hotkeys(&[]);
    clipboard_command_in_settings(&mut launcher);
    launcher.press(Key::Enter);
    launcher.hotkey();
    assert!(!launcher.screen().visible, "a Keyword isn't a recording");

    let mut launcher = launcher_with_hotkeys(&[]);
    hotkey_form_for_clipboard(&mut launcher);
    launcher.press(Key::Escape);
    launcher.hotkey();
    assert!(!launcher.screen().visible);
}

#[test]
fn a_recording_left_by_clicking_another_app_doesnt_keep_ilao_from_opening() {
    let mut launcher = launcher_with_hotkeys(&[]);
    hotkey_form_for_clipboard(&mut launcher);
    launcher.lose_focus();

    launcher.hotkey();

    assert!(launcher.screen().visible);
    assert_eq!(field_error(&launcher), None);
}

fn panel_on(launcher: &mut Harness, query: &str) -> Vec<String> {
    if !launcher.screen().visible {
        launcher.hotkey();
    }
    launcher.type_over(query);
    launcher.press_shortcut(Shortcut::ctrl("K"));
    launcher.screen().action_panel.expect("an Action Panel").actions.into_iter().map(|a| a.title).collect()
}

fn choose(launcher: &mut Harness, action: &str) {
    launcher.type_text(action);
    launcher.press(Key::Enter);
}

fn recording(launcher: &Harness) -> Option<HotkeyRecording> {
    launcher.screen().action_panel.and_then(|p| p.recording)
}

fn recording_for_clipboard(hotkeys: &[(&str, &str)]) -> Harness {
    let mut launcher = launcher_with_hotkeys(hotkeys);
    for (_, hotkey) in hotkeys {
        launcher.command_hotkey_registered(hotkey);
    }
    panel_on(&mut launcher, "Clipboard History");
    choose(&mut launcher, "Record Hotkey");
    launcher
}

fn keys_on_first_row(launcher: &mut Harness) -> Vec<Accessory> {
    launcher.settle();
    launcher.screen().root_search().results[0].accessories.clone()
}

#[test]
fn only_commands_offer_set_hotkey_and_only_ones_with_a_hotkey_offer_to_remove_it() {
    let mut launcher = launcher_with_hotkeys(&[(CLIPBOARD, "Ctrl+Alt+V")]);

    let offered = panel_on(&mut launcher, "Clipboard History");
    assert!(offered.contains(&"Record Hotkey".into()) && offered.contains(&"Remove Hotkey".into()));

    let offered = panel_on(&mut launcher, "Quit ilao");
    assert!(offered.contains(&"Record Hotkey".into()) && !offered.contains(&"Remove Hotkey".into()));

    let offered = panel_on(&mut launcher, "Discord");
    assert!(!offered.contains(&"Record Hotkey".into()), "an App");
}

#[test]
fn a_hotkey_recorded_in_the_action_panel_is_saved_once_windows_gives_it() {
    let mut launcher = recording_for_clipboard(&[]);
    assert_eq!(recording(&launcher), Some(HotkeyRecording { hotkey: None, verdict: None }));

    launcher.fill("hotkey", FieldValue::text("Ctrl+Alt+F5"));
    assert_eq!(asked_for(&launcher), ["Ctrl+Alt+F5"]);
    assert_eq!(saved_hotkey(&launcher, CLIPBOARD), None, "not until Windows gives it");

    launcher.command_hotkey_registered("Ctrl+Alt+F5");

    assert_eq!(saved_hotkey(&launcher, CLIPBOARD).as_deref(), Some("Ctrl+Alt+F5"));
    assert_eq!(launcher.screen().action_panel, None);
    assert_eq!(launcher.screen().toast.expect("a Toast").title, "Hotkey set");
    let keys = ["Ctrl", "Alt", "F5"].map(String::from).to_vec();
    assert_eq!(keys_on_first_row(&mut launcher), [Accessory::Keys { keys }]);
}

#[test]
fn a_hotkey_already_used_is_refused_in_the_action_panel() {
    let mut launcher = recording_for_clipboard(&[("ilao/quit", "Ctrl+Alt+Q")]);

    launcher.fill("hotkey", FieldValue::text("Ctrl+Alt+Q"));
    let error = said(recording(&launcher).expect("still recording").verdict);
    assert_eq!(error.as_deref(), Some("Already the Hotkey for Quit ilao"));

    launcher.press_command_hotkey("Ctrl+Alt+Q");
    assert!(!launcher.effects().contains(&Effect::Quit), "a Hotkey pressed while recording is recorded");

    launcher.hotkey();
    let error = said(recording(&launcher).expect("still recording").verdict);
    assert_eq!(error.as_deref(), Some("Already ilao's Hotkey"));
    assert_eq!(saved_hotkey(&launcher, CLIPBOARD), None);
}

#[test]
fn a_hotkey_another_app_holds_is_refused_in_the_action_panel() {
    let mut launcher = recording_for_clipboard(&[]);

    launcher.fill("hotkey", FieldValue::text("Ctrl+Alt+V"));
    launcher.command_hotkey_unavailable("Ctrl+Alt+V");
    let error = said(recording(&launcher).expect("still recording").verdict);
    assert_eq!(error.as_deref(), Some("Another app uses Ctrl+Alt+V. Try another Hotkey"));
    assert_eq!(launcher.screen().toast, None);

    launcher.fill("hotkey", FieldValue::text("Ctrl+Alt+B"));
    launcher.command_hotkey_registered("Ctrl+Alt+B");
    assert_eq!(saved_hotkey(&launcher, CLIPBOARD).as_deref(), Some("Ctrl+Alt+B"));
}

#[test]
fn esc_goes_from_the_recorder_to_the_actions_then_closes_the_panel() {
    let mut launcher = recording_for_clipboard(&[(CLIPBOARD, "Ctrl+Alt+V")]);
    let shown = recording(&launcher).expect("recording");
    assert_eq!(shown.hotkey.as_deref(), Some("Ctrl+Alt+V"));

    launcher.press(Key::Escape);
    assert_eq!(recording(&launcher), None);
    let panel = launcher.screen().action_panel.expect("the Actions");
    assert_eq!(panel.actions[panel.selected.unwrap()].title, "Record Hotkey");

    launcher.press(Key::Escape);
    assert_eq!(launcher.screen().action_panel, None);
    assert!(launcher.screen().visible);
}

#[test]
fn remove_hotkey_lets_it_go_and_clears_the_row() {
    let mut launcher = launcher_with_hotkeys(&[(CLIPBOARD, "Ctrl+Alt+V")]);
    launcher.command_hotkey_registered("Ctrl+Alt+V");
    panel_on(&mut launcher, "Clipboard History");
    assert_eq!(keys_on_first_row(&mut launcher).len(), 1);

    choose(&mut launcher, "Remove Hotkey");

    assert_eq!(let_go_of(&launcher), ["Ctrl+Alt+V"]);
    assert_eq!(saved_hotkey(&launcher, CLIPBOARD), None);
    assert_eq!(keys_on_first_row(&mut launcher), []);
    assert_eq!(launcher.screen().root_search().query, "Clipboard History");
}

#[test]
fn backspace_in_the_action_panels_recorder_removes_the_hotkey() {
    let mut launcher = recording_for_clipboard(&[(CLIPBOARD, "Ctrl+Alt+V")]);

    launcher.fill("hotkey", FieldValue::text(""));

    assert_eq!(let_go_of(&launcher), ["Ctrl+Alt+V"]);
    assert_eq!(saved_hotkey(&launcher, CLIPBOARD), None);
    assert_eq!(launcher.screen().action_panel, None);
}

#[test]
fn a_hotkey_another_command_has_can_be_taken_for_this_one() {
    let pause = "clipboard-history/pause-clipboard-history";
    let mut launcher = launcher_with_hotkeys(&[(pause, "Ctrl+Alt+P")]);
    launcher.command_hotkey_registered("Ctrl+Alt+P");
    hotkey_form_for_clipboard(&mut launcher);

    record(&mut launcher, CLIPBOARD_HOTKEY, "Ctrl+Alt+P");
    let clash = launcher.screen().list().settings.clone().and_then(|s| s.recording).and_then(|r| r.verdict);
    let expected = RecordingVerdict::Clash {
        hotkey: "Ctrl+Alt+P".into(),
        command: "Pause Clipboard History".into(),
        plugin: "Clipboard History".into(),
    };
    assert_eq!(clash, Some(expected));
    assert_eq!(saved_hotkey(&launcher, CLIPBOARD), None, "not before it's taken");

    launcher.press(Key::Enter);

    assert_eq!(saved_hotkey(&launcher, CLIPBOARD).as_deref(), Some("Ctrl+Alt+P"));
    assert_eq!(saved_hotkey(&launcher, pause), None);
    let shown = launcher.screen().list().settings.clone().and_then(|s| s.recording).and_then(|r| r.verdict);
    assert!(
        matches!(shown, Some(RecordingVerdict::Saved { taken_from: Some(t), .. }) if t == "Pause Clipboard History")
    );
}

#[test]
fn ilaos_own_hotkey_cant_be_taken() {
    let mut launcher = recording_for_clipboard(&[]);

    launcher.hotkey();
    launcher.press(Key::Enter);

    let error = said(recording(&launcher).expect("still recording").verdict);
    assert_eq!(error.as_deref(), Some("Already ilao's Hotkey"));
    assert_eq!(saved_hotkey(&launcher, CLIPBOARD), None);
}

#[test]
fn a_risky_hotkey_is_saved_and_its_warning_shown_for_a_moment() {
    let mut launcher = recording_for_clipboard(&[]);

    launcher.fill("hotkey", FieldValue::text("Ctrl+Shift+K"));
    launcher.command_hotkey_registered("Ctrl+Shift+K");

    assert_eq!(saved_hotkey(&launcher, CLIPBOARD).as_deref(), Some("Ctrl+Shift+K"));
    let warning = said(recording(&launcher).expect("still showing").verdict).unwrap_or_default();
    assert!(warning.contains("Some apps use Ctrl+Shift+K"), "{warning}");

    launcher.advance(Duration::from_secs(3));

    assert_eq!(launcher.screen().action_panel, None);
    assert_eq!(launcher.screen().toast.expect("a Toast").title, "Hotkey set");
}

#[test]
fn a_chord_windows_or_every_app_needs_is_refused_while_recording() {
    let mut launcher = recording_for_clipboard(&[]);
    for (chord, problem) in
        [("Ctrl+C", "Ctrl+C is Copy in most apps. Try another Hotkey"), ("Alt+Tab", "Windows uses Alt+Tab")]
    {
        launcher.fill("hotkey", FieldValue::text(chord));
        let said = said(recording(&launcher).expect("still recording").verdict).unwrap_or_default();
        assert!(said.contains(problem), "{chord}: {said}");
    }
    assert!(asked_for(&launcher).is_empty());
}
