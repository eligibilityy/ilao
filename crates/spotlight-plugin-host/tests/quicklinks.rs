mod common;

use std::{fs, path::PathBuf};

use common::{FakeCatalog, FakeDesktop, NoFiles, START_MENU, launcher_with_builtins, plugin_inbox, wait_until};
use spotlight_core::{Effect, Icon, Key, ResultRow, Shortcut, Symbol, protocol::FieldValue, testing::Harness};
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
    let loaded = load_plugins(
        Box::new(FakeCatalog::with(START_MENU)),
        Box::new(NoFiles),
        desktop,
        common::offline(),
        &folders,
        deliver,
    );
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
    assert_eq!(
        action_titles(&mut launcher),
        ["Open", "Reveal in Explorer", "Copy Address", "Delete Quicklink", "Add to Favorites", "Settings"]
    );

    let (mut launcher, _data) = launcher_with_saved("web-actions", GITHUB);
    found(&mut launcher, "github", "GitHub Notifications");
    assert_eq!(
        action_titles(&mut launcher),
        ["Open", "Copy Address", "Delete Quicklink", "Add to Favorites", "Settings"]
    );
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

fn view_title(launcher: &Harness) -> Option<String> {
    match launcher.screen().view {
        spotlight_core::View::Command(view) => Some(view.title),
        spotlight_core::View::RootSearch(_) => None,
    }
}

fn in_quicklinks(launcher: &mut Harness) {
    launcher.hotkey();
    launcher.type_text("ql ");
    launcher.wait_for_answer();
}

fn subtitles(launcher: &Harness) -> Vec<String> {
    launcher.screen().list().results.iter().map(|r| r.subtitle.clone()).collect()
}

#[test]
fn the_keyword_lists_quicklinks_a_to_z() {
    let (mut launcher, _data) = launcher_with_saved("view", GITHUB);
    let mut launcher_with_starters = launcher_with_builtins();

    in_quicklinks(&mut launcher_with_starters);
    assert_eq!(view_title(&launcher_with_starters), Some("Quicklinks".into()));
    assert_eq!(launcher_with_starters.titles(), ["Desktop", "Documents", "Downloads"]);
    assert_eq!(subtitles(&launcher_with_starters), ["Folder", "Folder", "Folder"]);

    in_quicklinks(&mut launcher);
    assert_eq!(launcher.titles(), ["GitHub Notifications"]);
    assert_eq!(subtitles(&launcher), ["https://github.com/notifications"]);
}

#[test]
fn typing_narrows_the_list() {
    let mut launcher = launcher_with_builtins();
    in_quicklinks(&mut launcher);

    launcher.type_over("do");
    launcher.wait_for_answer();

    assert_eq!(launcher.titles(), ["Documents", "Downloads"]);
}

#[test]
fn with_no_quicklinks_there_is_only_add_quicklink() {
    let (mut launcher, _data) = launcher_with_saved("empty", "[]");

    in_quicklinks(&mut launcher);

    assert_eq!(launcher.titles(), ["Add Quicklink"]);
}

fn field_titles(launcher: &Harness) -> Vec<String> {
    let form = launcher.screen().list().form.clone().expect("a Form");
    form.fields.into_iter().map(|f| f.title).collect()
}

fn in_form(launcher: &Harness) -> bool {
    launcher.screen().list().form.is_some()
}

fn submit(launcher: &mut Harness) {
    launcher.press_shortcut(Shortcut::ctrl("Enter"));
    launcher.wait_for_answer();
}

fn saved_as(launcher: &mut Harness, titles: &[&str]) {
    submit(launcher);
    wait_until(launcher, |l| !in_form(l) && l.titles() == titles);
}

#[test]
fn a_web_address_is_added_and_named_after_its_site() {
    let (mut launcher, _data) = launcher_with_saved("add-web", "[]");
    in_quicklinks(&mut launcher);
    launcher.press(Key::Enter);
    wait_until(&mut launcher, in_form);
    assert_eq!(view_title(&launcher), Some("Add Quicklink".into()));
    assert_eq!(field_titles(&launcher), ["Name", "Address", "Folder", "File"]);

    launcher.fill("address", FieldValue::text("github.com/notifications"));
    saved_as(&mut launcher, &["github.com"]);

    assert_eq!(view_title(&launcher), Some("Quicklinks".into()));
    assert_eq!(subtitles(&launcher), ["https://github.com/notifications"]);
}

fn adding(test: &str) -> (Harness, DataFolder) {
    let (mut launcher, data) = launcher_with_saved(test, "[]");
    in_quicklinks(&mut launcher);
    launcher.press(Key::Enter);
    wait_until(&mut launcher, in_form);
    (launcher, data)
}

#[test]
fn a_chosen_folder_is_added_and_named_after_it() {
    let (mut launcher, _data) = adding("add-folder");

    launcher.choose_files("folder", &[r"C:\Users\Eli\Reports"]);
    saved_as(&mut launcher, &["Reports"]);

    assert_eq!(subtitles(&launcher), [r"C:\Users\Eli\Reports"]);
}

#[test]
fn a_typed_path_is_added_and_named_after_what_it_points_to() {
    let (mut launcher, _data) = adding("add-path");

    launcher.fill("address", FieldValue::text(r"\\server\share\plans.docx"));
    saved_as(&mut launcher, &["plans.docx"]);

    assert_eq!(subtitles(&launcher), [r"\\server\share\plans.docx"]);
}

fn field_error(launcher: &Harness, field: &str) -> Option<String> {
    let form = launcher.screen().list().form.clone()?;
    form.fields.into_iter().find(|f| f.id == field).and_then(|f| f.error)
}

fn refused(launcher: &mut Harness, field: &str) -> String {
    submit(launcher);
    wait_until(launcher, |l| field_error(l, field).is_some());
    assert!(in_form(launcher), "still the Form");
    field_error(launcher, field).unwrap()
}

#[test]
fn exactly_one_address_is_given() {
    let (mut launcher, _data) = adding("one-address");
    assert_eq!(refused(&mut launcher, "address"), "Give one address: typed, a folder or a file");

    launcher.fill("address", FieldValue::text("example.com"));
    launcher.choose_files("file", &[r"C:\notes.txt"]);
    assert_eq!(refused(&mut launcher, "address"), "Give one address: typed, a folder or a file");
}

#[test]
fn something_that_isnt_an_address_is_refused() {
    let (mut launcher, _data) = adding("not-an-address");
    launcher.fill("address", FieldValue::text("my notes"));

    assert_eq!(refused(&mut launcher, "address"), "Enter a web address, or a folder or file path");
}

#[test]
fn two_quicklinks_cant_share_a_name() {
    let (mut launcher, _data) = launcher_with_saved("same-name", GITHUB);
    in_quicklinks(&mut launcher);
    launcher.press_shortcut(Shortcut::ctrl("N"));
    wait_until(&mut launcher, in_form);

    launcher.fill("name", FieldValue::text("github notifications"));
    launcher.fill("address", FieldValue::text("github.com"));

    assert_eq!(refused(&mut launcher, "name"), "Already a Quicklink called GitHub Notifications");
}

#[test]
fn the_views_action_panel_offers_managing_quicklinks() {
    let mut launcher = launcher_with_builtins();
    in_quicklinks(&mut launcher);

    assert_eq!(
        action_titles(&mut launcher),
        [
            "Open",
            "Edit Quicklink",
            "Add Quicklink",
            "Reveal in Explorer",
            "Copy Address",
            "Delete Quicklink",
            "Settings"
        ]
    );
}

#[test]
fn ctrl_enter_edits_a_quicklink_and_root_search_keeps_its_place() {
    let (mut launcher, _data) = launcher_with_saved("edit", GITHUB);
    in_quicklinks(&mut launcher);

    launcher.press_shortcut(Shortcut::ctrl("Enter"));
    wait_until(&mut launcher, in_form);
    assert_eq!(view_title(&launcher), Some("Edit Quicklink".into()));
    launcher.fill("name", FieldValue::text("Inbox"));
    launcher.fill("address", FieldValue::text("https://github.com/notifications?query=is%3Aunread"));
    saved_as(&mut launcher, &["Inbox"]);

    launcher.press(Key::Escape);
    let inbox = found(&mut launcher, "inbox", "Inbox");
    assert_eq!(inbox.id, "quicklinks/gh", "the same Quicklink, so its Frecency stays");
}

#[test]
fn editing_can_point_a_quicklink_at_a_newly_chosen_folder() {
    let (mut launcher, _data) = launcher_with_saved("edit-pick", GITHUB);
    in_quicklinks(&mut launcher);
    launcher.press_shortcut(Shortcut::ctrl("Enter"));
    wait_until(&mut launcher, in_form);

    launcher.choose_files("folder", &[r"C:\Users\Eli\Reports"]);
    submit(&mut launcher);
    wait_until(&mut launcher, |l| !in_form(l) && subtitles(l) == [r"C:\Users\Eli\Reports"]);

    assert_eq!(launcher.titles(), ["GitHub Notifications"]);
}

#[test]
fn a_path_typed_with_forward_slashes_is_a_path() {
    let (mut launcher, _data) = adding("forward-slashes");

    launcher.fill("address", FieldValue::text("C:/Users/Eli/notes.txt"));
    saved_as(&mut launcher, &["notes.txt"]);

    assert_eq!(subtitles(&launcher), ["C:/Users/Eli/notes.txt"]);
}

#[test]
fn a_typed_shell_folder_is_named_after_the_folder() {
    let (mut launcher, _data) = adding("shell-name");

    launcher.fill("address", FieldValue::text("shell:Startup"));

    saved_as(&mut launcher, &["Startup"]);
}

#[test]
fn typing_the_keyword_alone_finds_the_quicklinks_command_first() {
    let mut launcher = launcher_with_builtins();
    launcher.hotkey();

    launcher.type_text("ql");
    launcher.wait_for_every_answer();

    assert_eq!(launcher.titles().first().map(String::as_str), Some("Quicklinks"));
}
