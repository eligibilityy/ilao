mod common;

use common::{FakeCatalog, START_MENU, launcher_plus, plugin_inbox, run};
use spotlight_core::{
    Effect,
    protocol::{Answer, CommandRun, CommandSpec, Manifest, Plugin, Request},
    testing::Harness,
};
use spotlight_plugin_host::{rust_plugins, typescript::TypeScriptPlugin};

struct Saying(Vec<Request>);

impl Plugin for Saying {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: "saying".into(),
            name: "Saying".into(),
            commands: vec![CommandSpec::new("say", "Say Something")],
            ..Manifest::default()
        }
    }

    fn run_command(&mut self, _run: &CommandRun) -> Answer {
        Answer::Now(self.0.clone())
    }
}

fn ran(requests: Vec<Request>) -> Harness {
    let mut launcher = launcher_plus(vec![Box::new(Saying(requests))]);
    run(&mut launcher, "say something");
    launcher
}

fn hud(message: &str) -> Request {
    Request::Hud { message: message.into() }
}

fn huds(launcher: &Harness) -> Vec<String> {
    let effects = launcher.effects().iter();
    effects.filter_map(|e| if let Effect::Hud { message } = e { Some(message.clone()) } else { None }).collect()
}

#[test]
fn a_hud_shows_after_the_launcher_hides_and_after_what_the_command_did() {
    let launcher = ran(vec![Request::CopyToClipboard { text: "hi".into() }, hud("Said hi")]);

    let effects = launcher.effects();
    let at = |is: fn(&Effect) -> bool| effects.iter().position(is).expect("in the effects");
    let hidden = at(|e| matches!(e, Effect::Hide { .. }));
    let copied = at(|e| matches!(e, Effect::CopyToClipboard { .. }));
    let shown = at(|e| matches!(e, Effect::Hud { .. }));
    assert!(hidden < shown && copied < shown, "{effects:?}");
    assert_eq!(huds(&launcher), ["Said hi"]);
    assert_eq!(effects.iter().filter(|e| matches!(e, Effect::Hide { .. })).count(), 1);
}

#[test]
fn a_hud_alone_hides_the_launcher_and_gives_focus_back() {
    let launcher = ran(vec![hud("Done")]);

    assert!(!launcher.screen().visible);
    assert!(launcher.effects().contains(&Effect::Hide { give_focus_back: true }));
    assert_eq!(huds(&launcher), ["Done"]);
}

#[test]
fn copying_says_copied_to_clipboard() {
    let launcher = ran(vec![Request::CopyToClipboard { text: "hi".into() }]);

    assert_eq!(huds(&launcher), ["Copied to Clipboard"]);
}

#[test]
fn a_plugins_own_hud_replaces_the_copied_one() {
    let launcher = ran(vec![Request::CopyToClipboard { text: "hi".into() }, hud("Copied Path")]);

    assert_eq!(huds(&launcher), ["Copied Path"]);
}

#[test]
fn any_typescript_plugin_can_show_a_hud_without_a_permission() {
    let manifest = r#"{ "id": "greeter", "name": "Greeter", "apiVersion": 1,
        "commands": [{ "id": "greet", "title": "Greet Me" }] }"#;
    let source = r#"export default { commands: { greet: () => __spotlight.hud("Hello") } };"#;
    let (deliver, received) = plugin_inbox();
    let mut plugins = rust_plugins(Box::new(FakeCatalog::with(START_MENU)));
    plugins.push(Box::new(TypeScriptPlugin::new(serde_json::from_str(manifest).unwrap(), source.into(), deliver)));
    let mut launcher = Harness::new(plugins).receiving_from(received);

    run(&mut launcher, "greet me");
    launcher.wait_for_answer();

    assert_eq!(launcher.screen().toast, None);
    assert_eq!(huds(&launcher), ["Hello"]);
}

fn copy_from_view(query: &str) -> Harness {
    let mut launcher = common::launcher_with_builtins();
    launcher.hotkey();
    launcher.type_over(query);
    launcher.wait_for_answer();
    launcher.press_shortcut(spotlight_core::Shortcut::ctrl("Enter"));
    launcher.wait_for_run_answer();
    launcher
}

#[test]
fn copying_an_emoji_says_copied_to_clipboard() {
    let launcher = copy_from_view("e smile");

    assert_eq!(huds(&launcher), ["Copied to Clipboard"]);
}

#[test]
fn copying_a_snippet_says_copied_to_clipboard() {
    let launcher = copy_from_view("snip shrug");

    assert_eq!(huds(&launcher), ["Copied to Clipboard"]);
}
