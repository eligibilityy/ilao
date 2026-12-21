mod common;

use common::launcher;
use ilao_core::{Accessory, Appearance, Effect, Key, Layout, Shortcut, Target, testing::Harness, theme};
use serde_json::{Value, json};

fn entry(id: &str, name: &str, accent: &str) -> Value {
    json!({
        "id": id, "name": name, "description": format!("{name} colors."), "author": "someone", "license": "MIT",
        "updated": "2026-12-21T03:55:33.000Z", "needs": "0.1.0", "readme": null,
        "theme": { "name": name, "appearance": "dark", "colors": { "accent": accent } },
    })
}

fn catalogue(published: &str, themes: Vec<Value>) -> String {
    json!({ "format": 1, "published": published, "plugins": [], "themes": themes, "removed": [] }).to_string()
}

fn two() -> Vec<Value> {
    vec![entry("dracula", "Dracula", "#bd93f9"), entry("everforest", "Everforest", "#a7c080")]
}

fn started() -> Harness {
    let mut launcher = launcher();
    launcher.no_settings_file();
    launcher.windows_appearance(Appearance::Dark);
    launcher.themes_folder(&theme::SHIPPED);
    launcher.store_files(None, None);
    launcher.hotkey();
    launcher
}

fn open(launcher: &mut Harness) {
    launcher.type_over("store");
    launcher.press(Key::Enter);
}

fn in_store(themes: Vec<Value>) -> Harness {
    let mut launcher = started();
    open(&mut launcher);
    launcher.unsigned_catalogue(&catalogue("2026-12-21", themes));
    launcher
}

fn choose(launcher: &mut Harness, filter: &str) {
    launcher.press_shortcut(Shortcut::ctrl("P"));
    launcher.type_text(filter);
    launcher.press(Key::Enter);
}

fn act(launcher: &mut Harness, action: &str) {
    launcher.press_shortcut(Shortcut::ctrl("K"));
    launcher.type_text(action);
    launcher.press(Key::Enter);
}

fn offered(launcher: &mut Harness) -> Vec<String> {
    launcher.press_shortcut(Shortcut::ctrl("K"));
    let actions = launcher.screen().action_panel.expect("the panel").actions;
    launcher.press(Key::Escape);
    actions.into_iter().map(|a| a.title).collect()
}

fn tag(launcher: &Harness, at: usize) -> Option<String> {
    let accessories = launcher.screen().list().results[at].accessories.clone();
    accessories.into_iter().find_map(|a| if let Accessory::Tag { text, .. } = a { Some(text) } else { None })
}

fn accent(launcher: &Harness) -> String {
    launcher.screen().theme.colors.accent
}

fn toast(launcher: &Harness) -> String {
    launcher.screen().toast.map(|t| t.title).unwrap_or_default()
}

fn written(launcher: &Harness) -> Vec<(String, String)> {
    let saved = launcher.effects().iter().filter_map(|e| match e {
        Effect::SaveTheme { file, text } => Some((file.clone(), text.clone())),
        _ => None,
    });
    saved.collect()
}

fn fetches(launcher: &Harness) -> usize {
    launcher.effects().iter().filter(|e| **e == Effect::FetchCatalogue).count()
}

fn installed_file(launcher: &Harness) -> Option<String> {
    launcher.effects().iter().rev().find_map(|e| match e {
        Effect::SaveInstalled { text } => Some(text.clone()),
        _ => None,
    })
}

#[test]
fn opening_it_fetches_the_catalogue_and_shows_cards_beside_a_detail() {
    let mut launcher = started();
    assert_eq!(fetches(&launcher), 0, "nothing is fetched before it's opened");
    open(&mut launcher);
    assert_eq!(fetches(&launcher), 1);
    let screen = launcher.screen();
    assert!(screen.wide);
    assert_eq!(screen.list().empty, None, "it's still loading");

    launcher.unsigned_catalogue(&catalogue("2026-12-21", two()));

    let screen = launcher.screen();
    let list = screen.list();
    assert_eq!(launcher.titles(), ["Dracula", "Everforest"]);
    assert_eq!(list.layout, Layout::Grid { columns: 2 });
    assert_eq!(list.primary_action.as_deref(), Some("Install and Use"));
    let shelves = list.shelves.clone().unwrap();
    assert_eq!(shelves.previews[0].as_ref().unwrap().accent, "#bd93f9");
    assert_eq!(shelves.notice, None);
    let detail = list.detail.clone().unwrap();
    assert!(detail.markdown.starts_with("# Dracula\n\nDracula colors."), "{}", detail.markdown);
    let metadata: Vec<_> = detail.metadata.iter().map(|m| (m.label.as_str(), m.text.as_str())).collect();
    assert_eq!(metadata, [("Author", "someone"), ("Mode", "Dark"), ("Updated", "21 Dec 2026"), ("License", "MIT")]);

    launcher.press(Key::Right);
    assert_eq!(launcher.screen().list().selected, Some(1));
    launcher.press(Key::Escape);
    assert!(!launcher.screen().wide);
}

#[test]
fn it_finds_themes_by_name_and_author() {
    let mut launcher = in_store(two());
    launcher.type_text("ever");
    assert_eq!(launcher.titles(), ["Everforest"]);
    launcher.type_over("someone");
    assert_eq!(launcher.titles().len(), 2);
    launcher.type_over("zzz");
    assert_eq!(launcher.screen().list().empty.clone().unwrap().title, "Nothing Found");
}

#[test]
fn themes_are_tried_on_only_under_the_themes_filter() {
    let mut launcher = in_store(two());
    let own = accent(&launcher);
    launcher.press(Key::Right);
    assert_eq!(accent(&launcher), own);

    choose(&mut launcher, "Themes");
    assert_eq!(accent(&launcher), "#bd93f9");
    launcher.press(Key::Right);
    assert_eq!(accent(&launcher), "#a7c080");
    assert_eq!(launcher.saved_settings(), None);

    launcher.press(Key::Escape);
    assert_eq!(accent(&launcher), own);
    open(&mut launcher);
    assert_eq!(accent(&launcher), own, "it opens on All again");
}

#[test]
fn installing_writes_the_theme_and_uses_it() {
    let mut launcher = in_store(two());
    launcher.press(Key::Enter);

    let (file, text) = written(&launcher).pop().unwrap();
    assert_eq!(file, "dracula.json");
    assert!(theme::from_file(&text).is_ok());
    assert_eq!(launcher.saved_settings().unwrap().theme.as_deref(), Some("dracula"));
    assert_eq!(accent(&launcher), "#bd93f9");
    assert_eq!(toast(&launcher), "Dracula installed");
    assert!(launcher.screen().visible);
    assert_eq!(tag(&launcher, 0).as_deref(), Some("Installed"));
    assert_eq!(launcher.screen().list().primary_action.as_deref(), Some("Use Theme"));

    choose(&mut launcher, "Installed");
    assert_eq!(launcher.titles(), ["Dracula"]);
}

#[test]
fn uninstalling_asks_first_and_goes_back_to_following_windows() {
    let mut launcher = in_store(two());
    let own = accent(&launcher);
    launcher.press(Key::Enter);
    act(&mut launcher, "Uninstall");
    assert_eq!(launcher.screen().confirmation.clone().unwrap().title, "Uninstall Dracula?");
    launcher.press(Key::Escape);
    assert_eq!(tag(&launcher, 0).as_deref(), Some("Installed"));

    act(&mut launcher, "Uninstall");
    launcher.click(Target::Confirm);
    assert!(launcher.effects().contains(&Effect::DeleteTheme { file: "dracula.json".into() }));
    assert_eq!(launcher.saved_settings().unwrap().theme, None);
    assert_eq!(accent(&launcher), own);
    assert_eq!(tag(&launcher, 0), None);
    assert_eq!(toast(&launcher), "Dracula uninstalled");
    let warned = launcher.effects().iter().any(|e| matches!(e, Effect::Notify { .. }));
    assert!(!warned, "a Theme that's gone on purpose isn't a mistake");
}

#[test]
fn an_update_is_installed_on_its_own_and_shows_at_once() {
    let mut launcher = in_store(two());
    launcher.press(Key::Enter);
    let newer = vec![entry("dracula", "Dracula", "#ff0000")];
    launcher.unsigned_catalogue(&catalogue("2026-12-22", newer));

    assert_eq!(written(&launcher).len(), 2);
    assert_eq!(accent(&launcher), "#ff0000");
    assert_eq!(tag(&launcher, 0).as_deref(), Some("Installed"));
}

#[test]
fn with_updates_turned_off_the_store_offers_them() {
    let mut launcher = in_store(two());
    launcher.press(Key::Enter);
    launcher.settings_file(r#"{ "theme": "dracula", "updateFromStore": false }"#);
    launcher.unsigned_catalogue(&catalogue("2026-12-22", vec![entry("dracula", "Dracula", "#ff0000")]));

    assert_eq!(accent(&launcher), "#bd93f9");
    assert_eq!(tag(&launcher, 0).as_deref(), Some("Update"));
    launcher.press(Key::Enter);
    assert_eq!(accent(&launcher), "#ff0000");
    assert_eq!(toast(&launcher), "Dracula updated");
}

#[test]
fn a_theme_the_user_changed_is_never_overwritten() {
    let mut launcher = in_store(two());
    launcher.press(Key::Enter);
    let mine = r##"{ "name": "Dracula", "appearance": "dark", "colors": { "accent": "#123456" } }"##;
    let folder: Vec<_> = theme::SHIPPED.into_iter().chain([("dracula.json", mine)]).collect();
    launcher.themes_folder(&folder);
    launcher.unsigned_catalogue(&catalogue("2026-12-22", vec![entry("dracula", "Dracula", "#ff0000")]));

    assert_eq!(written(&launcher).len(), 1);
    assert_eq!(accent(&launcher), "#123456");
    let detail = launcher.screen().list().detail.clone().unwrap().markdown;
    assert!(detail.contains("You changed this Theme"), "{detail}");
}

#[test]
fn a_users_own_theme_with_the_same_id_is_left_alone() {
    let mut launcher = started();
    let mine = r#"{ "name": "Mine", "appearance": "dark" }"#;
    let folder: Vec<_> = theme::SHIPPED.into_iter().chain([("dracula.json", mine)]).collect();
    launcher.themes_folder(&folder);
    open(&mut launcher);
    launcher.unsigned_catalogue(&catalogue("2026-12-21", two()));

    assert_eq!(tag(&launcher, 0).as_deref(), Some("Your Own"));
    let actions = offered(&mut launcher);
    assert!(!actions.iter().any(|a| a.contains("Install") || a == "Uninstall"), "{actions:?}");
    assert_eq!(written(&launcher), []);
}

#[test]
fn a_theme_for_a_newer_ilao_is_listed_but_cant_be_installed() {
    let mut newer = entry("dracula", "Dracula", "#bd93f9");
    newer["needs"] = json!("99.0.0");
    newer["theme"]["somethingNew"] = json!(true);
    let mut launcher = in_store(vec![newer]);

    assert_eq!(tag(&launcher, 0).as_deref(), Some("Needs ilao 99.0.0"));
    assert_eq!(launcher.screen().list().primary_action.as_deref(), Some("Check for Updates"));
    launcher.press(Key::Enter);
    assert_eq!(written(&launcher), []);
}

#[test]
fn a_removed_theme_stays_installed_and_says_why_it_left() {
    let mut launcher = in_store(two());
    launcher.press(Key::Enter);
    let mut gone: Value = serde_json::from_str(&catalogue("2026-12-22", vec![])).unwrap();
    gone["removed"] = json!([{ "kind": "theme", "id": "dracula", "reason": "Its author asked.", "blocked": false }]);
    launcher.unsigned_catalogue(&gone.to_string());

    assert_eq!(launcher.titles().len(), 0);
    assert_eq!(accent(&launcher), "#bd93f9");
    choose(&mut launcher, "Installed");
    assert_eq!(launcher.titles(), ["Dracula"]);
    let detail = launcher.screen().list().detail.clone().unwrap().markdown;
    assert!(detail.contains("Removed from the Store: Its author asked."), "{detail}");
    assert_eq!(offered(&mut launcher), ["Use Theme", "Uninstall", "Settings"]);
}

#[test]
fn a_failed_refresh_keeps_the_last_list_and_says_so() {
    let mut launcher = started();
    open(&mut launcher);
    launcher.catalogue_fetched(None);
    assert_eq!(launcher.screen().list().empty.clone().unwrap().title, "Couldn't Load the Store");
    launcher.press(Key::Enter);
    assert_eq!(fetches(&launcher), 2, "Enter tries again");

    launcher.unsigned_catalogue(&catalogue("2026-12-21T03:00:00.000Z", two()));
    for bad in [None, Some("<html>"), Some(r#"{ "signature": "", "catalogue": "{}" }"#)] {
        launcher.catalogue_fetched(bad);
        assert_eq!(launcher.titles().len(), 2);
        let notice = launcher.screen().list().shelves.clone().unwrap().notice;
        assert_eq!(notice.as_deref(), Some("Couldn't refresh the Store. This list is from 21 Dec 2026."));
    }
    assert!(!launcher.effects().iter().any(|e| matches!(e, Effect::SaveCatalogue { .. })));
}

#[test]
fn an_older_catalogue_is_refused() {
    let mut launcher = in_store(two());
    launcher.press(Key::Enter);
    launcher.unsigned_catalogue(&catalogue("2026-12-20", vec![entry("dracula", "Dracula", "#ff0000")]));
    assert_eq!(accent(&launcher), "#bd93f9");
    assert_eq!(launcher.titles().len(), 2);
}

#[test]
fn the_genuine_catalogue_is_kept_for_next_time() {
    let live = include_str!("../../ilao-core/tests/catalogue.json");
    let mut launcher = started();
    open(&mut launcher);
    launcher.catalogue_fetched(Some(live));
    assert!(launcher.titles().contains(&"Dracula".to_string()));
    assert!(launcher.effects().contains(&Effect::SaveCatalogue { text: live.into() }));

    let mut next = started();
    next.store_files(None, Some(live));
    open(&mut next);
    assert!(next.titles().contains(&"Dracula".to_string()), "shown before it's fetched again");
}

#[test]
fn it_checks_once_a_day_only_when_something_is_installed() {
    let mut launcher = started();
    launcher.update_check_due();
    assert_eq!(fetches(&launcher), 0);

    let mut launcher = in_store(two());
    launcher.press(Key::Enter);
    let saved = installed_file(&launcher).unwrap();
    let (_, text) = written(&launcher).pop().unwrap();

    let mut next = started();
    let folder: Vec<_> = theme::SHIPPED.into_iter().chain([("dracula.json", text.as_str())]).collect();
    next.themes_folder(&folder);
    next.store_files(Some(&saved), None);
    next.update_check_due();
    assert_eq!(fetches(&next), 1);
    next.unsigned_catalogue(&catalogue("2026-12-22", vec![entry("dracula", "Dracula", "#ff0000")]));
    assert_eq!(written(&next).len(), 1, "updated in the background");
    next.update_check_due();
    assert_eq!(fetches(&next), 1);

    next.advance(std::time::Duration::from_secs(24 * 60 * 60));
    next.settings_file(r#"{ "updateFromStore": false }"#);
    next.update_check_due();
    assert_eq!(fetches(&next), 1, "updates are off");
}

#[test]
fn a_theme_that_couldnt_be_written_isnt_installed() {
    let mut launcher = in_store(two());
    let own = accent(&launcher);
    launcher.press(Key::Enter);
    launcher.theme_not_saved("dracula.json", None);
    assert_eq!(toast(&launcher), "Couldn't install Dracula");
    assert_eq!(tag(&launcher, 0), None);
    assert_eq!(accent(&launcher), own);
}

#[test]
fn an_update_that_couldnt_be_written_keeps_the_old_one() {
    let mut launcher = in_store(two());
    launcher.press(Key::Enter);
    let (_, before) = written(&launcher).pop().unwrap();
    launcher.unsigned_catalogue(&catalogue("2026-12-22", vec![entry("dracula", "Dracula", "#ff0000")]));
    launcher.theme_not_saved("dracula.json", Some(&before));
    assert_eq!(accent(&launcher), "#bd93f9");
    assert_eq!(launcher.saved_settings().unwrap().theme.as_deref(), Some("dracula"));
    assert_eq!(tag(&launcher, 0).as_deref(), Some("Update"));
}

#[test]
fn the_source_and_a_report_open_on_github() {
    let mut launcher = in_store(two());
    act(&mut launcher, "Report");
    let opened = launcher.effects().iter().find_map(|e| match e {
        Effect::Open { target } => Some(target.clone()),
        _ => None,
    });
    let report = "https://github.com/getilao/store/issues/new?title=Dracula%20(themes/dracula):%20";
    assert_eq!(opened.as_deref(), Some(report));
}
