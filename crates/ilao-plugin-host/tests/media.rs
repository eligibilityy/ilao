mod common;

use common::{launcher_with_builtins, wait_until};
use ilao_core::{Effect, Key, SystemAction, ToastKind, testing::Harness};

fn found(title: &str) -> Harness {
    let mut launcher = launcher_with_builtins();
    launcher.hotkey();
    launcher.type_text(title);
    wait_until(&mut launcher, |l| l.titles().first().map(String::as_str) == Some(title));
    launcher
}

fn set_volume_to(typed: &str) -> Harness {
    let mut launcher = found("Set Volume");
    launcher.press(Key::Tab);
    launcher.fill("level", ilao_core::protocol::FieldValue::text(typed));
    launcher.press(Key::Enter);
    launcher.settle();
    launcher
}

fn volume_set(launcher: &Harness) -> Option<u8> {
    launcher.effects().iter().find_map(|e| match e {
        Effect::SetVolume { level } => Some(*level),
        _ => None,
    })
}

#[test]
fn media_commands_control_what_is_playing_once_the_launcher_is_hidden() {
    for (title, action) in [
        ("Play or Pause", SystemAction::PlayPause),
        ("Next Track", SystemAction::NextTrack),
        ("Previous Track", SystemAction::PreviousTrack),
        ("Volume Up", SystemAction::VolumeUp),
        ("Volume Down", SystemAction::VolumeDown),
        ("Mute or Unmute", SystemAction::ToggleMute),
    ] {
        let mut launcher = found(title);
        launcher.press(Key::Enter);
        launcher.settle();

        let hidden = launcher.effects().iter().position(|e| matches!(e, Effect::Hide { .. }));
        let ran = launcher.effects().iter().position(|e| *e == Effect::System { action });
        assert!(ran.is_some() && hidden < ran, "{title}: {:?}", launcher.effects());
    }
}

#[test]
fn set_volume_asks_for_a_level_and_says_what_it_set() {
    let launcher = set_volume_to("40");

    assert_eq!(volume_set(&launcher), Some(40));
    assert!(launcher.effects().contains(&Effect::hud("Volume 40%")));
    assert!(!launcher.screen().visible);
}

#[test]
fn a_level_may_have_a_percent_sign() {
    assert_eq!(volume_set(&set_volume_to(" 25 % ")), Some(25));
}

#[test]
fn a_level_out_of_range_is_brought_into_it() {
    assert_eq!(volume_set(&set_volume_to("250")), Some(100));
    assert_eq!(volume_set(&set_volume_to("-5")), Some(0));
}

#[test]
fn a_level_that_is_not_a_number_changes_nothing() {
    for typed in ["loud", "%", "4 0"] {
        let launcher = set_volume_to(typed);

        assert_eq!(volume_set(&launcher), None, "{typed}");
        let toast = launcher.screen().toast.expect("a Toast says what to type");
        assert_eq!((toast.kind, toast.title.as_str()), (ToastKind::Problem, "Type a volume from 0 to 100"));
        assert!(launcher.screen().visible);
    }
}
