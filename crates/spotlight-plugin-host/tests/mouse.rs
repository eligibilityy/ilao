mod common;

use common::{launcher, launcher_with_builtins, run};
use spotlight_core::{Effect, Shortcut, Target, View, testing::Harness};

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
fn clicking_a_result_selects_it_and_runs_nothing() {
    let mut launcher = open_with_two_results();

    launcher.click(Target::Result(1));

    assert_eq!(selected(&launcher), Some(1));
    assert_eq!(launched(&launcher), Vec::<String>::new());
}

#[test]
fn double_clicking_a_result_runs_its_primary_action() {
    let mut launcher = open_with_two_results();

    launcher.double_click(Target::Result(1));

    assert_eq!(launched(&launcher), ["visual-studio-code---insiders.app"]);
}

#[test]
fn right_clicking_a_result_opens_its_action_panel() {
    let mut launcher = open_with_two_results();

    launcher.right_click(Target::Result(1));

    assert_eq!(selected(&launcher), Some(1));
    assert!(panel_open(&launcher));
    launcher.double_click(Target::Action(0));
    assert_eq!(launched(&launcher), ["visual-studio-code---insiders.app"]);
}

#[test]
fn clicking_an_action_selects_it_and_double_clicking_one_runs_it() {
    let mut launcher = open_with_two_results();
    launcher.click(Target::ActionsButton);

    launcher.click(Target::Action(3));
    assert_eq!(launcher.screen().action_panel.unwrap().selected, Some(3));
    assert!(!launcher.effects().iter().any(|e| matches!(e, Effect::CopyToClipboard { .. })));
    launcher.double_click(Target::Action(3));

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

    launcher.double_click(Target::Result(1));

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
    launcher.double_click(Target::Result(99));
    launcher.click(Target::Action(0));

    assert_eq!(selected(&launcher), Some(0));
    assert_eq!(launched(&launcher), Vec::<String>::new());
}

#[test]
fn double_clicking_a_result_behind_the_action_panel_only_closes_it() {
    let mut launcher = open_with_two_results();
    launcher.click(Target::ActionsButton);

    launcher.click(Target::Result(1));
    launcher.double_click(Target::Result(1));

    assert!(!panel_open(&launcher));
    assert_eq!(launched(&launcher), Vec::<String>::new());
}

#[test]
fn right_clicking_an_action_selects_it_and_keeps_the_panel_open() {
    let mut launcher = open_with_two_results();
    launcher.click(Target::ActionsButton);

    launcher.right_click(Target::Action(2));

    assert_eq!(launcher.screen().action_panel.unwrap().selected, Some(2));
}

fn view_title(launcher: &Harness) -> String {
    match launcher.screen().view {
        View::Command(view) => view.title,
        View::RootSearch(_) => "Root Search".into(),
    }
}

#[test]
fn clicking_the_back_arrow_goes_back_one_view() {
    let mut launcher = launcher_with_builtins();
    run(&mut launcher, "Open Settings");
    launcher.type_over("Theme");
    launcher.press(spotlight_core::Key::Enter);
    assert_eq!(view_title(&launcher), "Theme");

    launcher.click(Target::Back);
    assert_eq!(view_title(&launcher), "Settings");

    launcher.click(Target::Back);
    assert_eq!(view_title(&launcher), "Root Search");
    assert!(launcher.screen().visible);
}

#[test]
fn with_the_action_panel_open_the_back_arrow_only_closes_it() {
    let mut launcher = launcher_with_builtins();
    run(&mut launcher, "Open Settings");
    launcher.press_shortcut(Shortcut::ctrl("K"));

    launcher.click(Target::Back);

    assert!(!panel_open(&launcher));
    assert_eq!(view_title(&launcher), "Settings");
}
