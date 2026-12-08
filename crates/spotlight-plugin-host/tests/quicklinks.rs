mod common;

use std::{fs, path::PathBuf};

use common::{FakeCatalog, FakeDesktop, NoFiles, START_MENU, launcher_with_builtins, plugin_inbox, wait_until};
use spotlight_core::{Effect, Icon, Key, ResultRow, Shortcut, Symbol, testing::Harness};
use spotlight_plugin_host::{Folders, load_plugins};

struct DataFolder(PathBuf);

impl Drop for DataFolder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn launcher_with_saved(test: &str, quicklinks: &str) -> (Harness, DataFolder) {
    let data = std::env::temp_dir().join(format!("spotlight-quicklinks-{test}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&data);
    fs::create_dir_all(data.join("quicklinks")).unwrap();
    fs::write(data.join("quicklinks").join("storage.json"), format!(r#"{{ "quicklinks": {quicklinks} }}"#)).unwrap();
    let (deliver, received) = plugin_inbox();
    let folders = Folders { data: Some(data.clone()), ..Folders::default() };
    let desktop = FakeDesktop::default().shared();
    let loaded = load_plugins(Box::new(FakeCatalog::with(START_MENU)), Box::new(NoFiles), desktop, &folders, deliver);
    (Harness::new(loaded.plugins).receiving_from(received), DataFolder(data))
}

const GITHUB: &str =
    r#"[{ "id": "gh", "name": "GitHub Notifications", "address": "https://github.com/notifications" }]"#;

fn row(launcher: &Harness, title: &str) -> Option<ResultRow> {
    launcher.screen().root_search().results.iter().find(|r| r.title == title).cloned()
}

fn found(launcher: &mut Harness, query: &str, title: &str) -> ResultRow {
    launcher.hotkey();
    launcher.type_text(query);
    wait_until(launcher, |l| row(l, title).is_some());
    row(launcher, title).unwrap()
}

#[test]
fn the_starter_folders_are_found_by_name_in_root_search() {
    let mut launcher = launcher_with_builtins();

    let downloads = found(&mut launcher, "downloads", "Downloads");

    assert_eq!(downloads.subtitle, "Folder");
    assert_eq!(downloads.icon, Some(Icon::File { path: "shell:Downloads".into() }));
    assert_eq!(downloads.source.as_deref(), Some("Quicklinks"));
}

#[test]
fn enter_opens_a_quicklink() {
    let mut launcher = launcher_with_builtins();
    found(&mut launcher, "documents", "Documents");
    assert_eq!(launcher.titles()[0], "Documents");

    launcher.press(Key::Enter);
    launcher.wait_for_run_answer();

    assert!(launcher.effects().contains(&Effect::Open { target: "shell:Personal".into() }));
}

#[test]
fn ctrl_enter_shows_a_folder_quicklink_in_explorer() {
    let mut launcher = launcher_with_builtins();
    found(&mut launcher, "desktop", "Desktop");
    assert_eq!(launcher.titles()[0], "Desktop");

    launcher.press_shortcut(Shortcut::ctrl("Enter"));
    launcher.wait_for_run_answer();

    assert!(launcher.effects().contains(&Effect::ShowInExplorer { path: "shell:Desktop".into() }));
}

#[test]
fn a_web_quicklink_shows_its_site_and_opens_in_the_browser() {
    let (mut launcher, _data) = launcher_with_saved("web", GITHUB);

    let github = found(&mut launcher, "github", "GitHub Notifications");
    assert_eq!(github.subtitle, "github.com");
    assert!(matches!(github.icon, Some(Icon::Symbol { symbol: Symbol::Globe, .. })), "{:?}", github.icon);
    launcher.press(Key::Enter);
    launcher.wait_for_run_answer();

    assert!(launcher.effects().contains(&Effect::Open { target: "https://github.com/notifications".into() }));
}

#[test]
fn ctrl_enter_copies_a_web_quicklinks_address() {
    let (mut launcher, _data) = launcher_with_saved("web-copy", GITHUB);
    found(&mut launcher, "github", "GitHub Notifications");

    launcher.press_shortcut(Shortcut::ctrl("Enter"));
    launcher.wait_for_run_answer();

    assert!(launcher.effects().contains(&Effect::CopyToClipboard { text: "https://github.com/notifications".into() }));
}

#[test]
fn the_starters_are_only_added_the_first_time() {
    let (mut launcher, _data) = launcher_with_saved("no-starters", GITHUB);

    found(&mut launcher, "github", "GitHub Notifications");
    launcher.type_over("downloads");
    launcher.wait_for_every_answer();

    assert_eq!(row(&launcher, "Downloads"), None);
}

fn action_titles(launcher: &mut Harness) -> Vec<String> {
    launcher.press_shortcut(Shortcut::ctrl("K"));
    let panel = launcher.screen().action_panel.expect("an Action Panel");
    panel.actions.into_iter().map(|a| a.title).collect()
}

fn run_from_action_panel(launcher: &mut Harness, title: &str) {
    let actions = action_titles(launcher);
    let index = actions.iter().position(|a| a == title).unwrap_or_else(|| panic!("{title} in {actions:?}"));
    for _ in 0..index {
        launcher.press(Key::Down);
    }
    launcher.press(Key::Enter);
}

#[test]
fn the_action_panel_offers_copying_and_deleting() {
    let mut launcher = launcher_with_builtins();
    found(&mut launcher, "downloads", "Downloads");
    assert_eq!(action_titles(&mut launcher), ["Open", "Show in Explorer", "Copy Address", "Delete Quicklink"]);

    let (mut launcher, _data) = launcher_with_saved("web-actions", GITHUB);
    found(&mut launcher, "github", "GitHub Notifications");
    assert_eq!(action_titles(&mut launcher), ["Open", "Copy Address", "Delete Quicklink"]);
}

#[test]
fn delete_quicklink_asks_first_then_it_is_gone_for_good() {
    let (mut launcher, data) = launcher_with_saved("delete", GITHUB);
    found(&mut launcher, "github", "GitHub Notifications");

    run_from_action_panel(&mut launcher, "Delete Quicklink");
    let question = launcher.screen().confirmation.expect("a question");
    assert_eq!(question.title, "Delete GitHub Notifications?");
    launcher.press(Key::Enter);
    launcher.wait_for_run_answer();

    let stored = fs::read_to_string(data.0.join("quicklinks").join("storage.json")).unwrap();
    assert!(!stored.contains("github.com"), "{stored}");
    assert!(launcher.screen().visible);
    launcher.type_over("github");
    launcher.wait_for_every_answer();
    assert_eq!(row(&launcher, "GitHub Notifications"), None);
}
