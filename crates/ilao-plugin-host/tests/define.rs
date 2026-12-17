mod common;

use common::{FakeCatalog, FakeDesktop, FakeNetwork, NoFiles, START_MENU, plugin_inbox, wait_until};
use ilao_core::{Effect, Key, Layout, Toast, testing::Harness};
use ilao_plugin_host::builtin_plugins;

const SERENDIPITY: &str = "https://api.dictionaryapi.dev/api/v2/entries/en/serendipity";

const ENTRY: &str = r#"[{
    "word": "serendipity",
    "phonetic": "/ˌsɛɹ.ənˈdɪp.ɪ.ti/",
    "meanings": [
        { "partOfSpeech": "noun", "definitions": [
            { "definition": "A combination of events which have come together by chance to make a surprisingly good result.", "example": "It was pure serendipity that we met." },
            { "definition": "The faculty of making fortunate discoveries by accident." }
        ] },
        { "partOfSpeech": "adjective", "definitions": [{ "definition": "Serendipitous." }] }
    ]
}]"#;

fn launcher(network: &FakeNetwork) -> Harness {
    let (deliver, received) = plugin_inbox();
    let desktop = FakeDesktop::default().shared();
    let catalog = Box::new(FakeCatalog::with(START_MENU));
    let plugins = builtin_plugins(catalog, Box::new(NoFiles), desktop, network.shared(), deliver);
    let mut launcher = Harness::new(plugins).receiving_from(received);
    launcher.hotkey();
    launcher
}

fn type_word(launcher: &mut Harness, word: &str) {
    launcher.type_over("define ");
    launcher.wait_for_answer();
    launcher.type_over(&format!("define {word}"));
    launcher.wait_for_answer();
}

fn define(launcher: &mut Harness, word: &str) {
    type_word(launcher, word);
    press_enter_for_detail(launcher);
}

fn press_enter_for_detail(launcher: &mut Harness) {
    launcher.press(Key::Enter);
    wait_until(launcher, |l| l.screen().list().layout == Layout::Detail || l.screen().toast.is_some());
}

fn markdown(launcher: &Harness) -> String {
    let list = launcher.screen().list().clone();
    assert_eq!(list.layout, Layout::Detail);
    list.detail.expect("a Detail").markdown
}

#[test]
fn the_define_view_offers_to_define_what_is_typed() {
    let mut launcher = launcher(&FakeNetwork::default());

    type_word(&mut launcher, "serendipity");

    assert_eq!(launcher.titles(), [r#"Define "serendipity""#]);
}

#[test]
fn enter_shows_each_part_of_speech_with_numbered_meanings_and_examples() {
    let network = FakeNetwork::answering(SERENDIPITY, 200, ENTRY);
    let mut launcher = launcher(&network);

    define(&mut launcher, "serendipity");

    let shown = markdown(&launcher);
    for part in [
        "# serendipity",
        "/ˌsɛɹ.ənˈdɪp.ɪ.ti/",
        "## noun",
        "1. A combination of events which have come together by chance to make a surprisingly good result.",
        "It was pure serendipity that we met.",
        "2. The faculty of making fortunate discoveries by accident.",
        "## adjective",
        "1. Serendipitous.",
    ] {
        assert!(shown.contains(part), "{part} in:\n{shown}");
    }
    assert!(shown.find("## noun") < shown.find("## adjective"));
    assert_eq!(network.sent_to(), [SERENDIPITY]);
}

#[test]
fn the_first_definition_can_be_copied_and_the_word_opened_on_the_web() {
    let network = FakeNetwork::answering(SERENDIPITY, 200, ENTRY);
    let mut first = launcher(&network);
    define(&mut first, "serendipity");

    first.press(Key::Enter);
    first.wait_for_run_answer();

    let copied = "A combination of events which have come together by chance to make a surprisingly good result.";
    assert!(first.effects().contains(&Effect::CopyToClipboard { text: copied.into() }));

    let mut again = launcher(&network);
    define(&mut again, "serendipity");
    again.press_shortcut(ilao_core::Shortcut::ctrl("Enter"));
    again.wait_for_run_answer();

    assert!(again.effects().contains(&Effect::Open { target: "https://en.wiktionary.org/wiki/serendipity".into() }));
}

#[test]
fn a_word_with_no_definition_says_so() {
    let network = FakeNetwork::answering(
        "https://api.dictionaryapi.dev/api/v2/entries/en/xyzzy",
        404,
        r#"{ "title": "No Definitions Found" }"#,
    );
    let mut launcher = launcher(&network);

    define(&mut launcher, "xyzzy");

    assert!(markdown(&launcher).contains(r#"No definition for "xyzzy""#), "{}", markdown(&launcher));
}

#[test]
fn when_the_dictionary_cannot_be_reached_a_toast_says_so() {
    let network = FakeNetwork::default();
    network.fail(SERENDIPITY, "there is no network");
    let mut launcher = launcher(&network);

    define(&mut launcher, "serendipity");

    assert_eq!(launcher.screen().toast, Some(Toast::problem("Define failed", "Error: there is no network")));
}

#[test]
fn a_single_word_offers_define_as_a_fallback_command_that_opens_the_view() {
    let network = FakeNetwork::answering(SERENDIPITY, 200, ENTRY);
    let mut launcher = launcher(&network);

    launcher.type_text("serendipity");
    launcher.wait_for_every_answer();
    let titles = launcher.titles();
    let at = titles.iter().position(|t| t == r#"Define "serendipity""#).expect("the Fallback Command");
    for _ in 0..at {
        launcher.press(Key::Down);
    }
    launcher.press(Key::Enter);
    launcher.wait_for_answer();

    assert_eq!(launcher.titles(), [r#"Define "serendipity""#]);
    press_enter_for_detail(&mut launcher);
    assert!(markdown(&launcher).contains("## noun"));
}

#[test]
fn more_than_one_word_gets_no_define_fallback() {
    let mut launcher = launcher(&FakeNetwork::default());

    launcher.type_text("happy accident");
    launcher.wait_for_every_answer();

    assert!(!launcher.titles().iter().any(|t| t.starts_with("Define")), "{:?}", launcher.titles());
}

#[test]
fn a_dictionary_error_is_a_toast_not_a_missing_word() {
    let network = FakeNetwork::answering(SERENDIPITY, 503, "Service Unavailable");
    let mut launcher = launcher(&network);

    define(&mut launcher, "serendipity");

    assert_eq!(launcher.screen().toast, Some(Toast::problem("Define failed", "Error: the dictionary answered 503")));
}

fn open_with_selected(network: &FakeNetwork, selected: Option<&str>) -> Harness {
    let mut launcher = launcher(network);
    launcher.type_text("define");
    launcher.settle();
    assert_eq!(launcher.titles()[0], "Define Word");
    launcher.press(Key::Enter);
    launcher.selected_text(selected);
    launcher
}

#[test]
fn a_selected_word_goes_straight_to_its_meaning() {
    let network = FakeNetwork::answering(SERENDIPITY, 200, ENTRY);
    let mut launcher = open_with_selected(&network, Some(" serendipity, "));
    wait_until(&mut launcher, |l| l.screen().list().layout == Layout::Detail && !markdown(l).is_empty());
    assert!(markdown(&launcher).contains("## noun"));

    launcher.press(Key::Escape);
    assert_eq!(launcher.screen().root_search().query, "define");
    assert_eq!(network.sent_to(), [SERENDIPITY]);
}

#[test]
fn more_selected_words_fill_the_search_box() {
    let network = FakeNetwork::default();
    let mut launcher = open_with_selected(&network, Some("happy\r\naccident"));
    wait_until(&mut launcher, |l| l.titles() == [r#"Define "happy accident""#]);
    assert_eq!(launcher.screen().list().query, "happy accident");

    launcher.type_over("accident");
    launcher.settle();
    assert_eq!(launcher.titles(), [r#"Define "accident""#]);
    assert_eq!(network.sent_to(), [""; 0]);
}

#[test]
fn a_selected_word_that_cannot_be_looked_up_says_so() {
    let network = FakeNetwork::default();
    network.fail(SERENDIPITY, "there is no network");
    let mut launcher = open_with_selected(&network, Some("serendipity"));
    wait_until(&mut launcher, |l| l.screen().toast.is_some());
    assert_eq!(launcher.screen().toast, Some(Toast::problem("Define failed", "Error: there is no network")));
}

#[test]
fn with_nothing_selected_define_word_opens_empty() {
    let mut launcher = open_with_selected(&FakeNetwork::default(), None);
    launcher.settle();
    assert_eq!(launcher.titles(), ["Type a word to define"]);
}

#[test]
fn the_define_command_and_its_fallback_are_different_rows() {
    let mut launcher = launcher(&FakeNetwork::default());

    launcher.type_over("define");
    launcher.wait_for_every_answer();

    let ids: Vec<_> = launcher.screen().list().results.iter().map(|r| r.id.clone()).collect();
    let mut unique = ids.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), ids.len(), "{ids:?}");
}
