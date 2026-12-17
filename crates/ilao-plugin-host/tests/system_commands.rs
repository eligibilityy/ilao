mod common;

use common::{launcher_with_builtins, wait_until};
use ilao_core::{ActionStyle, Confirmation, Effect, Key, SystemAction, Target, testing::Harness};

fn picked(title: &str) -> Harness {
    let mut launcher = launcher_with_builtins();
    launcher.hotkey();
    launcher.type_text(title);
    wait_until(&mut launcher, |l| l.titles().first().map(String::as_str) == Some(title));
    let list = launcher.screen().list().clone();
    assert_eq!(list.results[list.selected.unwrap()].title, title);
    launcher.press(Key::Enter);
    launcher
}

fn ran(launcher: &Harness, action: SystemAction) -> bool {
    launcher.effects().contains(&Effect::System { action })
}

fn ran_anything(launcher: &Harness) -> bool {
    launcher.effects().iter().any(|e| matches!(e, Effect::System { .. }))
}

#[test]
fn lock_screen_locks_at_once() {
    let mut launcher = picked("Lock Screen");
    launcher.wait_for_answer();

    assert_eq!(launcher.screen().confirmation, None);
    assert!(ran(&launcher, SystemAction::Lock));
    let hidden = launcher.effects().iter().position(|e| matches!(e, Effect::Hide { .. }));
    let locked = launcher.effects().iter().position(|e| matches!(e, Effect::System { .. }));
    assert!(hidden < locked, "the launcher hides before the screen locks: {:?}", launcher.effects());
}

#[test]
fn sleep_runs_at_once() {
    let mut launcher = picked("Sleep");
    launcher.wait_for_answer();

    assert!(ran(&launcher, SystemAction::Sleep));
}

#[test]
fn shut_down_asks_first_and_runs_once_confirmed() {
    let mut launcher = picked("Shut Down");

    let confirmation = launcher.screen().confirmation.expect("Shut Down asks first");
    assert_eq!(
        confirmation,
        Confirmation {
            title: "Shut down your PC?".into(),
            message: Some("Unsaved work in open apps may be lost.".into()),
            confirm_title: "Shut Down".into(),
        }
    );
    assert_eq!(launcher.screen().confirmation_style, ActionStyle::Normal);
    assert!(!ran_anything(&launcher));

    launcher.press(Key::Enter);
    launcher.wait_for_answer();

    assert_eq!(launcher.screen().confirmation, None);
    assert!(ran(&launcher, SystemAction::ShutDown));
}

#[test]
fn only_emptying_the_recycle_bin_asks_in_red() {
    let launcher = picked("Empty Recycle Bin");

    assert!(launcher.screen().confirmation.is_some());
    assert_eq!(launcher.screen().confirmation_style, ActionStyle::Destructive);
}

#[test]
fn cancelling_does_nothing() {
    let mut launcher = picked("Shut Down");

    launcher.press(Key::Escape);

    assert_eq!(launcher.screen().confirmation, None);
    assert!(launcher.screen().visible);
    assert_eq!(launcher.screen().list().query, "Shut Down");
    assert!(!ran_anything(&launcher));
}

#[test]
fn the_dialog_has_buttons_for_the_mouse() {
    let mut launcher = picked("Restart");
    launcher.click(Target::Cancel);
    assert_eq!(launcher.screen().confirmation, None);

    launcher.press(Key::Enter);
    launcher.click(Target::Confirm);
    launcher.wait_for_answer();

    assert!(ran(&launcher, SystemAction::Restart));
}

#[test]
fn every_destructive_command_asks_first() {
    for title in ["Restart", "Shut Down", "Sign Out", "Empty Recycle Bin"] {
        let launcher = picked(title);

        assert!(launcher.screen().confirmation.is_some(), "{title} should ask first");
        assert!(!ran_anything(&launcher));
    }
}

#[test]
fn typing_while_asked_dismisses_the_question() {
    let mut launcher = picked("Sign Out");

    launcher.type_text("x");

    assert_eq!(launcher.screen().confirmation, None);
    assert!(!ran_anything(&launcher));
}
