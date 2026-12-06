mod common;

use common::{FakeDesktop, launcher_plus, run};
use spotlight_core::{Effect, Rect, WindowChange, testing::Harness};
use spotlight_plugin_host::desktop_plugins;

const WINDOW: u64 = 7;
const LAPTOP: Rect = Rect { x: 0, y: 0, width: 1920, height: 1040 };
const MONITOR: Rect = Rect { x: 1920, y: -200, width: 2560, height: 1400 };

fn desktop(frame: Rect) -> FakeDesktop {
    let desktop = FakeDesktop::default();
    {
        let mut state = desktop.state();
        state.before_launcher = Some(WINDOW);
        state.frames = vec![(WINDOW, frame)];
        state.work_areas = vec![LAPTOP, MONITOR];
    }
    desktop
}

fn ran(desktop: &FakeDesktop, command: &str) -> Harness {
    let mut launcher = launcher_plus(desktop_plugins(desktop.shared()));
    run(&mut launcher, command);
    launcher
}

fn changes(launcher: &Harness) -> Vec<WindowChange> {
    let effects = launcher.effects().iter();
    effects
        .filter_map(|e| match e {
            Effect::Window { window: WINDOW, change } => Some(*change),
            _ => None,
        })
        .collect()
}

fn placed(command: &str, frame: Rect) -> Rect {
    match changes(&ran(&desktop(frame), command)).as_slice() {
        [WindowChange::Place(rect)] => *rect,
        other => panic!("{command} changed {other:?}"),
    }
}

const SMALL: Rect = Rect { x: 100, y: 100, width: 800, height: 600 };

#[test]
fn halves_fill_half_of_the_work_area() {
    assert_eq!(placed("left half", SMALL), Rect::new(0, 0, 960, 1040));
    assert_eq!(placed("right half", SMALL), Rect::new(960, 0, 960, 1040));
    assert_eq!(placed("top half", SMALL), Rect::new(0, 0, 1920, 520));
    assert_eq!(placed("bottom half", SMALL), Rect::new(0, 520, 1920, 520));
}

#[test]
fn halves_use_the_monitor_the_window_is_on() {
    let on_monitor = Rect::new(2500, 100, 800, 600);

    assert_eq!(placed("right half", on_monitor), Rect::new(3200, -200, 1280, 1400));
}

#[test]
fn almost_maximize_takes_ninety_percent_centred() {
    assert_eq!(placed("almost maximize", SMALL), Rect::new(96, 52, 1728, 936));
}

#[test]
fn center_keeps_the_size() {
    assert_eq!(placed("center", SMALL), Rect::new(560, 220, 800, 600));
}

#[test]
fn maximize_maximizes() {
    assert_eq!(changes(&ran(&desktop(SMALL), "maximize")), [WindowChange::Maximize]);
}

#[test]
fn next_display_keeps_the_relative_place_and_size() {
    let left_half = Rect::new(0, 0, 960, 1040);

    assert_eq!(placed("next display", left_half), Rect::new(1920, -200, 1280, 1400));
    assert_eq!(placed("next display", Rect::new(1920, -200, 1280, 1400)), left_half);
}

#[test]
fn restore_puts_back_the_frame_from_before_the_first_move() {
    let desktop = desktop(SMALL);
    let mut launcher = launcher_plus(desktop_plugins(desktop.shared()));
    run(&mut launcher, "left half");
    desktop.state().frames = vec![(WINDOW, Rect::new(0, 0, 960, 1040))];
    run(&mut launcher, "top half");
    desktop.state().frames = vec![(WINDOW, Rect::new(0, 0, 1920, 520))];

    run(&mut launcher, "restore");

    assert_eq!(changes(&launcher).last(), Some(&WindowChange::Place(SMALL)));
}

#[test]
fn restore_after_the_user_moved_the_window_by_hand_only_restores_it() {
    let desktop = desktop(SMALL);
    let mut launcher = launcher_plus(desktop_plugins(desktop.shared()));
    run(&mut launcher, "left half");
    desktop.state().frames = vec![(WINDOW, Rect::new(300, 300, 700, 500))];

    run(&mut launcher, "restore");

    assert_eq!(changes(&launcher).last(), Some(&WindowChange::Restore));
}

#[test]
fn restore_without_an_earlier_move_restores_the_window() {
    assert_eq!(changes(&ran(&desktop(SMALL), "restore")), [WindowChange::Restore]);
}

#[test]
fn with_no_window_to_move_nothing_moves_and_a_hud_says_so() {
    let desktop = desktop(SMALL);
    desktop.state().before_launcher = None;

    let launcher = ran(&desktop, "left half");

    assert!(!launcher.effects().iter().any(|e| matches!(e, Effect::Window { .. })));
    assert!(launcher.effects().contains(&Effect::Hud { message: "No window to move".into() }));
}
