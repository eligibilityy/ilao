mod common;

use common::{launcher, launcher_with_builtins, run};
use ilao_core::{
    Effect, Key, RecordingVerdict, SetupScreen, SetupStep, Shortcut, StartAtLogin, Target, protocol::FieldValue,
    testing::Harness, theme,
};

fn started() -> Harness {
    let mut launcher = launcher();
    launcher.themes_folder(&theme::SHIPPED);
    launcher.no_settings_file();
    launcher.hotkey_registered("Alt+Space");
    launcher.first_start();
    launcher
}

fn setup(launcher: &Harness) -> SetupScreen {
    launcher.screen().setup.expect("the setup")
}

fn step(launcher: &Harness) -> SetupStep {
    setup(launcher).step
}

fn at(step: SetupStep) -> Harness {
    let mut launcher = started();
    for _ in 0..10 {
        match setup(&launcher).step {
            now if now == step => return launcher,
            SetupStep::Find => launcher.type_text("calc"),
            SetupStep::Actions => launcher.press_shortcut(Shortcut::ctrl("K")),
            _ => launcher.press(Key::Enter),
        }
    }
    panic!("never reached {step:?}");
}

fn launched(launcher: &Harness) -> bool {
    launcher.effects().iter().any(|e| matches!(e, Effect::LaunchApp { .. }))
}

fn finished(launcher: &Harness) -> bool {
    launcher.screen().setup.is_none() && launcher.effects().contains(&Effect::SetupFinished)
}

fn login_asked(launcher: &Harness) -> Vec<bool> {
    let asked = launcher.effects().iter().filter_map(|e| match e {
        Effect::SetStartAtLogin { on } => Some(*on),
        _ => None,
    });
    asked.collect()
}

#[test]
fn the_first_start_shows_the_setup() {
    let launcher = started();

    assert!(launcher.screen().visible);
    assert!(launcher.effects().contains(&Effect::Show));
    let setup = setup(&launcher);
    assert_eq!((setup.step, setup.at, setup.steps), (SetupStep::Welcome, 0, 7));
}

#[test]
fn enter_goes_on_and_escape_goes_back_or_skips_from_the_first_page() {
    let mut launcher = started();
    launcher.press(Key::Enter);
    assert_eq!(step(&launcher), SetupStep::Hotkey);
    launcher.press(Key::Enter);
    assert_eq!(step(&launcher), SetupStep::Preferences);
    launcher.press(Key::Escape);
    launcher.press(Key::Escape);
    assert_eq!(step(&launcher), SetupStep::Welcome);

    launcher.press(Key::Escape);

    assert!(finished(&launcher));
    assert!(launcher.screen().visible, "on the launcher itself");
}

#[test]
fn the_hotkey_is_tried_without_hiding_ilao_and_every_press_counts() {
    let mut launcher = at(SetupStep::Hotkey);
    assert_eq!(setup(&launcher).hotkey.as_deref(), Some("Alt+Space"));
    assert_eq!(setup(&launcher).presses, 0);

    launcher.hotkey();
    assert!(launcher.screen().visible);
    assert_eq!((step(&launcher), setup(&launcher).presses), (SetupStep::Hotkey, 1));
    launcher.hotkey();
    assert_eq!(setup(&launcher).presses, 2);

    launcher.press(Key::Tab);
    launcher.fill("hotkey", FieldValue::text("Ctrl+Alt+Space"));
    launcher.hotkey_registered("Ctrl+Alt+Space");
    assert_eq!(setup(&launcher).presses, 0, "a new one is tried anew");
}

#[test]
fn the_hotkey_never_hides_ilao_during_the_setup_and_brings_it_to_the_front() {
    for now in [SetupStep::Welcome, SetupStep::Preferences, SetupStep::Open] {
        let mut launcher = at(now);
        let shown = |l: &Harness| l.effects().iter().filter(|e| **e == Effect::Show).count();
        let before = shown(&launcher);

        launcher.hotkey();

        assert!(launcher.screen().visible, "{now:?}");
        assert_eq!((step(&launcher), shown(&launcher)), (now, before + 1));
    }
}

#[test]
fn another_app_coming_forward_doesnt_hide_the_setup() {
    let mut launcher = started();

    launcher.lose_focus();

    assert!(launcher.screen().visible);
}

#[test]
fn the_hotkey_can_be_changed_and_is_saved_once_windows_gives_it() {
    let mut launcher = at(SetupStep::Hotkey);
    launcher.press(Key::Tab);
    assert!(setup(&launcher).recording.is_some());

    launcher.fill("hotkey", FieldValue::text("K"));
    let verdict = setup(&launcher).recording.and_then(|r| r.verdict);
    assert!(
        matches!(verdict, Some(RecordingVerdict::Refused { problem }) if problem.contains("needs Ctrl, Alt or Win"))
    );
    launcher.fill("hotkey", FieldValue::text("Ctrl+Alt+Space"));
    assert!(setup(&launcher).recording.is_some(), "until Windows answers");
    launcher.hotkey_registered("Ctrl+Alt+Space");

    assert!(setup(&launcher).recording.is_none());
    assert_eq!(setup(&launcher).hotkey.as_deref(), Some("Ctrl+Alt+Space"));
    assert_eq!(launcher.saved_settings().unwrap().hotkey.as_deref(), Some("Ctrl+Alt+Space"));
}

#[test]
fn a_recording_is_cancelled_by_escape_and_ended_by_the_hotkey_it_already_has() {
    let mut launcher = at(SetupStep::Hotkey);
    for end in [|l: &mut Harness| l.press(Key::Escape), |l: &mut Harness| l.hotkey()] {
        launcher.press(Key::Tab);
        end(&mut launcher);
        assert!(setup(&launcher).recording.is_none());
        assert_eq!(step(&launcher), SetupStep::Hotkey);
        assert!(launcher.screen().visible);
    }
}

#[test]
fn a_hotkey_another_app_holds_is_told() {
    let mut launcher = launcher();
    launcher.no_settings_file();
    launcher.hotkey_unavailable("Alt+Space");
    launcher.first_start();

    assert_eq!(setup(&launcher).hotkey, None);
    assert_eq!(setup(&launcher).wanted_hotkey, "Alt+Space");
}

#[test]
fn a_theme_is_chosen_with_the_arrows_or_a_click_and_worn_at_once() {
    let mut launcher = at(SetupStep::Preferences);
    let chosen = |l: &Harness| setup(l).themes.iter().find(|t| t.chosen).map(|t| t.title.clone());
    assert_eq!(chosen(&launcher).as_deref(), Some("Follow Windows"));
    assert_eq!(setup(&launcher).themes.iter().map(|t| t.preview.len()).collect::<Vec<_>>(), [2, 1, 1]);

    launcher.press(Key::Right);
    assert_eq!(chosen(&launcher).as_deref(), Some("Light"));
    assert_eq!(launcher.saved_settings().unwrap().theme.as_deref(), Some("light"));
    launcher.click(Target::Result(2));
    assert_eq!(chosen(&launcher).as_deref(), Some("Dark"));
    launcher.press(Key::Right);
    assert_eq!(chosen(&launcher).as_deref(), Some("Dark"));
}

#[test]
fn starting_at_login_is_offered_and_only_turned_on_by_going_on() {
    let mut launcher = started();
    launcher.start_at_login(StartAtLogin::Off);
    launcher.press(Key::Enter);
    launcher.press(Key::Enter);
    assert_eq!(setup(&launcher).start_at_login, Some(true));
    assert_eq!(login_asked(&launcher), [] as [bool; 0]);

    launcher.press(Key::Enter);

    assert_eq!(login_asked(&launcher), [true]);
}

#[test]
fn starting_at_login_stays_off_when_refused_or_when_the_setup_is_skipped() {
    let mut launcher = started();
    launcher.start_at_login(StartAtLogin::Off);
    launcher.press(Key::Enter);
    launcher.press(Key::Enter);
    launcher.press(Key::Space);
    assert_eq!(setup(&launcher).start_at_login, Some(false));
    launcher.press(Key::Enter);
    assert_eq!(login_asked(&launcher), [] as [bool; 0]);

    let mut launcher = started();
    launcher.start_at_login(StartAtLogin::Off);
    launcher.press(Key::Escape);
    assert_eq!(login_asked(&launcher), [] as [bool; 0]);
}

#[test]
fn starting_at_login_isnt_offered_in_a_development_build() {
    assert_eq!(setup(&at(SetupStep::Preferences)).start_at_login, None);
}

#[test]
fn the_practice_finds_a_real_app_and_enter_doesnt_open_it() {
    let mut launcher = at(SetupStep::Find);
    launcher.type_over("c");
    assert_eq!(step(&launcher), SetupStep::Find);
    launcher.press(Key::Enter);
    assert_eq!(step(&launcher), SetupStep::Find);

    launcher.type_over("calc");
    assert_eq!(step(&launcher), SetupStep::Open);
    assert_eq!(setup(&launcher).result.as_deref(), Some("Calculator"));
    launcher.type_over("");
    assert_eq!(step(&launcher), SetupStep::Find, "cleared again");
    launcher.type_over("calc");

    launcher.press(Key::Enter);

    assert_eq!(step(&launcher), SetupStep::Actions);
    assert!(!launched(&launcher));
    assert!(launcher.screen().visible);
}

#[test]
fn typing_something_that_finds_nothing_doesnt_go_on() {
    let mut launcher = at(SetupStep::Find);

    launcher.type_text("zzzzqq");

    assert_eq!(step(&launcher), SetupStep::Find);
}

#[test]
fn opening_the_action_panel_ends_the_practice_and_enter_finishes_without_running_anything() {
    let mut launcher = at(SetupStep::Open);
    launcher.press_shortcut(Shortcut::ctrl("K"));
    assert_eq!(launcher.screen().action_panel, None, "not yet");
    launcher.press(Key::Enter);

    launcher.press_shortcut(Shortcut::ctrl("K"));
    assert_eq!(step(&launcher), SetupStep::Done);
    assert!(launcher.screen().action_panel.is_some());
    launcher.press(Key::Enter);

    assert!(finished(&launcher));
    assert!(!launched(&launcher));
    assert_eq!(launcher.screen().action_panel, None);
    assert_eq!(launcher.screen().list().query, "");
    launcher.type_text("calc");
    launcher.press(Key::Enter);
    assert!(launched(&launcher), "the launcher works as usual now");
}

#[test]
fn nothing_runs_by_mouse_during_the_practice_either() {
    let mut launcher = at(SetupStep::Open);

    launcher.double_click(Target::Result(0));

    assert_eq!(step(&launcher), SetupStep::Actions);
    launcher.click(Target::PrimaryAction);
    launcher.press_shortcut(Shortcut::ctrl("Enter"));
    assert_eq!(step(&launcher), SetupStep::Actions);
    assert!(!launched(&launcher));
}

#[test]
fn escape_skips_the_rest_of_the_practice() {
    let mut launcher = at(SetupStep::Find);

    launcher.press(Key::Escape);

    assert!(finished(&launcher));
}

#[test]
fn settings_from_the_tray_end_the_setup() {
    let mut launcher = started();

    launcher.open_settings_from_tray();

    assert!(finished(&launcher));
    assert!(launcher.screen().list().settings.is_some());
}

#[test]
fn a_command_shows_the_setup_again() {
    let mut launcher = launcher_with_builtins();
    launcher.no_settings_file();

    run(&mut launcher, "Set Up ilao");

    assert_eq!(step(&launcher), SetupStep::Welcome);
    assert!(launcher.screen().visible);
}

#[test]
fn shift_esc_is_esc_during_the_setup() {
    let mut launcher = at(SetupStep::Hotkey);

    launcher.press_shortcut(Shortcut::shift("Escape"));

    assert_eq!(step(&launcher), SetupStep::Welcome);
}
