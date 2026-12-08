mod common;

use common::{FakeCatalog, launcher, launcher_plus, launcher_with};
use spotlight_core::{
    protocol::{
        CommandSpec, FallbackSpec, Manifest, Plugin, ResultSpec, RootSearchAnswer, RootSearchQuery, ViewAnswer,
        ViewQuery, ViewSpec,
    },
    testing::Harness,
};

fn label_of(launcher: &Harness, title: &str) -> Option<String> {
    let list = launcher.screen().list().clone();
    list.results.into_iter().find(|r| r.title == title).expect("the row is shown").source
}

struct Photos;

impl Plugin for Photos {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: "photos".into(),
            name: "Photo Library".into(),
            commands: vec![CommandSpec::new("browse", "Browse Photos").view("photos")],
            fallbacks: vec![FallbackSpec {
                id: "find".into(),
                title: "Find Photos of {query}".into(),
                icon: None,
                single_word: false,
            }],
            root_search: true,
            ..Manifest::default()
        }
    }

    fn root_search(&mut self, _query: &RootSearchQuery) -> RootSearchAnswer {
        RootSearchAnswer::Now(vec![ResultSpec::new("sunset", "Sunset")])
    }

    fn view_results(&mut self, _query: &ViewQuery) -> ViewAnswer {
        ViewAnswer::Now(ViewSpec { results: vec![ResultSpec::new("beach", "Beach")], ..ViewSpec::default() })
    }
}

#[test]
fn a_command_is_labelled_command() {
    let mut launcher = launcher();
    launcher.hotkey();

    launcher.type_text("quit");

    assert_eq!(label_of(&launcher, "Quit Spotlight").as_deref(), Some("Command"));
}

#[test]
fn an_app_is_labelled_apps() {
    let mut launcher = launcher_with(FakeCatalog::with(&["Paint"]));
    launcher.hotkey();

    launcher.type_text("paint");

    assert_eq!(label_of(&launcher, "Paint").as_deref(), Some("Apps"));
}

#[test]
fn a_plugin_result_is_labelled_with_its_plugin_name() {
    let mut launcher = launcher_plus(vec![Box::new(Photos)]);
    launcher.hotkey();

    launcher.type_text("sunset");

    assert_eq!(label_of(&launcher, "Sunset").as_deref(), Some("Photo Library"));
}

#[test]
fn a_fallback_command_is_labelled_command() {
    let mut launcher = launcher_plus(vec![Box::new(Photos)]);
    launcher.hotkey();

    launcher.type_text("cats");

    assert_eq!(label_of(&launcher, "Find Photos of cats").as_deref(), Some("Command"));
}

#[test]
fn an_empty_root_search_has_no_labels() {
    let mut launcher = launcher_plus(vec![Box::new(Photos)]);

    launcher.hotkey();

    let list = launcher.screen().root_search().clone();
    assert!(!list.results.is_empty());
    assert!(list.results.iter().all(|r| r.source.is_none()));
}

#[test]
fn rows_inside_a_command_view_have_no_labels() {
    let mut launcher = launcher_plus(vec![Box::new(Photos)]);
    launcher.hotkey();

    launcher.type_text("photos ");
    launcher.type_over("b");

    assert_eq!(label_of(&launcher, "Beach"), None);
}
