mod common;

use std::sync::{Arc, Mutex};

use common::{FakeCatalog, launcher_plus, launcher_with};
use ilao_core::{
    ActionPanel, Effect, Key, Shortcut,
    protocol::{
        ActionRun, ActionSpec, Answer, Manifest, Plugin, Ranking, ResultSpec, RootSearchAnswer, RootSearchQuery,
    },
    testing::Harness,
};

#[derive(Clone, Default)]
struct Notes(Arc<Mutex<Vec<String>>>);

impl Notes {
    fn ran(&self) -> Vec<String> {
        self.0.lock().unwrap().clone()
    }
}

impl Plugin for Notes {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: "notes".into(),
            name: "Notes".into(),
            commands: vec![],
            root_search: true,
            ..Manifest::default()
        }
    }

    fn root_search(&mut self, _query: &RootSearchQuery) -> RootSearchAnswer {
        RootSearchAnswer::Now(vec![ResultSpec {
            id: "groceries".into(),
            title: "Groceries".into(),
            subtitle: "Note".into(),
            icon: None,
            ranking: Ranking::ByTitle,
            actions: vec![
                ActionSpec::new("open", "Open Note"),
                ActionSpec::new("pin", "Pin Note"),
                ActionSpec::new("share", "Share Note").with_shortcut(Shortcut::alt("ArrowDown")),
                ActionSpec::new("delete", "Delete Note").with_shortcut(Shortcut::ctrl_shift("D")),
            ],
            completion: None,
            detail: None,
            search_terms: vec![],
            answer: false,
            conversion: None,
            done: false,
            accessories: vec![],
            section: None,
        }])
    }

    fn run_action(&mut self, run: &ActionRun) -> Answer {
        self.0.lock().unwrap().push(format!("{}: {}", run.result_id, run.action_id));
        Answer::Now(vec![])
    }
}

fn notes_open() -> (Harness, Notes) {
    let notes = Notes::default();
    let mut launcher = launcher_plus(vec![Box::new(notes.clone())]);
    launcher.hotkey();
    launcher.type_text("groceries");
    (launcher, notes)
}

#[test]
fn ctrl_enter_runs_the_secondary_action() {
    let (mut launcher, notes) = notes_open();

    launcher.press_shortcut(Shortcut::ctrl("Enter"));

    assert_eq!(notes.ran(), ["groceries: pin"]);
}

fn action_titles(launcher: &Harness) -> Vec<String> {
    panel(launcher).actions.into_iter().map(|a| a.title).collect()
}

fn panel(launcher: &Harness) -> ActionPanel {
    launcher.screen().action_panel.expect("the Action Panel is open")
}

#[test]
fn ctrl_k_opens_the_action_panel_listing_every_action_with_its_shortcut() {
    let (mut launcher, _) = notes_open();

    launcher.press_shortcut(Shortcut::ctrl("K"));

    let listed: Vec<(String, Option<Shortcut>)> =
        panel(&launcher).actions.into_iter().map(|a| (a.title, a.shortcut)).collect();
    assert_eq!(
        listed,
        [
            ("Open Note".to_string(), Some(Shortcut::plain("Enter"))),
            ("Pin Note".to_string(), Some(Shortcut::ctrl("Enter"))),
            ("Share Note".to_string(), None),
            ("Delete Note".to_string(), Some(Shortcut::ctrl_shift("D"))),
            ("Add to Favorites".to_string(), Some(Shortcut::ctrl_shift("F"))),
            ("Settings".to_string(), Some(Shortcut::ctrl(","))),
        ]
    );
    assert!(launcher.screen().visible);
}

#[test]
fn enter_in_the_action_panel_runs_the_chosen_action() {
    let (mut launcher, notes) = notes_open();
    launcher.press_shortcut(Shortcut::ctrl("K"));

    launcher.press(Key::Down);
    launcher.press(Key::Down);
    launcher.press(Key::Enter);

    assert_eq!(notes.ran(), ["groceries: share"]);
    assert_eq!(launcher.screen().action_panel, None);
}

#[test]
fn typing_filters_the_action_panel_and_enter_runs_the_match() {
    let (mut launcher, notes) = notes_open();
    launcher.press_shortcut(Shortcut::ctrl("K"));

    launcher.type_text("del");

    assert_eq!(action_titles(&launcher), ["Delete Note"]);
    assert_eq!(launcher.screen().root_search().query, "groceries");
    launcher.press(Key::Enter);
    assert_eq!(notes.ran(), ["groceries: delete"]);
}

#[test]
fn esc_closes_the_action_panel_and_keeps_the_launcher_open() {
    let (mut launcher, notes) = notes_open();
    launcher.press_shortcut(Shortcut::ctrl("K"));

    launcher.press(Key::Escape);

    assert_eq!(launcher.screen().action_panel, None);
    assert!(launcher.screen().visible);
    assert_eq!(launcher.screen().root_search().query, "groceries");
    assert_eq!(notes.ran(), Vec::<String>::new());
}

#[test]
fn ctrl_k_again_closes_the_action_panel() {
    let (mut launcher, _) = notes_open();
    launcher.press_shortcut(Shortcut::ctrl("K"));

    launcher.press_shortcut(Shortcut::ctrl("K"));

    assert_eq!(launcher.screen().action_panel, None);
    assert!(launcher.screen().visible);
}

#[test]
fn an_actions_shortcut_runs_it_without_opening_the_panel() {
    let (mut launcher, notes) = notes_open();

    launcher.press_shortcut(Shortcut::ctrl_shift("D"));

    assert_eq!(notes.ran(), ["groceries: delete"]);
}

#[test]
fn the_action_panel_is_closed_when_the_launcher_opens_again() {
    let (mut launcher, _) = notes_open();
    launcher.press_shortcut(Shortcut::ctrl("K"));

    launcher.lose_focus();
    launcher.hotkey();

    assert_eq!(launcher.screen().action_panel, None);
}

fn apps_open(query: &str) -> Harness {
    let catalog = FakeCatalog::with(&["Discord"]);
    catalog.install_store_app("Spotify");
    let mut launcher = launcher_with(catalog);
    launcher.hotkey();
    launcher.type_text(query);
    launcher
}

fn effects_of(launcher: &mut Harness, what: impl FnOnce(&mut Harness)) -> Vec<Effect> {
    let before = launcher.effects().len();
    what(launcher);
    let effects = launcher.effects()[before..].iter().cloned();
    effects.filter(|e| !matches!(e, Effect::SaveFrecency(_))).collect()
}

#[test]
fn an_app_offers_open_run_as_administrator_open_file_location_and_copy_path() {
    let mut launcher = apps_open("discord");

    launcher.press_shortcut(Shortcut::ctrl("K"));

    assert_eq!(
        action_titles(&launcher),
        ["Open", "Run as Administrator", "Open File Location", "Copy Path", "Add to Favorites", "Settings"]
    );
}

#[test]
fn ctrl_enter_runs_an_app_as_administrator() {
    let mut launcher = apps_open("discord");

    let effects = effects_of(&mut launcher, |l| l.press_shortcut(Shortcut::ctrl("Enter")));

    assert_eq!(
        effects,
        [Effect::LaunchAppAsAdministrator { id: "discord.app".into() }, Effect::Hide { give_focus_back: false }]
    );
}

#[test]
fn open_file_location_shows_the_app_in_explorer() {
    let mut launcher = apps_open("discord");

    let effects = effects_of(&mut launcher, |l| l.press_shortcut(Shortcut::ctrl_shift("L")));

    assert_eq!(
        effects,
        [
            Effect::ShowInExplorer { path: r"C:\Program Files\Discord\Discord.exe".into() },
            Effect::Hide { give_focus_back: false }
        ]
    );
}

#[test]
fn copy_path_copies_where_the_app_is_installed() {
    let mut launcher = apps_open("discord");

    let effects = effects_of(&mut launcher, |l| l.press_shortcut(Shortcut::ctrl_shift("C")));

    assert_eq!(
        effects,
        [
            Effect::CopyToClipboard { text: r"C:\Program Files\Discord\Discord.exe".into() },
            Effect::Hide { give_focus_back: true },
            Effect::hud("Copied to Clipboard"),
        ]
    );
}

#[test]
fn a_store_app_can_only_be_opened() {
    let mut launcher = apps_open("spotify");

    launcher.press_shortcut(Shortcut::ctrl("K"));

    assert_eq!(action_titles(&launcher), ["Open", "Add to Favorites", "Settings"]);
}

#[test]
fn running_any_action_counts_as_picking_the_result() {
    let mut launcher = apps_open("discord");
    launcher.press_shortcut(Shortcut::ctrl_shift("C"));

    launcher.hotkey();

    assert_eq!(launcher.recent(), ["Discord"]);
}

#[test]
fn changing_the_query_closes_the_action_panel() {
    let (mut launcher, _) = notes_open();
    launcher.press_shortcut(Shortcut::ctrl("K"));

    launcher.type_in_search_box(" list");

    assert_eq!(launcher.screen().action_panel, None);
}

#[test]
fn the_screen_says_which_keys_open_the_action_panel() {
    let (launcher, _) = notes_open();

    assert_eq!(launcher.screen().action_panel_shortcut, Shortcut::ctrl("K"));
}

#[test]
fn the_screen_names_what_enter_does_to_the_selected_result() {
    let (mut launcher, _) = notes_open();

    assert_eq!(launcher.screen().root_search().primary_action.as_deref(), Some("Open Note"));
    launcher.type_over("zzz");
    assert_eq!(launcher.screen().root_search().primary_action, None);
}

#[test]
fn an_action_cant_take_the_keys_that_move_the_selection() {
    let (mut launcher, notes) = notes_open();

    launcher.press_shortcut(Shortcut::alt("ArrowDown"));
    assert_eq!(notes.ran(), Vec::<String>::new());

    launcher.press_shortcut(Shortcut::ctrl("K"));
    let panel = launcher.screen().action_panel.expect("an open Action Panel");
    assert_eq!(panel.actions.iter().find(|a| a.id == "share").expect("Share Note").shortcut, None);
}
