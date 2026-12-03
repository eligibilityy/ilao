//! The mouse works too (story 30): pointing at a row selects it, clicking runs its
//! primary Action, right-clicking opens its Action Panel, and the footer's primary
//! Action and Actions hint can be clicked.

mod common;

use common::launcher;
use spotlight_core::{Effect, Target, testing::Harness};

/// The launcher open with "vis" typed: Visual Studio Code, then Visual Studio Code -
/// Insiders.
fn open_with_two_results() -> Harness {
    let mut launcher = launcher();
    launcher.hotkey();
    launcher.type_text("vis");
    assert_eq!(launcher.titles()[..2], ["Visual Studio Code", "Visual Studio Code - Insiders"]);
    launcher
}

fn selected(launcher: &Harness) -> Option<usize> {
    launcher.screen().root_search().selected
}

fn launched(launcher: &Harness) -> Vec<String> {
    let effects = launcher.effects().iter();
    effects.filter_map(|e| if let Effect::LaunchApp { id } = e { Some(id.clone()) } else { None }).collect()
}

fn panel_open(launcher: &Harness) -> bool {
    launcher.screen().action_panel.is_some()
}

#[test]
fn pointing_at_a_result_selects_it() {
    let mut launcher = open_with_two_results();

    launcher.point_at(Target::Result(1));

    assert_eq!(selected(&launcher), Some(1));
}

#[test]
fn clicking_a_result_runs_its_primary_action() {
    let mut launcher = open_with_two_results();

    launcher.click(Target::Result(1));

    assert_eq!(launched(&launcher), ["visual-studio-code---insiders.app"]);
}

#[test]
fn right_clicking_a_result_opens_its_action_panel() {
    let mut launcher = open_with_two_results();

    launcher.right_click(Target::Result(1));

    assert_eq!(selected(&launcher), Some(1));
    assert!(panel_open(&launcher));
    launcher.click(Target::Action(0));
    assert_eq!(launched(&launcher), ["visual-studio-code---insiders.app"]);
}

#[test]
fn pointing_at_an_action_selects_it_and_clicking_one_runs_it() {
    let mut launcher = open_with_two_results();
    launcher.click(Target::ActionsButton);

    launcher.point_at(Target::Action(3));
    assert_eq!(launcher.screen().action_panel.unwrap().selected, Some(3));
    launcher.click(Target::Action(3));

    let copied = launcher.effects().iter().any(|e| matches!(e, Effect::CopyToClipboard { .. }));
    assert!(copied, "Copy Path ran");
}

#[test]
fn clicking_elsewhere_closes_the_action_panel_and_keeps_the_launcher_open() {
    let mut launcher = open_with_two_results();
    launcher.click(Target::ActionsButton);

    launcher.click(Target::Elsewhere);

    assert!(!panel_open(&launcher));
    assert!(launcher.screen().visible);
}

#[test]
fn while_the_action_panel_is_open_the_results_behind_it_only_close_it() {
    let mut launcher = open_with_two_results();
    launcher.click(Target::ActionsButton);

    launcher.point_at(Target::Result(1));
    launcher.click(Target::Result(1));

    assert_eq!(selected(&launcher), Some(0));
    assert!(!panel_open(&launcher));
    assert_eq!(launched(&launcher), Vec::<String>::new());
}

#[test]
fn the_footer_runs_the_primary_action_and_toggles_the_action_panel() {
    let mut launcher = open_with_two_results();

    launcher.click(Target::ActionsButton);
    assert!(panel_open(&launcher));
    launcher.click(Target::ActionsButton);
    assert!(!panel_open(&launcher));

    launcher.click(Target::PrimaryAction);
    assert_eq!(launched(&launcher), ["visual-studio-code.app"]);
}

#[test]
fn rows_that_are_not_there_are_ignored() {
    let mut launcher = open_with_two_results();

    launcher.click(Target::Result(99));
    launcher.point_at(Target::Action(0));

    assert_eq!(selected(&launcher), Some(0));
    assert_eq!(launched(&launcher), Vec::<String>::new());
}
