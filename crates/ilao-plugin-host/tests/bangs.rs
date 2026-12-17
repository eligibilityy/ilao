mod common;

use common::{launcher_with_builtins, wait_until};
use ilao_core::{Effect, Icon, Key, Shortcut, Symbol, protocol::FieldValue, testing::Harness};

fn type_bang(query: &str) -> Harness {
    let mut launcher = launcher_with_builtins();
    launcher.hotkey();
    launcher.type_text(query);
    launcher.wait_for_answer();
    launcher
}

fn run_selected(launcher: &mut Harness) {
    launcher.press(Key::Enter);
    launcher.wait_for_answer();
}

fn opened(launcher: &Harness) -> Vec<String> {
    let opened = launcher.effects().iter().filter_map(|e| match e {
        Effect::Open { target } => Some(target.clone()),
        _ => None,
    });
    opened.collect()
}

#[test]
fn a_bang_searches_its_site() {
    let mut launcher = type_bang("!yt lofi beats");
    assert_eq!(launcher.titles(), ["Search YouTube for lofi beats"]);

    run_selected(&mut launcher);

    assert_eq!(opened(&launcher), ["https://www.youtube.com/results?search_query=lofi%20beats"]);
    assert!(!launcher.screen().visible);
}

#[test]
fn a_bang_with_nothing_after_it_opens_the_site() {
    let mut launcher = type_bang("!gh ");
    assert_eq!(launcher.titles(), ["Open GitHub"]);

    run_selected(&mut launcher);

    assert_eq!(opened(&launcher), ["https://github.com"]);
}

#[test]
fn bang_names_ignore_case() {
    let launcher = type_bang("!YT lofi");

    assert_eq!(launcher.titles(), ["Search YouTube for lofi"]);
}

#[test]
fn an_unknown_bang_says_so_and_enter_does_nothing() {
    let mut launcher = type_bang("!zzz lofi");
    assert_eq!(launcher.titles(), ["No Bang !zzz"]);

    launcher.press(Key::Enter);

    assert_eq!(opened(&launcher), Vec::<String>::new());
    assert!(launcher.screen().visible);
}

#[test]
fn a_lone_bang_mark_lists_every_bang() {
    let launcher = type_bang("!");

    assert_eq!(
        launcher.titles(),
        ["Google", "DuckDuckGo", "YouTube", "GitHub", "Wikipedia", "Reddit", "Amazon", "Google Maps", "IMDb", "npm"]
    );
}

#[test]
fn before_the_space_bangs_are_suggested_and_tab_fills_one_in() {
    let mut launcher = type_bang("!y");
    assert_eq!(launcher.titles(), ["YouTube"]);

    launcher.press(Key::Tab);
    launcher.wait_for_answer();

    assert_eq!(launcher.screen().root_search().query, "!yt ");
    assert_eq!(launcher.titles(), ["Open YouTube"]);
}

#[test]
fn enter_on_a_suggestion_fills_it_in_too() {
    let mut launcher = type_bang("!gh");
    run_selected(&mut launcher);

    assert_eq!(launcher.screen().root_search().query, "!gh ");
    assert!(launcher.screen().visible);
}

#[test]
fn ctrl_enter_copies_the_url() {
    let mut launcher = type_bang("!w rust");

    launcher.press_shortcut(Shortcut::ctrl("Enter"));
    launcher.wait_for_answer();

    let copied: Vec<&Effect> =
        launcher.effects().iter().filter(|e| matches!(e, Effect::CopyToClipboard { .. })).collect();
    assert_eq!(
        copied,
        [&Effect::CopyToClipboard { text: "https://en.wikipedia.org/wiki/Special:Search?search=rust".into() }]
    );
}

#[test]
fn the_fallback_commands_end_every_root_search_search_google_first() {
    let mut launcher = launcher_with_builtins();
    launcher.hotkey();
    launcher.type_text("disc");
    wait_until(&mut launcher, |l| l.titles().last().is_some_and(|t| t.starts_with("Add Reminder")));
    let fallbacks = ["Search Google for disc", r#"Define "disc""#, r#"Save as Note "disc""#, r#"Add Reminder "disc""#];
    assert_eq!(launcher.titles(), [&["Discord"], &fallbacks[..]].concat());

    launcher.press(Key::Down);
    run_selected(&mut launcher);

    assert_eq!(opened(&launcher), ["https://www.google.com/search?q=disc"]);
}

#[test]
fn bang_searches_are_never_remembered() {
    let mut launcher = type_bang("!yt lofi");
    run_selected(&mut launcher);

    launcher.hotkey();

    assert_eq!(launcher.recent(), Vec::<String>::new());
}

fn manage_bangs(launcher: &mut Harness) {
    launcher.hotkey();
    launcher.type_text("bangs ");
    launcher.wait_for_answer();
}

fn in_form(launcher: &Harness) -> bool {
    launcher.screen().list().form.is_some()
}

fn add_bang(launcher: &mut Harness, keyword: &str, name: &str, url: &str) {
    launcher.press_shortcut(Shortcut::ctrl("N"));
    wait_until(launcher, in_form);
    launcher.fill("keyword", FieldValue::text(keyword));
    launcher.fill("name", FieldValue::text(name));
    launcher.fill("url", FieldValue::text(url));
    launcher.press_shortcut(Shortcut::ctrl("Enter"));
}

fn search_with_bang(launcher: &mut Harness, query: &str) {
    launcher.press(Key::Escape);
    launcher.type_over(query);
    launcher.wait_for_answer();
}

#[test]
fn a_bang_added_through_a_form_works_at_once() {
    let mut launcher = launcher_with_builtins();
    manage_bangs(&mut launcher);

    add_bang(&mut launcher, "mine", "My Wiki", "https://wiki.example/search?q={query}");
    wait_until(&mut launcher, |l| !in_form(l) && l.titles().contains(&"My Wiki".to_string()));
    search_with_bang(&mut launcher, "!mine lofi");
    assert_eq!(launcher.titles(), ["Search My Wiki for lofi"]);
    run_selected(&mut launcher);

    assert_eq!(opened(&launcher), ["https://wiki.example/search?q=lofi"]);
}

#[test]
fn a_bangs_url_needs_a_place_for_the_query() {
    let mut launcher = launcher_with_builtins();
    manage_bangs(&mut launcher);

    add_bang(&mut launcher, "mine", "My Wiki", "https://wiki.example/");
    wait_until(&mut launcher, |l| l.screen().list().form.as_ref().is_some_and(|f| f.fields[2].error.is_some()));

    let form = launcher.screen().list().form.clone().unwrap();
    assert_eq!(form.fields[2].error.as_deref(), Some("Put {query} where the search text goes"));
}

#[test]
fn a_bang_of_your_own_can_be_edited_and_removed() {
    let mut launcher = launcher_with_builtins();
    manage_bangs(&mut launcher);
    add_bang(&mut launcher, "mine", "My Wiki", "https://wiki.example/search?q={query}");
    wait_until(&mut launcher, |l| !in_form(l) && l.titles()[0] == "My Wiki");
    launcher.press(Key::Up);

    launcher.press(Key::Enter);
    wait_until(&mut launcher, in_form);
    launcher.fill("name", FieldValue::text("Our Wiki"));
    launcher.press_shortcut(Shortcut::ctrl("Enter"));
    wait_until(&mut launcher, |l| !in_form(l) && l.titles()[0] == "Our Wiki");
    launcher.press_shortcut(Shortcut::ctrl_shift("X"));
    launcher.press(Key::Enter);
    wait_until(&mut launcher, |l| l.titles()[0] != "Our Wiki");

    search_with_bang(&mut launcher, "!mine lofi");
    assert_eq!(launcher.titles(), ["No Bang !mine"]);
}

#[test]
fn bang_suggestions_are_ordinary_rows_not_answers() {
    let launcher = type_bang("!");

    let rows = launcher.screen().root_search().results.clone();
    assert!(!rows.is_empty());
    assert!(rows.iter().all(|r| !r.answer), "{:?}", rows.iter().map(|r| &r.title).collect::<Vec<_>>());
}

#[test]
fn a_bang_shows_its_sites_logo_on_a_tile_of_the_brand_colour() {
    let launcher = type_bang("!yt");

    let rows = launcher.screen().root_search().results.clone();
    let youtube = rows.iter().find(|r| r.title == "YouTube").expect("a YouTube row");
    match &youtube.icon {
        Some(Icon::Brand { path, color }) => {
            assert!(path.starts_with('M'), "{path}");
            assert_eq!(*color, "#ff0000".parse().unwrap());
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_bang_of_your_own_keeps_the_globe_even_when_it_reuses_a_built_in_name() {
    let mut launcher = launcher_with_builtins();
    manage_bangs(&mut launcher);
    add_bang(&mut launcher, "yt", "My Tube", "https://tube.example/?q={query}");
    wait_until(&mut launcher, |l| !in_form(l) && l.titles().contains(&"My Tube".to_string()));

    search_with_bang(&mut launcher, "!yt lofi");

    let globe = Icon::Symbol { symbol: Symbol::Globe, color: Some("#0b7285".parse().unwrap()), tile: None };
    assert_eq!(launcher.screen().root_search().results[0].icon, Some(globe));
}

fn search_selected(selected: Option<&str>) -> Harness {
    let mut launcher = launcher_with_builtins();
    launcher.hotkey();
    launcher.type_text("Search Google for Selected Text");
    launcher.settle();
    launcher.press(Key::Enter);
    launcher.selected_text(selected);
    launcher.settle();
    launcher
}

#[test]
fn the_selected_text_is_searched_on_google() {
    let launcher = search_selected(Some(" rust & tauri\n"));
    assert_eq!(opened(&launcher), ["https://www.google.com/search?q=rust%20%26%20tauri"]);
}

#[test]
fn with_nothing_selected_there_is_no_search() {
    let launcher = search_selected(None);
    assert_eq!(opened(&launcher), [""; 0]);
    assert!(launcher.effects().contains(&Effect::hud("No text selected")));
}
