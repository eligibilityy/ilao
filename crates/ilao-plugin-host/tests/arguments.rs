mod common;

use std::sync::{Arc, Mutex};

use common::plugin_inbox;
use ilao_core::{
    Arguments, Effect, Key, Shortcut, Target,
    protocol::{Answer, CommandRun, FieldValue, Manifest, Plugin, Request},
    testing::Harness,
};
use ilao_plugin_host::typescript::TypeScriptPlugin;

const MANIFEST: &str = r#"{ "id": "sound", "name": "Sound", "apiVersion": 1,
    "commands": [
        { "id": "set", "title": "Set Volume", "keyword": "vol", "arguments": [
            { "id": "level", "title": "Level", "required": true },
            { "id": "device", "title": "Device", "kind": { "type": "dropdown", "options": [
                { "value": "spk", "title": "Speakers" }, { "value": "hp", "title": "Headphones" }] } }] },
        { "id": "mute", "title": "Mute Sound", "keyword": "mute" },
        { "id": "chime", "title": "Play Chime", "arguments": [{ "id": "times", "title": "Times" }] },
        { "id": "reset", "title": "Reset Sound", "arguments": [{ "id": "why", "title": "Why", "required": true }],
          "confirm": { "title": "Reset?", "confirmTitle": "Reset" } }
    ],
    "fallbacks": [{ "id": "set", "title": "Set Volume to {query}" }] }"#;

#[derive(Clone, Default)]
struct Sound(Arc<Mutex<Vec<CommandRun>>>);

impl Plugin for Sound {
    fn manifest(&self) -> Manifest {
        serde_json::from_str(MANIFEST).unwrap()
    }

    fn run_command(&mut self, run: &CommandRun) -> Answer {
        self.0.lock().unwrap().push(run.clone());
        Answer::Now(vec![Request::Hud { message: "Done".into() }])
    }
}

type Ran = (String, Vec<(String, String)>);

impl Sound {
    fn ran(&self) -> Vec<Ran> {
        let runs = self.0.lock().unwrap();
        runs.iter().map(|r| (r.command_id.clone(), r.arguments.clone().into_iter().collect())).collect()
    }
}

fn ran(command: &str, arguments: &[(&str, &str)]) -> Ran {
    (command.into(), arguments.iter().map(|(id, value)| (id.to_string(), value.to_string())).collect())
}

fn started() -> (Harness, Sound) {
    let sound = Sound::default();
    let mut launcher = Harness::new(vec![Box::new(sound.clone())]);
    launcher.hotkey();
    (launcher, sound)
}

fn found(title: &str) -> (Harness, Sound) {
    let (mut launcher, sound) = started();
    launcher.type_text(title);
    assert_eq!(launcher.titles()[0], title);
    (launcher, sound)
}

fn boxes(launcher: &Harness) -> Arguments {
    launcher.screen().root_search().arguments.clone().expect("the Command's Arguments")
}

fn values(launcher: &Harness) -> Vec<String> {
    boxes(launcher).fields.iter().map(|f| f.value.clone()).collect()
}

fn fill(launcher: &mut Harness, argument: &str, value: &str) {
    launcher.fill(argument, FieldValue::text(value));
}

fn selected_title(launcher: &Harness) -> String {
    let list = launcher.screen().root_search().clone();
    list.results[list.selected.expect("a selected row")].title.clone()
}

#[test]
fn the_selected_commands_arguments_show_beside_the_search_text() {
    let (launcher, _) = found("Set Volume");

    let shown = boxes(&launcher);
    let titles: Vec<_> = shown.fields.iter().map(|f| (f.title.as_str(), f.required)).collect();
    assert_eq!(titles, [("Level", true), ("Device", false)]);
    assert_eq!(shown.focused, None);

    let (launcher, _) = found("Mute Sound");
    assert_eq!(launcher.screen().root_search().arguments, None);
}

#[test]
fn what_was_typed_reaches_the_command_by_name_without_the_empty_ones() {
    let (mut launcher, sound) = found("Set Volume");
    launcher.press(Key::Tab);
    fill(&mut launcher, "level", "40");
    launcher.press(Key::Enter);

    assert_eq!(sound.ran(), [ran("set", &[("level", "40")])]);
    assert!(!launcher.screen().visible);
}

#[test]
fn enter_with_a_required_one_empty_goes_there_and_marks_it() {
    let (mut launcher, sound) = found("Set Volume");
    launcher.press(Key::Enter);

    assert_eq!(sound.ran(), []);
    assert_eq!(boxes(&launcher).focused, Some(0));
    assert!(boxes(&launcher).fields[0].missing);

    fill(&mut launcher, "level", "4");
    assert!(!boxes(&launcher).fields[0].missing);

    fill(&mut launcher, "level", "  ");
    launcher.press(Key::Enter);
    assert_eq!(sound.ran(), []);
}

#[test]
fn tab_and_shift_tab_go_round_the_boxes_and_the_search_box() {
    let (mut launcher, _) = found("Set Volume");
    let mut visited = vec![];
    for _ in 0..3 {
        launcher.press(Key::Tab);
        visited.push(boxes(&launcher).focused);
    }
    assert_eq!(visited, [Some(0), Some(1), None]);

    visited.clear();
    for _ in 0..3 {
        launcher.press_shortcut(Shortcut::shift("Tab"));
        visited.push(boxes(&launcher).focused);
    }
    assert_eq!(visited, [Some(1), Some(0), None]);
}

#[test]
fn esc_goes_back_to_the_search_box_and_then_closes() {
    let (mut launcher, _) = found("Set Volume");
    launcher.press(Key::Tab);
    fill(&mut launcher, "level", "40");

    launcher.press(Key::Escape);
    assert_eq!(boxes(&launcher).focused, None);
    assert_eq!(values(&launcher), ["40", ""]);

    launcher.press(Key::Escape);
    assert!(!launcher.screen().visible);
    launcher.hotkey();
    assert_eq!(values(&launcher), ["", ""]);
}

#[test]
fn backspace_goes_back_only_from_an_empty_first_box() {
    let (mut launcher, _) = found("Set Volume");
    launcher.press(Key::Tab);
    fill(&mut launcher, "level", "4");
    launcher.press(Key::Backspace);
    assert_eq!(boxes(&launcher).focused, Some(0));

    fill(&mut launcher, "level", "");
    launcher.press(Key::Backspace);
    assert_eq!(boxes(&launcher).focused, None);

    launcher.press(Key::Tab);
    launcher.press(Key::Tab);
    launcher.press(Key::Backspace);
    assert_eq!(boxes(&launcher).focused, Some(1));
}

#[test]
fn down_in_a_text_box_moves_to_another_row_and_forgets_what_was_typed() {
    let (mut launcher, _) = found("Set Volume");
    launcher.press(Key::Tab);
    fill(&mut launcher, "level", "40");

    launcher.press(Key::Down);
    assert_ne!(selected_title(&launcher), "Set Volume");
    launcher.press(Key::Up);

    assert_eq!(boxes(&launcher).focused, None);
    assert_eq!(values(&launcher), ["", ""]);
}

#[test]
fn up_in_a_text_box_of_the_first_row_keeps_what_was_typed() {
    let (mut launcher, _) = started();
    launcher.type_text("mute");
    launcher.press(Key::Enter);
    launcher.hotkey();
    launcher.type_text("Set Volume");
    launcher.press(Key::Tab);
    fill(&mut launcher, "level", "40");

    launcher.press(Key::Up);

    assert_eq!(launcher.screen().root_search().query, "Set Volume");
    assert_eq!(values(&launcher), ["40", ""]);
}

#[test]
fn shift_esc_in_a_box_closes_and_forgets_what_was_typed() {
    let (mut launcher, _) = found("Set Volume");
    launcher.press(Key::Tab);
    fill(&mut launcher, "level", "40");

    launcher.press_shortcut(Shortcut::shift("Escape"));

    assert!(!launcher.screen().visible);
    launcher.hotkey();
    assert_eq!(values(&launcher), ["", ""]);
}

#[test]
fn up_and_down_change_a_dropdowns_choice() {
    let (mut launcher, sound) = found("Set Volume");
    launcher.press(Key::Tab);
    fill(&mut launcher, "level", "40");
    launcher.press(Key::Tab);
    let chosen = |l: &Harness| boxes(l).fields[1].chosen.clone().expect("a dropdown");
    assert_eq!(chosen(&launcher), "");

    launcher.press(Key::Down);
    assert_eq!(chosen(&launcher), "Speakers");
    launcher.press(Key::Down);
    launcher.press(Key::Down);
    assert_eq!(chosen(&launcher), "Headphones");
    launcher.press(Key::Up);
    assert_eq!(chosen(&launcher), "Speakers");

    launcher.press(Key::Enter);
    assert_eq!(sound.ran(), [ran("set", &[("device", "spk"), ("level", "40")])]);
}

#[test]
fn clicking_a_dropdown_lists_its_choices() {
    let (mut launcher, _) = found("Set Volume");
    launcher.click(Target::Argument(1));
    let choices = boxes(&launcher).choosing.expect("the choices");
    let titles: Vec<_> = choices.options.iter().map(|o| o.title.as_str()).collect();
    assert_eq!(titles, ["None", "Speakers", "Headphones"]);

    launcher.click(Target::DropdownOption(2));
    let shown = boxes(&launcher);
    assert_eq!((shown.choosing, shown.focused), (None, Some(1)));
    assert_eq!(shown.fields[1].value, "hp");

    launcher.click(Target::Argument(0));
    assert_eq!(boxes(&launcher).focused, Some(0));
    launcher.click(Target::SearchBox);
    assert_eq!(boxes(&launcher).focused, None);
}

#[test]
fn the_action_panel_runs_it_with_what_was_typed() {
    let (mut launcher, sound) = found("Set Volume");
    launcher.press(Key::Tab);
    fill(&mut launcher, "level", "40");
    launcher.press_shortcut(Shortcut::ctrl("K"));
    launcher.press(Key::Enter);

    assert_eq!(sound.ran(), [ran("set", &[("level", "40")])]);
}

#[test]
fn a_confirmation_comes_after_the_arguments() {
    let (mut launcher, sound) = found("Reset Sound");
    launcher.press(Key::Enter);
    assert_eq!(launcher.screen().confirmation, None);

    fill(&mut launcher, "why", "too loud");
    launcher.press(Key::Enter);
    assert!(launcher.screen().confirmation.is_some());
    launcher.press(Key::Enter);

    assert_eq!(sound.ran(), [ran("reset", &[("why", "too loud")])]);
}

#[test]
fn a_keyword_and_a_space_jumps_to_the_first_box() {
    let (mut launcher, sound) = started();
    launcher.type_text("vol");
    launcher.type_text(" ");

    assert_eq!(selected_title(&launcher), "Set Volume");
    assert_eq!(launcher.screen().root_search().query, "vol");
    assert_eq!(boxes(&launcher).focused, Some(0));
    assert_eq!(sound.ran(), []);

    fill(&mut launcher, "level", "40");
    launcher.press(Key::Enter);
    assert_eq!(sound.ran(), [ran("set", &[("level", "40")])]);
}

#[test]
fn text_after_the_keyword_fills_the_first_box() {
    let (mut launcher, _) = started();
    launcher.type_text("VOL 40 percent");

    assert_eq!(selected_title(&launcher), "Set Volume");
    assert_eq!(values(&launcher), ["40 percent", ""]);
}

#[test]
fn the_keyword_of_a_command_without_arguments_only_finds_it() {
    let (mut launcher, sound) = started();
    launcher.type_text("mute ");

    assert_eq!(launcher.screen().root_search().query, "mute ");
    assert_eq!(sound.ran(), []);
}

fn with_hotkey(command: &str) -> (Harness, Sound) {
    let sound = Sound::default();
    let mut launcher = Harness::new(vec![Box::new(sound.clone())]);
    launcher.settings_file(&format!(r#"{{ "hotkeys": {{ "sound/{command}": "Ctrl+Alt+V" }} }}"#));
    launcher.command_hotkey_registered("Ctrl+Alt+V");
    (launcher, sound)
}

#[test]
fn a_hotkey_opens_the_launcher_at_the_first_required_box() {
    let (mut launcher, sound) = with_hotkey("set");
    launcher.press_command_hotkey("Ctrl+Alt+V");

    assert!(launcher.effects().contains(&Effect::Show));
    assert_eq!(selected_title(&launcher), "Set Volume");
    assert_eq!(boxes(&launcher).focused, Some(0));
    assert!(!boxes(&launcher).fields[0].missing);

    fill(&mut launcher, "level", "40");
    launcher.press(Key::Enter);
    assert_eq!(sound.ran(), [ran("set", &[("level", "40")])]);
}

#[test]
fn a_hotkey_that_needs_an_argument_puts_away_a_confirmation() {
    let (mut launcher, sound) = with_hotkey("set");
    launcher.hotkey();
    launcher.type_text("Reset Sound");
    launcher.press(Key::Tab);
    fill(&mut launcher, "why", "broken");
    launcher.press(Key::Enter);
    assert!(launcher.screen().confirmation.is_some());

    launcher.press_command_hotkey("Ctrl+Alt+V");

    assert_eq!(launcher.screen().confirmation, None);
    assert_eq!(selected_title(&launcher), "Set Volume");
    launcher.press(Key::Enter);
    assert_eq!(sound.ran(), []);
}

struct NeedsSetup(Sound);

impl Plugin for NeedsSetup {
    fn manifest(&self) -> Manifest {
        let setting = r#"[{ "id": "token", "title": "Token", "kind": { "type": "text" }, "required": true }]"#;
        Manifest { settings: serde_json::from_str(setting).unwrap(), ..self.0.manifest() }
    }

    fn run_command(&mut self, run: &CommandRun) -> Answer {
        self.0.run_command(run)
    }
}

fn filled_before_setup() -> (Harness, Sound) {
    let sound = Sound::default();
    let mut launcher = Harness::new(vec![Box::new(NeedsSetup(sound.clone()))]);
    launcher.settings_file(r#"{ "hotkeys": { "sound/set": "Ctrl+Alt+V" } }"#);
    launcher.command_hotkey_registered("Ctrl+Alt+V");
    launcher.hotkey();
    launcher.type_text("Set Volume");
    launcher.press(Key::Tab);
    fill(&mut launcher, "level", "40");
    (launcher, sound)
}

#[test]
fn leaving_the_settings_form_keeps_what_was_typed() {
    let (mut launcher, _) = filled_before_setup();
    launcher.press(Key::Enter);
    assert!(launcher.screen().list().form.is_some());
    launcher.press(Key::Escape);

    assert_eq!(values(&launcher), ["40", ""]);
}

#[test]
fn saving_the_settings_form_runs_it_with_what_was_typed() {
    for by_hotkey in [false, true] {
        let (mut launcher, sound) = filled_before_setup();
        if by_hotkey {
            launcher.press_command_hotkey("Ctrl+Alt+V");
        } else {
            launcher.press(Key::Enter);
        }
        fill(&mut launcher, "token", "abc");
        launcher.press_shortcut(Shortcut::ctrl("Enter"));

        assert_eq!(sound.ran(), [ran("set", &[("level", "40")])], "by Hotkey: {by_hotkey}");
    }
}

#[test]
fn a_hotkey_runs_at_once_when_every_argument_is_optional() {
    let (mut launcher, sound) = with_hotkey("chime");
    launcher.press_command_hotkey("Ctrl+Alt+V");

    assert_eq!(sound.ran(), [ran("chime", &[])]);
    assert!(!launcher.effects().contains(&Effect::Show));
}

#[test]
fn a_fallback_command_fills_the_first_argument_and_runs() {
    let (mut launcher, sound) = started();
    launcher.type_text("40");
    assert_eq!(selected_title(&launcher), "Set Volume to 40");
    launcher.press(Key::Enter);

    assert_eq!(sound.ran(), [ran("set", &[("level", "40")])]);
}

#[test]
fn a_manifest_that_breaks_the_rules_is_told_why() {
    let problem = |command: &str| {
        let manifest = format!(r#"{{ "id": "a", "name": "A", "apiVersion": 1, "commands": [{command}] }}"#);
        serde_json::from_str::<Manifest>(&manifest).unwrap().problem()
    };
    let with = |arguments: &str| problem(&format!(r#"{{ "id": "x", "title": "X", "arguments": [{arguments}] }}"#));
    let text = |id: &str| format!(r#"{{ "id": "{id}", "title": "T" }}"#);

    assert_eq!(with(&[text("a"), text("b"), text("c")].join(",")), None);
    let four = [text("a"), text("b"), text("c"), text("d")].join(",");
    assert_eq!(with(&four).as_deref(), Some("X can have at most 3 arguments."));
    assert_eq!(with(&[text("a"), text("a")].join(",")).as_deref(), Some("X has two arguments with the id \"a\"."));
    let empty = r#"{ "id": "a", "title": "T", "kind": { "type": "dropdown", "options": [] } }"#;
    assert_eq!(with(empty).as_deref(), Some("X's argument \"a\" has no options."));
    let view = format!(r#"{{ "id": "x", "title": "X", "mode": "view", "arguments": [{}] }}"#, text("a"));
    assert_eq!(problem(&view).as_deref(), Some("X opens a View, so it can't have arguments."));

    let fallback = r#"{ "id": "a", "name": "A", "apiVersion": 1, "fallbacks": [{ "id": "x", "title": "X {query}" }],
        "commands": [{ "id": "x", "title": "X", "arguments": [{ "id": "a", "title": "T",
            "kind": { "type": "dropdown", "options": [{ "value": "o", "title": "O" }] } }] }] }"#;
    assert_eq!(
        serde_json::from_str::<Manifest>(fallback).unwrap().problem().as_deref(),
        Some("X is also a Fallback Command, so its first argument must be a text box.")
    );
}

#[test]
fn a_typescript_command_gets_them_as_its_second_value() {
    let (deliver, received) = plugin_inbox();
    let source = r#"export default { commands: {
        set: (query, { level, device }) => __ilao.hud(`${query}/${level}/${device}`) } };"#;
    let manifest = serde_json::from_str(MANIFEST).unwrap();
    let plugin = TypeScriptPlugin::new(manifest, source.into(), deliver);
    let mut launcher = Harness::new(vec![Box::new(plugin)]).receiving_from(received);
    launcher.hotkey();
    launcher.type_text("vol 40");
    launcher.press(Key::Enter);
    launcher.wait_for_run_answer();

    assert!(launcher.effects().contains(&Effect::hud("vol/40/undefined")), "{:?}", launcher.effects());
}
