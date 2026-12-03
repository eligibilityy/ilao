mod common;

use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use common::{launcher_plus, run};
use spotlight_core::{
    Effect, Key,
    protocol::{Answer, CommandRun, CommandSpec, Manifest, Plugin, Request, RunId},
    testing::Harness,
};

#[derive(Clone, Default)]
struct DeployPlugin(Arc<Mutex<Vec<RunId>>>);

impl DeployPlugin {
    fn last_run(&self) -> RunId {
        *self.0.lock().unwrap().last().expect("a Command ran")
    }
}

impl Plugin for DeployPlugin {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: "deploy".into(),
            name: "Deploy".into(),
            commands: vec![CommandSpec { id: "deploy".into(), title: "Deploy Site".into() }],
            ..Manifest::default()
        }
    }

    fn run_command(&mut self, run: &CommandRun) -> Answer {
        self.0.lock().unwrap().push(run.id);
        Answer::Later
    }
}

fn launcher_with(plugin: &DeployPlugin) -> Harness {
    launcher_plus(vec![Box::new(plugin.clone())])
}

fn opened(launcher: &Harness) -> Vec<String> {
    let opened = launcher.effects().iter().filter_map(|e| match e {
        Effect::Open { target } => Some(target.clone()),
        _ => None,
    });
    opened.collect()
}

fn open_site() -> Vec<Request> {
    vec![Request::Open { target: "https://example.com".into() }]
}

#[test]
fn a_command_that_answers_later_keeps_the_launcher_open_until_it_does() {
    let plugin = DeployPlugin::default();
    let mut launcher = launcher_with(&plugin);

    run(&mut launcher, "deploy site");
    assert!(launcher.screen().visible);
    assert_eq!(opened(&launcher), Vec::<String>::new());

    launcher.answer("deploy", plugin.last_run(), open_site());
    assert_eq!(opened(&launcher), ["https://example.com"]);
    assert!(!launcher.screen().visible);
}

#[test]
fn the_launcher_shows_it_is_busy_once_an_answer_takes_150_ms() {
    let plugin = DeployPlugin::default();
    let mut launcher = launcher_with(&plugin);
    run(&mut launcher, "deploy site");

    launcher.advance(Duration::from_millis(149));
    assert!(!launcher.screen().busy);
    launcher.advance(Duration::from_millis(1));
    assert!(launcher.screen().busy);

    launcher.answer("deploy", plugin.last_run(), open_site());
    assert!(!launcher.screen().busy);
}

#[test]
fn typing_while_a_command_answers_abandons_it() {
    let plugin = DeployPlugin::default();
    let mut launcher = launcher_with(&plugin);
    run(&mut launcher, "deploy site");

    launcher.type_text("x");
    launcher.answer("deploy", plugin.last_run(), open_site());

    assert_eq!(opened(&launcher), Vec::<String>::new());
    assert!(launcher.screen().visible);
}

#[test]
fn esc_while_a_command_answers_abandons_it() {
    let plugin = DeployPlugin::default();
    let mut launcher = launcher_with(&plugin);
    run(&mut launcher, "deploy site");

    launcher.press(Key::Escape);
    launcher.answer("deploy", plugin.last_run(), open_site());

    assert_eq!(opened(&launcher), Vec::<String>::new());
    assert!(!launcher.screen().visible);
}
