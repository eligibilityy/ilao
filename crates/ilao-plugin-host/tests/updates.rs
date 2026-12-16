mod common;

use std::time::Duration;

use common::{launcher, run};
use ilao_core::{ControlKind, Effect, Key, UpdateState, testing::Harness};

const HOUR: Duration = Duration::from_secs(60 * 60);

fn installed() -> Harness {
    let mut launcher = launcher();
    launcher.update_state(UpdateState::NotChecked);
    launcher
}

fn available(version: &str) -> UpdateState {
    UpdateState::Available(version.into())
}

fn count(launcher: &Harness, wanted: &Effect) -> usize {
    launcher.effects().iter().filter(|e| *e == wanted).count()
}

fn checks(launcher: &Harness) -> usize {
    count(launcher, &Effect::CheckForUpdates)
}

fn reminders(launcher: &Harness) -> Vec<String> {
    let reminders = launcher.effects().iter().filter_map(|e| match e {
        Effect::Remind { title, .. } => Some(title.clone()),
        _ => None,
    });
    reminders.collect()
}

fn about(launcher: &Harness) -> (String, Vec<ControlKind>) {
    let list = launcher.screen().list().clone();
    let controls = &list.settings.expect("Settings").controls[0];
    (list.results[0].subtitle.clone(), controls.iter().map(|c| c.kind.clone()).collect())
}

fn button(title: &str) -> Vec<ControlKind> {
    vec![ControlKind::Button { title: title.into() }]
}

#[test]
fn it_checks_once_a_day_and_sooner_after_a_check_that_failed() {
    let mut launcher = installed();
    launcher.update_check_due();
    assert_eq!(checks(&launcher), 1);
    launcher.update_state(UpdateState::UpToDate);

    launcher.advance(HOUR * 23);
    launcher.update_check_due();
    assert_eq!(checks(&launcher), 1);
    launcher.advance(HOUR);
    launcher.update_check_due();
    assert_eq!(checks(&launcher), 2);

    launcher.update_state(UpdateState::CheckFailed);
    launcher.advance(HOUR);
    launcher.update_check_due();
    assert_eq!(checks(&launcher), 3);
}

#[test]
fn it_never_checks_by_itself_when_turned_off_but_still_does_when_asked() {
    let mut launcher = installed();
    launcher.settings_file(r#"{ "checkForUpdates": false }"#);
    launcher.update_check_due();
    assert_eq!(checks(&launcher), 0);

    run(&mut launcher, "Check for Updates");
    assert_eq!(checks(&launcher), 1);
}

#[test]
fn the_daily_check_is_switched_on_the_about_page() {
    let mut launcher = installed();
    run(&mut launcher, "Check for Updates");
    launcher.press(Key::Tab);
    launcher.press(Key::Down);
    launcher.press(Key::Enter);
    assert_eq!(launcher.saved_settings().unwrap().check_for_updates, Some(false));
    launcher.press(Key::Enter);
    assert_eq!(launcher.saved_settings().unwrap().check_for_updates, None);
}

#[test]
fn it_tells_of_each_new_version_once() {
    let mut launcher = installed();
    launcher.update_state(available("0.3.0"));
    launcher.update_state(available("0.3.0"));
    assert_eq!(reminders(&launcher), ["ilao 0.3.0 is available"]);

    launcher.update_state(available("0.4.0"));
    assert_eq!(reminders(&launcher), ["ilao 0.3.0 is available", "ilao 0.4.0 is available"]);
}

#[test]
fn nothing_is_installed_until_the_user_chooses_to() {
    let mut launcher = installed();
    run(&mut launcher, "Check for Updates");
    let (subtitle, controls) = about(&launcher);
    assert!(subtitle.ends_with("Checking for updates…"), "{subtitle}");
    assert_eq!(controls, []);

    launcher.update_state(available("0.3.0"));
    assert_eq!(reminders(&launcher), [""; 0], "the page already says so");
    let (subtitle, controls) = about(&launcher);
    assert!(subtitle.ends_with("0.3.0 is available"), "{subtitle}");
    assert_eq!(controls, button("Update and Restart"));
    assert_eq!(count(&launcher, &Effect::InstallUpdate), 0);

    launcher.press(Key::Tab);
    launcher.press(Key::Enter);
    assert_eq!(count(&launcher, &Effect::InstallUpdate), 1);
    assert!(about(&launcher).0.ends_with("Downloading 0.3.0…"));
    launcher.press(Key::Enter);
    assert_eq!(count(&launcher, &Effect::InstallUpdate), 1);

    launcher.update_state(UpdateState::InstallFailed("0.3.0".into()));
    assert_eq!(about(&launcher).1, button("Try Again"));
    launcher.press(Key::Enter);
    assert_eq!(count(&launcher, &Effect::InstallUpdate), 2);
}

#[test]
fn a_development_build_never_checks() {
    let mut launcher = launcher();
    launcher.update_check_due();
    run(&mut launcher, "Check for Updates");
    assert_eq!(checks(&launcher), 0);
    assert_eq!(about(&launcher).1, []);
}
