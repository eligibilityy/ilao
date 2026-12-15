mod common;

use std::sync::{Arc, Mutex};

use common::{FakeCatalog, START_MENU, launcher_plus};
use ilao_core::{
    Effect, Key, ROOT_SEARCH_DEADLINE,
    protocol::{ActionSpec, Manifest, Plugin, QueryId, Ranking, ResultSpec, RootSearchAnswer, RootSearchQuery},
    testing::Harness,
};
use ilao_plugin_host::rust_plugins;

#[derive(Clone, Default)]
struct SlowPlugin(Arc<Mutex<Asked>>);

#[derive(Default)]
struct Asked {
    queries: Vec<QueryId>,
    cancelled: Vec<QueryId>,
}

impl SlowPlugin {
    fn last_query(&self) -> QueryId {
        *self.0.lock().unwrap().queries.last().expect("was asked")
    }

    fn was_asked(&self) -> bool {
        !self.0.lock().unwrap().queries.is_empty()
    }

    fn cancelled(&self) -> Vec<QueryId> {
        self.0.lock().unwrap().cancelled.clone()
    }
}

impl Plugin for SlowPlugin {
    fn manifest(&self) -> Manifest {
        Manifest { id: "slow".into(), name: "Slow".into(), commands: vec![], root_search: true, ..Manifest::default() }
    }

    fn root_search(&mut self, query: &RootSearchQuery) -> RootSearchAnswer {
        self.0.lock().unwrap().queries.push(query.id);
        RootSearchAnswer::Later
    }

    fn cancel_root_search(&mut self, query: QueryId) {
        self.0.lock().unwrap().cancelled.push(query);
    }
}

fn launcher_with_slow(slow: &SlowPlugin) -> Harness {
    launcher_plus(vec![Box::new(slow.clone())])
}

fn result(title: &str) -> ResultSpec {
    ResultSpec {
        id: title.to_lowercase(),
        title: title.into(),
        subtitle: "Slow".into(),
        icon: None,
        ranking: Ranking::ByTitle,
        actions: vec![ActionSpec::new("open", "Open")],
        completion: None,
        detail: None,
        search_terms: vec![],
        answer: false,
        conversion: None,
        done: false,
        accessories: vec![],
        section: None,
    }
}

#[test]
fn a_slow_plugin_does_not_hold_back_other_results_past_the_deadline() {
    let slow = SlowPlugin::default();
    let mut launcher = launcher_with_slow(&slow);
    launcher.hotkey();

    launcher.type_text("disc");
    launcher.advance(ROOT_SEARCH_DEADLINE);

    assert_eq!(launcher.titles(), ["Discord"]);
    assert!(slow.was_asked());
}

#[test]
fn late_results_go_below_the_selection_without_moving_it() {
    let slow = SlowPlugin::default();
    let mut launcher = launcher_with_slow(&slow);
    launcher.hotkey();
    launcher.type_text("v");
    launcher.advance(ROOT_SEARCH_DEADLINE);
    let before = launcher.titles();
    launcher.press(Key::Down);

    launcher.deliver("slow", slow.last_query(), vec![result("V")]);

    let screen = launcher.screen();
    let root = screen.root_search();
    assert_eq!(root.selected, Some(1));
    assert_eq!(launcher.titles()[..=1], before[..=1]);
    assert!(launcher.titles()[2..].contains(&"V".to_string()));
}

#[test]
fn results_that_arrive_in_time_are_ranked_with_the_rest() {
    let slow = SlowPlugin::default();
    let mut launcher = launcher_with_slow(&slow);
    launcher.hotkey();
    launcher.type_text("v");

    launcher.deliver("slow", slow.last_query(), vec![result("V")]);

    assert_eq!(launcher.titles()[0], "V");
}

#[test]
fn typing_again_cancels_the_previous_query_and_its_results_never_appear() {
    let slow = SlowPlugin::default();
    let mut launcher = launcher_with_slow(&slow);
    launcher.hotkey();
    launcher.type_text("d");
    let first = slow.last_query();

    launcher.type_text("i");
    launcher.deliver("slow", first, vec![result("Did")]);
    launcher.advance(ROOT_SEARCH_DEADLINE);

    assert!(slow.cancelled().contains(&first));
    assert!(!launcher.titles().contains(&"Did".to_string()));
}

#[test]
fn enter_while_plugins_are_still_answering_runs_the_new_querys_top_result() {
    let slow = SlowPlugin::default();
    let mut launcher = launcher_with_slow(&slow);
    launcher.hotkey();
    launcher.type_text("v");
    launcher.advance(ROOT_SEARCH_DEADLINE);
    assert_ne!(launcher.titles()[0], "VLC media player");

    launcher.type_text("l");
    launcher.press(Key::Enter);

    let launched: Vec<&Effect> = launcher.effects().iter().filter(|e| matches!(e, Effect::LaunchApp { .. })).collect();
    assert_eq!(launched, [&Effect::LaunchApp { id: "vlc-media-player.app".into() }]);
}

#[test]
fn a_slow_plugins_result_stays_in_recently_used() {
    let slow = SlowPlugin::default();
    let mut launcher = launcher_with_slow(&slow);
    launcher.hotkey();
    launcher.type_text("v");
    launcher.deliver("slow", slow.last_query(), vec![result("V")]);
    launcher.press(Key::Enter);
    launcher.press(Key::Escape);

    launcher.hotkey();

    assert_eq!(launcher.recent(), ["V"]);
}

#[test]
fn a_slow_plugins_result_stays_in_recently_used_after_a_restart() {
    let slow = SlowPlugin::default();
    let mut launcher = launcher_with_slow(&slow);
    launcher.hotkey();
    launcher.type_text("v");
    launcher.deliver("slow", slow.last_query(), vec![result("V")]);
    launcher.press(Key::Enter);
    launcher.press(Key::Escape);

    let mut plugins = rust_plugins(Box::new(FakeCatalog::with(START_MENU)));
    plugins.push(Box::new(slow.clone()));
    let mut launcher = launcher.restart(plugins);
    launcher.hotkey();

    assert_eq!(launcher.recent(), ["V"]);
}

#[test]
fn hiding_cancels_queries_still_in_flight() {
    let slow = SlowPlugin::default();
    let mut launcher = launcher_with_slow(&slow);
    launcher.hotkey();
    launcher.type_text("v");
    let query = slow.last_query();

    launcher.press(Key::Escape);

    assert!(slow.cancelled().contains(&query));
}

#[test]
fn reopening_finds_the_selected_result_again_when_its_plugin_answers_late() {
    let slow = SlowPlugin::default();
    let mut launcher = launcher_with_slow(&slow);
    launcher.hotkey();
    launcher.type_text("v");
    launcher.deliver("slow", slow.last_query(), vec![result("V")]);
    assert_eq!(launcher.titles()[0], "V");
    launcher.press(Key::Escape);

    launcher.hotkey();
    launcher.advance(ROOT_SEARCH_DEADLINE);
    launcher.deliver("slow", slow.last_query(), vec![result("V")]);

    let root = launcher.screen().root_search().clone();
    assert_eq!(root.results[root.selected.unwrap()].title, "V");
}

#[test]
fn a_late_answer_after_reopening_never_moves_a_selection_the_person_moved() {
    let slow = SlowPlugin::default();
    let mut launcher = launcher_with_slow(&slow);
    launcher.hotkey();
    launcher.type_text("v");
    launcher.deliver("slow", slow.last_query(), vec![result("V")]);
    launcher.press(Key::Escape);

    launcher.hotkey();
    launcher.advance(ROOT_SEARCH_DEADLINE);
    launcher.press(Key::Down);
    let chosen = launcher.titles()[1].clone();
    launcher.deliver("slow", slow.last_query(), vec![result("V")]);

    let root = launcher.screen().root_search().clone();
    assert_eq!(root.results[root.selected.unwrap()].title, chosen);
}
