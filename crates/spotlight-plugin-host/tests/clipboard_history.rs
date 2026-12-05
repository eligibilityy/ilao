mod common;

use std::{fs, path::PathBuf, time::Duration};

use common::{FakeCatalog, NoFiles, START_MENU, launcher_with_builtins, plugin_inbox};
use spotlight_core::{ClipboardContent, Copied, Effect, Key, Shortcut, testing::Harness};
use spotlight_plugin_host::{Folders, load_plugins};

fn text(text: &str) -> Copied {
    Copied::Text { text: text.into() }
}

fn image() -> Copied {
    Copied::Image { png: b"not really a png".to_vec(), width: 2, height: 1 }
}

fn files() -> Copied {
    Copied::Files { paths: vec![r"C:\Docs\report.pdf".into(), r"C:\Docs\notes.txt".into()] }
}

fn open_history(launcher: &mut Harness, search: &str) {
    launcher.hotkey();
    launcher.type_text(&format!("clip {search}"));
}

fn detail(launcher: &Harness) -> String {
    launcher.screen().list().detail.clone().expect("a detail pane").markdown
}

struct AppData(PathBuf);

impl AppData {
    fn new(test: &str) -> Self {
        let path = std::env::temp_dir().join(format!("spotlight-clipboard-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn start(&self) -> Harness {
        let (deliver, received) = plugin_inbox();
        let folders = Folders {
            data: Some(self.0.clone()),
            settings_file: Some(self.0.join("settings.json")),
            ..Folders::default()
        };
        let loaded = load_plugins(Box::new(FakeCatalog::with(START_MENU)), Box::new(NoFiles), &folders, deliver);
        Harness::new(loaded.plugins).receiving_from(received)
    }

    fn with_settings(self, json: &str) -> Self {
        fs::write(self.0.join("settings.json"), json).unwrap();
        self
    }

    fn everything_stored(&self) -> String {
        let mut stored = String::new();
        for entry in walk(&self.0.join("clipboard-history")) {
            stored.push_str(&entry.display().to_string());
            stored.push_str(&String::from_utf8_lossy(&fs::read(&entry).unwrap_or_default()));
        }
        stored
    }
}

impl Drop for AppData {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn walk(folder: &std::path::Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(folder) else { return vec![] };
    entries.flatten().map(|e| e.path()).flat_map(|p| if p.is_dir() { walk(&p) } else { vec![p] }).collect()
}

#[test]
fn copied_text_images_and_files_appear_newest_first() {
    let mut launcher = launcher_with_builtins();
    launcher.copied(text("hello\nsecond line"));
    launcher.copied(image());
    launcher.copied(files());

    open_history(&mut launcher, "");

    assert_eq!(launcher.titles(), ["report.pdf, notes.txt", "Image (2 × 1)", "hello"]);
}

#[test]
fn copying_the_same_text_again_moves_it_to_the_top() {
    let mut launcher = launcher_with_builtins();
    launcher.copied(text("first"));
    launcher.copied(text("second"));
    launcher.copied(text("first"));

    open_history(&mut launcher, "");

    assert_eq!(launcher.titles(), ["first", "second"]);
}

#[test]
fn content_marked_as_excluded_never_appears_and_is_never_stored() {
    let data = AppData::new("excluded");
    let mut launcher = data.start();
    launcher.copied(text("kept"));

    launcher.copied_excluded(text("hunter2"));
    launcher.copied_excluded(image());

    open_history(&mut launcher, "");
    assert_eq!(launcher.titles(), ["kept"]);
    let stored = data.everything_stored();
    assert!(stored.contains("kept"));
    assert!(!stored.contains("hunter2"), "{stored}");
    assert!(!stored.contains("not really a png"), "{stored}");
}

#[test]
fn typing_filters_copied_text() {
    let mut launcher = launcher_with_builtins();
    launcher.copied(text("apple pie"));
    launcher.copied(text("banana"));
    launcher.copied(image());

    open_history(&mut launcher, "pie");

    assert_eq!(launcher.titles(), ["apple pie"]);
}

#[test]
fn the_detail_pane_previews_text_images_and_file_lists() {
    let mut launcher = launcher_with_builtins();
    launcher.copied(text("hello *world*"));
    launcher.copied(image());
    launcher.copied(files());
    open_history(&mut launcher, "");

    assert!(detail(&launcher).contains(r"C:\Docs\report.pdf"), "{}", detail(&launcher));
    launcher.press(Key::Down);
    assert!(detail(&launcher).contains("!["), "{}", detail(&launcher));
    launcher.press(Key::Down);
    assert!(detail(&launcher).contains("hello *world*"), "{}", detail(&launcher));
}

#[test]
fn enter_pastes_the_selected_result() {
    let mut launcher = launcher_with_builtins();
    launcher.copied(text("hello"));
    open_history(&mut launcher, "");

    launcher.press(Key::Enter);

    assert!(launcher.effects().contains(&Effect::Paste { text: "hello".into() }));
    assert!(!launcher.screen().visible);
}

#[test]
fn enter_pastes_images_and_files_too() {
    let mut launcher = launcher_with_builtins();
    launcher.copied(image());
    launcher.copied(files());
    open_history(&mut launcher, "");

    launcher.press(Key::Enter);
    let pasted_files =
        ClipboardContent::Files { paths: vec![r"C:\Docs\report.pdf".into(), r"C:\Docs\notes.txt".into()] };
    assert!(launcher.effects().contains(&Effect::PasteContent { content: pasted_files }), "{:?}", launcher.effects());

    open_history(&mut launcher, "");
    launcher.press(Key::Down);
    launcher.press(Key::Enter);
    let pasted_image = launcher.effects().iter().find_map(|e| match e {
        Effect::PasteContent { content: ClipboardContent::Image { path } } => Some(path.clone()),
        _ => None,
    });
    let path = pasted_image.expect("the image was pasted");
    assert_eq!(fs::read(&path).unwrap(), b"not really a png");
}

#[test]
fn ctrl_enter_copies_the_selected_result() {
    let mut launcher = launcher_with_builtins();
    launcher.copied(text("hello"));
    open_history(&mut launcher, "");

    launcher.press_shortcut(Shortcut::ctrl("Enter"));

    assert!(launcher.effects().contains(&Effect::CopyToClipboard { text: "hello".into() }));
}

#[test]
fn history_survives_a_restart() {
    let data = AppData::new("restart");
    let mut launcher = data.start();
    launcher.copied(text("remember me"));
    launcher.copied(image());
    drop(launcher);

    let mut launcher = data.start();
    open_history(&mut launcher, "");

    assert_eq!(launcher.titles(), ["Image (2 × 1)", "remember me"]);
    launcher.press(Key::Enter);
    let pasted = launcher.effects().iter().find_map(|e| match e {
        Effect::PasteContent { content: ClipboardContent::Image { path } } => Some(path.clone()),
        _ => None,
    });
    assert_eq!(fs::read(pasted.expect("the image was pasted")).unwrap(), b"not really a png");
}

#[test]
fn pasting_an_image_from_history_does_not_record_it_again() {
    let mut launcher = launcher_with_builtins();
    launcher.copied(image());
    launcher.copied(text("later"));

    launcher.copied(image());

    open_history(&mut launcher, "");
    assert_eq!(launcher.titles(), ["Image (2 × 1)", "later"]);
}

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

fn run_command(launcher: &mut Harness, title: &str) {
    if !launcher.screen().visible {
        launcher.hotkey();
    }
    launcher.type_over(title);
    assert_eq!(launcher.titles().first().map(String::as_str), Some(title));
    launcher.press(Key::Enter);
}

fn run_from_action_panel(launcher: &mut Harness, title: &str) {
    launcher.press_shortcut(Shortcut::ctrl("K"));
    let actions: Vec<String> =
        launcher.screen().action_panel.expect("an Action Panel").actions.iter().map(|a| a.title.clone()).collect();
    let index = actions.iter().position(|a| a == title).unwrap_or_else(|| panic!("{title} in {actions:?}"));
    for _ in 0..index {
        launcher.press(Key::Down);
    }
    launcher.press(Key::Enter);
}

#[test]
fn copies_older_than_30_days_are_removed() {
    let mut launcher = launcher_with_builtins();
    launcher.copied(text("old"));
    launcher.advance(DAY * 29);
    launcher.copied(text("recent"));

    launcher.advance(DAY * 2);
    open_history(&mut launcher, "");

    assert_eq!(launcher.titles(), ["recent"]);
}

#[test]
fn a_removed_image_leaves_nothing_stored() {
    let app_data = AppData::new("retention");
    let mut launcher = app_data.start();
    launcher.copied(image());

    launcher.advance(DAY * 31);
    open_history(&mut launcher, "");

    assert_eq!(launcher.titles(), Vec::<String>::new());
    assert!(!app_data.everything_stored().contains("not really a png"));
}

#[test]
fn the_retention_period_is_read_from_the_settings_file() {
    let app_data = AppData::new("retention-setting")
        .with_settings(r#"{ "plugins": { "clipboard-history": { "retentionDays": 1 } } }"#);
    let mut launcher = app_data.start();
    launcher.copied(text("yesterday"));
    launcher.advance(DAY / 2);
    launcher.copied(text("this morning"));

    launcher.advance(DAY * 3 / 4);
    open_history(&mut launcher, "");

    assert_eq!(launcher.titles(), ["this morning"]);
}

#[test]
fn while_paused_copies_are_not_recorded() {
    let mut launcher = launcher_with_builtins();

    run_command(&mut launcher, "Pause Clipboard History");
    launcher.copied(text("secret"));
    run_command(&mut launcher, "Resume Clipboard History");
    launcher.copied(text("after"));

    open_history(&mut launcher, "");
    assert_eq!(launcher.titles(), ["after"]);
}

#[test]
fn root_search_shows_whether_history_is_paused() {
    let mut launcher = launcher_with_builtins();
    launcher.hotkey();
    launcher.type_text("clipboard history");
    assert!(launcher.titles().contains(&"Pause Clipboard History".to_string()), "{:?}", launcher.titles());

    run_command(&mut launcher, "Pause Clipboard History");
    launcher.type_over("clipboard history");

    assert!(launcher.titles().contains(&"Resume Clipboard History".to_string()), "{:?}", launcher.titles());
    assert!(!launcher.titles().contains(&"Pause Clipboard History".to_string()));
}

#[test]
fn pausing_survives_a_restart() {
    let app_data = AppData::new("pause");
    let mut launcher = app_data.start();
    run_command(&mut launcher, "Pause Clipboard History");
    drop(launcher);

    let mut launcher = app_data.start();
    launcher.copied(text("secret"));

    open_history(&mut launcher, "");
    assert_eq!(launcher.titles(), Vec::<String>::new());
}

#[test]
fn delete_removes_the_selected_copy() {
    let app_data = AppData::new("delete");
    let mut launcher = app_data.start();
    launcher.copied(text("keep"));
    launcher.copied(image());
    open_history(&mut launcher, "");

    launcher.press_shortcut(Shortcut::ctrl_shift("X"));
    launcher.wait_for_answer();

    assert_eq!(launcher.titles(), ["keep"]);
    assert!(!app_data.everything_stored().contains("not really a png"));
}

#[test]
fn clear_history_asks_first_then_removes_everything() {
    let app_data = AppData::new("clear");
    let mut launcher = app_data.start();
    launcher.copied(text("one"));
    launcher.copied(image());
    open_history(&mut launcher, "");

    run_from_action_panel(&mut launcher, "Clear History");
    assert!(launcher.screen().confirmation.is_some());
    assert_eq!(launcher.titles().len(), 2);

    launcher.press(Key::Enter);
    launcher.wait_for_answer();

    assert_eq!(launcher.titles(), Vec::<String>::new());
    assert!(!app_data.everything_stored().contains("not really a png"));
    assert!(!app_data.everything_stored().contains("one"));
}

#[test]
fn old_copies_are_removed_even_while_paused() {
    let app_data = AppData::new("retention-paused");
    let mut launcher = app_data.start();
    launcher.copied(text("old secret"));
    run_command(&mut launcher, "Pause Clipboard History");

    launcher.advance(DAY * 31);
    launcher.copied(text("while paused"));

    assert!(!app_data.everything_stored().contains("old secret"));
}

#[test]
fn after_a_delete_the_next_copy_down_is_selected() {
    let mut launcher = launcher_with_builtins();
    for copied in ["third", "second", "first"] {
        launcher.copied(text(copied));
    }
    open_history(&mut launcher, "");
    launcher.press(Key::Down);

    launcher.press_shortcut(Shortcut::ctrl_shift("X"));
    launcher.wait_for_answer();

    assert_eq!(launcher.titles(), ["first", "third"]);
    assert_eq!(launcher.screen().list().selected, Some(1));
}

#[test]
fn a_retention_period_that_cant_be_used_is_reported() {
    for bad in ["1e300", "-3", "\"a week\""] {
        let app_data = AppData::new("retention-bad")
            .with_settings(&format!(r#"{{ "plugins": {{ "clipboard-history": {{ "retentionDays": {bad} }} }} }}"#));
        let (deliver, _received) = plugin_inbox();
        let folders = Folders { settings_file: Some(app_data.0.join("settings.json")), ..Folders::default() };

        let loaded = load_plugins(Box::new(FakeCatalog::with(START_MENU)), Box::new(NoFiles), &folders, deliver);

        assert!(loaded.problems.iter().any(|p| p.contains("retentionDays")), "{bad}: {:?}", loaded.problems);
    }
}
