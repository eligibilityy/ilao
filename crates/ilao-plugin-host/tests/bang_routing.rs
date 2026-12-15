mod common;

use std::sync::{Arc, Mutex};

use common::launcher_plus;
use ilao_core::{
    Effect, Key, ROOT_SEARCH_DEADLINE,
    protocol::{
        ActionRun, ActionSpec, Answer, FallbackSpec, Manifest, Plugin, QueryId, Ranking, Request, ResultSpec,
        RootSearchAnswer, RootSearchQuery,
    },
    testing::Harness,
};

#[derive(Clone, Default)]
struct Bangs(Arc<Mutex<Vec<(QueryId, String)>>>);

impl Bangs {
    fn last_query(&self) -> QueryId {
        self.0.lock().unwrap().last().expect("was asked").0
    }

    fn asked(&self) -> Vec<String> {
        self.0.lock().unwrap().iter().map(|(_, text)| text.clone()).collect()
    }
}

impl Plugin for Bangs {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: "bangs".into(),
            name: "Bangs".into(),
            bangs: true,
            fallbacks: vec![FallbackSpec {
                id: "google".into(),
                title: "Search Google for {query}".into(),
                icon: None,
                single_word: false,
            }],
            ..Manifest::default()
        }
    }

    fn root_search(&mut self, query: &RootSearchQuery) -> RootSearchAnswer {
        self.0.lock().unwrap().push((query.id, query.text.clone()));
        RootSearchAnswer::Later
    }

    fn run_action(&mut self, run: &ActionRun) -> Answer {
        Answer::Now(match run.result_id.strip_prefix("suggest:") {
            Some(bang) => vec![Request::SetQuery { text: format!("{bang} ") }],
            None => vec![Request::Open { target: format!("https://{}", run.result_id) }],
        })
    }
}

fn search(site: &str) -> ResultSpec {
    ResultSpec {
        id: site.into(),
        title: format!("Search {site}"),
        subtitle: String::new(),
        icon: None,
        ranking: Ranking::FromQuery,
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

fn suggestion(bang: &str) -> ResultSpec {
    ResultSpec {
        id: format!("suggest:{bang}"),
        title: bang.into(),
        subtitle: String::new(),
        icon: None,
        ranking: Ranking::FromQuery,
        actions: vec![ActionSpec::new("use", "Use Bang")],
        completion: Some(format!("{bang} ")),
        detail: None,
        search_terms: vec![],
        answer: false,
        conversion: None,
        done: false,
        accessories: vec![],
        section: None,
    }
}

fn launcher_with(bangs: &Bangs) -> Harness {
    let mut launcher = launcher_plus(vec![Box::new(bangs.clone())]);
    launcher.hotkey();
    launcher
}

fn opened(launcher: &Harness) -> Vec<String> {
    let opened = launcher.effects().iter().filter_map(|e| match e {
        Effect::Open { target } => Some(target.clone()),
        _ => None,
    });
    opened.collect()
}

#[test]
fn a_bang_query_goes_only_to_the_plugin_that_handles_bangs() {
    let bangs = Bangs::default();
    let mut launcher = launcher_with(&bangs);

    launcher.type_text("!disc");
    launcher.advance(ROOT_SEARCH_DEADLINE);
    assert_eq!(launcher.titles(), Vec::<String>::new());

    launcher.deliver("bangs", bangs.last_query(), vec![search("discord.com")]);
    assert_eq!(launcher.titles(), ["Search discord.com"]);
    assert_eq!(bangs.asked(), ["!disc"]);
}

#[test]
fn other_queries_never_reach_the_plugin_that_handles_bangs() {
    let bangs = Bangs::default();
    let mut launcher = launcher_with(&bangs);

    launcher.type_text("disc");

    assert_eq!(launcher.titles(), ["Discord", "Search Google for disc"]);
    assert_eq!(bangs.asked(), Vec::<String>::new());
}

#[test]
fn enter_before_the_bang_answer_runs_it_once_it_arrives() {
    let bangs = Bangs::default();
    let mut launcher = launcher_with(&bangs);
    launcher.type_text("!yt lofi");

    launcher.press(Key::Enter);
    assert_eq!(opened(&launcher), Vec::<String>::new());

    launcher.deliver("bangs", bangs.last_query(), vec![search("youtube.com")]);
    assert_eq!(opened(&launcher), ["https://youtube.com"]);
}

#[test]
fn changing_the_query_drops_a_held_enter() {
    let bangs = Bangs::default();
    let mut launcher = launcher_with(&bangs);
    launcher.type_text("!yt lofi");
    let first = bangs.last_query();
    launcher.press(Key::Enter);

    launcher.type_text("!");
    launcher.deliver("bangs", first, vec![search("youtube.com")]);
    launcher.deliver("bangs", bangs.last_query(), vec![search("youtube.com")]);

    assert_eq!(opened(&launcher), Vec::<String>::new());
    assert_eq!(launcher.titles(), ["Search youtube.com"]);
}

#[test]
fn tab_fills_in_the_selected_results_completion() {
    let bangs = Bangs::default();
    let mut launcher = launcher_with(&bangs);
    launcher.type_text("!y");
    launcher.deliver("bangs", bangs.last_query(), vec![suggestion("!yt")]);

    launcher.press(Key::Tab);

    assert_eq!(launcher.screen().root_search().query, "!yt ");
    assert_eq!(bangs.asked(), ["!y", "!yt "]);
}

#[test]
fn an_action_can_change_the_query_and_keep_the_launcher_open() {
    let bangs = Bangs::default();
    let mut launcher = launcher_with(&bangs);
    launcher.type_text("!y");
    launcher.deliver("bangs", bangs.last_query(), vec![suggestion("!yt")]);

    launcher.press(Key::Enter);

    assert_eq!(launcher.screen().root_search().query, "!yt ");
    assert!(launcher.screen().visible);
}

#[test]
fn while_the_bang_answer_is_on_its_way_nothing_else_is_shown() {
    let bangs = Bangs::default();
    let mut launcher = launcher_with(&bangs);
    launcher.type_text("disc");
    assert_eq!(launcher.titles(), ["Discord", "Search Google for disc"]);

    launcher.type_over("!disc");

    assert_eq!(launcher.titles(), Vec::<String>::new());
}
