mod common;

use std::{fs, path::PathBuf, time::Duration};

use common::{FakeCatalog, FakeDesktop, NoFiles, START_MENU, launcher_with_builtins, plugin_inbox, wait_until};
use ilao_core::{ClipboardContent, Copied, Effect, Icon, Key, Shortcut, testing::Harness};
use ilao_plugin_host::{Folders, load_plugins};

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
        let path = std::env::temp_dir().join(format!("ilao-clipboard-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn start(&self) -> Harness {
        let (deliver, received) = plugin_inbox();
        let folders = Folders { data: Some(self.0.clone()), ..Folders::default() };
        let loaded = load_plugins(
            Box::new(FakeCatalog::with(START_MENU)),
            Box::new(NoFiles),
            FakeDesktop::default().shared(),
            common::offline(),
            &folders,
            deliver,
        );
        Harness::new(loaded.plugins).receiving_from(received)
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
    wait_until(launcher, |l| l.titles().first().map(String::as_str) == Some(title));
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

    assert_eq!(launcher.titles(), ["Nothing copied yet"]);
    assert!(!app_data.everything_stored().contains("not really a png"));
}

#[test]
fn the_retention_period_comes_from_settings() {
    let mut launcher = launcher_with_builtins();
    launcher.settings_file(r#"{ "plugins": { "clipboard-history": { "retentionDays": 1 } } }"#);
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
    assert_eq!(launcher.titles(), ["Clipboard History is paused"]);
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
    launcher.wait_for_run_answer();

    assert_eq!(launcher.titles(), ["Nothing copied yet"]);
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
fn an_image_is_described_by_its_dimensions_and_file_size() {
    let mut launcher = launcher_with_builtins();
    launcher.copied(Copied::Image { png: vec![0; 2560], width: 1920, height: 1080 });
    open_history(&mut launcher, "");

    let metadata = launcher.screen().list().detail.clone().expect("a detail pane").metadata;
    let shown: Vec<_> = metadata.iter().map(|m| (m.label.as_str(), m.text.as_str())).collect();
    assert_eq!(shown, [("Type", "Image"), ("Dimensions", "1920 × 1080"), ("File size", "2.5 KB")]);
}

#[test]
fn a_file_size_just_under_a_megabyte_reads_as_a_megabyte() {
    let mut launcher = launcher_with_builtins();
    launcher.copied(Copied::Image { png: vec![0; 1_048_525], width: 10, height: 10 });
    open_history(&mut launcher, "");

    let metadata = launcher.screen().list().detail.clone().expect("a detail pane").metadata;
    assert_eq!(metadata.last().map(|m| m.text.as_str()), Some("1 MB"));
}

#[test]
fn an_empty_history_says_so_and_has_nothing_to_paste() {
    let mut launcher = launcher_with_builtins();
    open_history(&mut launcher, "");

    let list = launcher.screen().list().clone();
    assert_eq!(launcher.titles(), ["Nothing copied yet"]);
    assert_eq!(list.results[0].subtitle, "What you copy shows up here");
    assert_eq!(list.primary_action, None);

    launcher.copied(text("hello"));
    wait_until(&mut launcher, |l| l.titles() == ["hello"]);
}

#[test]
fn an_empty_history_that_is_paused_says_how_to_resume_it() {
    let mut launcher = launcher_with_builtins();
    common::run(&mut launcher, "Pause Clipboard History");
    open_history(&mut launcher, "");

    assert_eq!(launcher.titles(), ["Clipboard History is paused"]);
    assert_eq!(launcher.screen().list().results[0].subtitle, "Run Resume Clipboard History to keep what you copy");
}

#[test]
fn searching_an_empty_history_finds_nothing() {
    let mut launcher = launcher_with_builtins();
    open_history(&mut launcher, "hello");

    assert!(launcher.titles().is_empty());
}

fn shows_type(launcher: &Harness) -> String {
    let metadata = launcher.screen().list().detail.clone().expect("a detail pane").metadata;
    metadata.into_iter().find(|m| m.label == "Type").expect("a type").text
}

fn type_of(copied: &str) -> String {
    let mut launcher = launcher_with_builtins();
    launcher.copied(text(copied));
    open_history(&mut launcher, "");
    shows_type(&launcher)
}

fn choose_type(launcher: &mut Harness, title: &str) {
    launcher.press_shortcut(Shortcut::ctrl("P"));
    launcher.type_text(title);
    launcher.press(Key::Enter);
    launcher.settle();
}

#[test]
fn copied_text_is_told_apart_as_links_emails_and_colors() {
    let types = [
        ("https://github.com/rust-lang/rust?tab=readme", "Link"),
        (" www.example.com/a ", "Link"),
        ("see https://example.com", "Text"),
        ("https://", "Text"),
        ("ada.lovelace+work@example.co.uk", "Email"),
        ("mailto:ada@example.com", "Email"),
        ("icon@2x.png", "Text"),
        ("ada@localhost", "Text"),
        ("#3e63dd", "Color"),
        ("#FFF", "Color"),
        ("rgb(62, 99, 221)", "Color"),
        ("hsl(226 70% 55%)", "Color"),
        ("#123", "Text"),
        ("rgb(300, 0, 0)", "Text"),
        ("naïve – ☕", "Text"),
    ];
    for (copied, expected) in types {
        assert_eq!(type_of(copied), expected, "{copied}");
    }
}

#[test]
fn the_dropdown_shows_one_type_until_the_view_is_left() {
    let mut launcher = launcher_with_builtins();
    for copied in ["plain", "https://example.com", "ada@example.com", "#3e63dd"] {
        launcher.copied(text(copied));
    }
    launcher.copied(image());
    launcher.copied(files());
    open_history(&mut launcher, "");
    assert_eq!(launcher.titles().len(), 6);

    for (title, shown) in [
        ("Text", "plain"),
        ("Links", "https://example.com"),
        ("Emails", "ada@example.com"),
        ("Colors", "#3e63dd"),
        ("Images", "Image (2 × 1)"),
        ("Files", "report.pdf, notes.txt"),
    ] {
        choose_type(&mut launcher, title);
        assert_eq!(launcher.titles(), [shown]);
    }

    launcher.press(Key::Escape);
    launcher.type_over("clip ");
    assert_eq!(launcher.titles().len(), 6);
}

#[test]
fn a_type_with_no_copies_says_so() {
    let mut launcher = launcher_with_builtins();
    launcher.copied(text("plain"));
    open_history(&mut launcher, "");

    choose_type(&mut launcher, "Links");

    assert!(launcher.titles().is_empty());
    assert_eq!(launcher.screen().list().empty.clone().expect("an Empty View").title, "No links copied");
}

#[test]
fn each_type_has_actions_of_its_own() {
    let open = |copied: Copied| {
        let mut launcher = launcher_with_builtins();
        launcher.copied(copied);
        open_history(&mut launcher, "");
        launcher.press_shortcut(Shortcut::ctrl("O"));
        launcher.effects().iter().find_map(|e| match e {
            Effect::Open { target } => Some(target.clone()),
            _ => None,
        })
    };
    assert_eq!(open(text("www.example.com")).as_deref(), Some("https://www.example.com"));
    assert_eq!(open(text("ada@example.com")).as_deref(), Some("mailto:ada@example.com"));
    assert_eq!(open(text("plain")), None);
    assert!(open(image()).is_some_and(|path| path.ends_with(".png")));
    assert_eq!(open(files()), None, "two files don't open at once");
    assert_eq!(open(Copied::Files { paths: vec![r"C:\a.txt".into()] }).as_deref(), Some(r"C:\a.txt"));

    let mut launcher = launcher_with_builtins();
    launcher.copied(text("#3e63dd"));
    open_history(&mut launcher, "");
    run_from_action_panel(&mut launcher, "Copy as RGB");
    assert!(launcher.effects().contains(&Effect::CopyToClipboard { text: "rgb(62, 99, 221)".into() }));
}

#[test]
fn a_copy_shows_the_app_it_came_from_and_is_found_by_it() {
    let data = AppData::new("source");
    let mut launcher = data.start();
    launcher.copied_from("Notepad", text("from notepad, dear"));
    launcher.copied_from("Paint", image());
    launcher.copied(text("from notepad, dear"));
    drop(launcher);

    let mut launcher = data.start();
    open_history(&mut launcher, "paint");
    assert_eq!(launcher.titles(), ["Image (2 × 1)"]);

    launcher.type_over("dear");
    let source = launcher.screen().list().detail.clone().expect("a detail pane").metadata[0].clone();
    assert_eq!((source.label.as_str(), source.text.as_str()), ("Source", "Notepad"), "copying again in ilao keeps it");
    assert_eq!(source.icon, Some(Icon::File { path: r"C:\Apps\Notepad.exe".into() }));
}

#[test]
fn a_history_from_before_sources_and_types_still_loads() {
    let data = AppData::new("older");
    let mut launcher = data.start();
    launcher.copied(text("https://example.com"));
    drop(launcher);
    assert!(!data.everything_stored().contains("from"), "{}", data.everything_stored());

    let mut launcher = data.start();
    open_history(&mut launcher, "");
    assert_eq!(shows_type(&launcher), "Link");
}
