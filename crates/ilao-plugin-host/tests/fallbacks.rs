mod common;

use std::sync::{Arc, Mutex};

use common::launcher_plus;
use ilao_core::{
    Key,
    protocol::{Answer, CommandRun, FallbackSpec, Manifest, Plugin, Request},
    testing::Harness,
};

#[derive(Clone, Default)]
struct WebSearch(Arc<Mutex<Vec<String>>>);

impl Plugin for WebSearch {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: "web".into(),
            name: "Web Search".into(),
            fallbacks: vec![FallbackSpec {
                id: "search".into(),
                title: "Search the Web for {query}".into(),
                icon: None,
                single_word: false,
            }],
            ..Manifest::default()
        }
    }

    fn run_command(&mut self, run: &CommandRun) -> Answer {
        self.0.lock().unwrap().push(format!("{}: {}", run.command_id, run.query));
        Answer::Now(vec![Request::Open { target: format!("https://search.example/?q={}", run.query) }])
    }
}

fn launcher_with(web: &WebSearch) -> Harness {
    let mut launcher = launcher_plus(vec![Box::new(web.clone())]);
    launcher.hotkey();
    launcher
}

#[test]
fn fallback_commands_end_root_search_for_any_query() {
    let web = WebSearch::default();
    let mut launcher = launcher_with(&web);

    launcher.type_text("disc");
    assert_eq!(launcher.titles(), ["Discord", "Search the Web for disc"]);

    launcher.type_over("zzqx");
    assert_eq!(launcher.titles(), ["Search the Web for zzqx"]);
}

#[test]
fn an_empty_root_search_has_no_fallback_commands() {
    let web = WebSearch::default();
    let launcher = launcher_with(&web);

    assert!(!launcher.titles().iter().any(|t| t.starts_with("Search the Web")));
}

#[test]
fn spaces_alone_get_no_fallback_commands() {
    let web = WebSearch::default();
    let mut launcher = launcher_with(&web);
    launcher.hotkey();
    launcher.type_text("  ");

    assert!(!launcher.titles().iter().any(|t| t.starts_with("Search the Web")));
}

#[test]
fn a_fallback_command_runs_with_the_whole_query() {
    let web = WebSearch::default();
    let mut launcher = launcher_with(&web);

    launcher.type_text("lofi beats");
    launcher.press(Key::Down);
    launcher.press(Key::Enter);

    assert_eq!(*web.0.lock().unwrap(), ["search: lofi beats"]);
}

#[test]
fn fallback_commands_are_never_remembered() {
    let web = WebSearch::default();
    let mut launcher = launcher_with(&web);
    launcher.type_text("zzqx");
    launcher.press(Key::Enter);

    launcher.hotkey();
    assert!(!launcher.titles().iter().any(|t| t.starts_with("Search the Web")));
}
