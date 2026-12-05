mod common;

use std::{fs, path::PathBuf};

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
        let folders = Folders { data: Some(self.0.clone()), ..Folders::default() };
        let loaded = load_plugins(Box::new(FakeCatalog::with(START_MENU)), Box::new(NoFiles), &folders, deliver);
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
