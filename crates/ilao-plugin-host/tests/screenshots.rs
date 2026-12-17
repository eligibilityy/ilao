mod common;

use std::{
    fs,
    path::PathBuf,
    time::{Duration, SystemTime},
};

use common::{FakeCatalog, FakeDesktop, NoFiles, START_MENU, offline, plugin_inbox};
use ilao_core::{ClipboardContent, Effect, Icon, Key, Layout, Shortcut, testing::Harness};
use ilao_plugin_host::{Folders, NoText, load_plugins};

struct Pc {
    folder: PathBuf,
    desktop: FakeDesktop,
}

impl Pc {
    fn new(test: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("ilao-screenshots-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(folder.join("Screenshots")).unwrap();
        let desktop = FakeDesktop::default();
        desktop.state().screenshots_folder = Some(folder.join("Screenshots"));
        Self { folder, desktop }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder.join("Screenshots").join(name)
    }

    fn name(&self, name: &str) -> String {
        self.path(name).display().to_string()
    }

    fn save(&self, name: &str, minutes_ago: u64, text: &str) {
        self.save_with(name, minutes_ago, Ok(text.into()));
    }

    fn save_with(&self, name: &str, minutes_ago: u64, text: Result<String, NoText>) {
        let path = self.path(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, format!("{name} {minutes_ago}")).unwrap();
        let taken = SystemTime::now() - Duration::from_secs(60 * minutes_ago);
        fs::File::options().write(true).open(&path).unwrap().set_modified(taken).unwrap();
        self.desktop.state().pictures.insert(path, text);
    }

    fn start(&self) -> Harness {
        let (deliver, received) = plugin_inbox();
        let folders = Folders { cache: Some(self.folder.join("cache")), ..Folders::default() };
        let catalog = Box::new(FakeCatalog::with(START_MENU));
        let plugins =
            load_plugins(catalog, Box::new(NoFiles), self.desktop.shared(), offline(), &folders, deliver).plugins;
        let mut launcher = Harness::new(plugins).receiving_from(received);
        launcher.hotkey();
        launcher
    }

    fn searching(&self, text: &str) -> Harness {
        let mut launcher = self.start();
        launcher.type_over(&format!("ss {text}"));
        launcher.settle();
        launcher
    }

    fn times_read(&self, name: &str) -> usize {
        self.desktop.state().read.iter().filter(|p| **p == self.path(name)).count()
    }
}

impl Drop for Pc {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

#[test]
fn search_screenshots_lists_them_newest_first_with_a_preview() {
    let pc = Pc::new("lists");
    pc.save("old.png", 60, "");
    pc.save("new.png", 1, "");
    pc.save("phone.JPG", 30, "");
    fs::write(pc.path("notes.txt"), "not a picture").unwrap();

    let launcher = pc.searching("");

    let list = launcher.screen().list().clone();
    assert_eq!(launcher.titles(), ["new", "phone", "old"]);
    assert_eq!(list.layout, Layout::List { detail_pane: true });
    assert_eq!(list.results[0].icon, Some(Icon::Image { path: pc.name("new.png") }));
    assert!(list.detail.unwrap().markdown.contains(&pc.name("new.png").replace('\\', "/")));
}

#[test]
fn a_screenshot_is_found_by_the_text_inside_it() {
    let pc = Pc::new("text");
    pc.save("a.png", 1, "Order confirmed\nTotal $42.00");
    pc.save("b.png", 2, "Boarding pass");

    let launcher = pc.searching("total ORDER");

    assert_eq!(launcher.titles(), ["a"]);
}

#[test]
fn a_screenshot_is_found_by_its_name_and_text_together() {
    let pc = Pc::new("name");
    pc.save("Screenshot 2026-12-17 093012.png", 1, "Invoice");
    pc.save("Screenshot 2026-12-16 101500.png", 2, "Invoice");

    assert_eq!(pc.searching("12-17 invoice").titles(), ["Screenshot 2026-12-17 093012"]);
}

#[test]
fn screenshots_in_folders_inside_the_folder_count_too() {
    let pc = Pc::new("nested");
    pc.save("2026-12/game.png", 1, "");

    assert_eq!(pc.searching("").titles(), ["game"]);
}

#[test]
fn results_show_at_once_and_more_appear_as_text_is_read() {
    let pc = Pc::new("slowly");
    pc.save("invoice.png", 1, "");
    pc.save("slow.png", 2, "Invoice 7");
    pc.desktop.hold_picture(&pc.path("slow.png"));
    let mut launcher = pc.start();

    launcher.type_over("ss invoice");
    launcher.wait_for_answer();
    assert_eq!(launcher.titles(), ["invoice"]);

    pc.desktop.release_pictures();
    launcher.settle();
    assert_eq!(launcher.titles(), ["invoice", "slow"]);
}

#[test]
fn nothing_is_read_before_the_view_opens() {
    let pc = Pc::new("lazy");
    pc.save("a.png", 1, "words");

    let mut launcher = pc.start();
    launcher.type_text("words");
    launcher.settle();

    assert_eq!(pc.times_read("a.png"), 0);
}

#[test]
fn text_is_read_once_until_the_file_changes() {
    let pc = Pc::new("once");
    pc.save("a.png", 5, "before");
    assert_eq!(pc.searching("before").titles(), ["a"]);

    assert_eq!(pc.searching("before").titles(), ["a"]);
    assert_eq!(pc.times_read("a.png"), 1);

    pc.save("a.png", 1, "after");
    assert_eq!(pc.searching("after").titles(), ["a"]);
    assert_eq!(pc.times_read("a.png"), 2);
}

#[test]
fn a_damaged_picture_is_tried_once_and_one_out_of_reach_again_next_time() {
    let pc = Pc::new("unreadable");
    pc.save_with("damaged.png", 1, Err(NoText::Unreadable));
    pc.save_with("cloud.png", 2, Err(NoText::NotNow));

    for _ in 0..2 {
        assert_eq!(pc.searching("").titles(), ["damaged", "cloud"]);
    }

    assert_eq!((pc.times_read("damaged.png"), pc.times_read("cloud.png")), (1, 2));
}

#[test]
fn a_screenshot_taken_since_shows_when_the_launcher_opens_again() {
    let pc = Pc::new("since");
    pc.save("first.png", 5, "");
    let mut launcher = pc.searching("");
    launcher.hotkey();
    pc.save("second.png", 1, "");

    launcher.hotkey();
    launcher.settle();

    assert_eq!(launcher.titles(), ["second", "first"]);
}

#[test]
fn without_text_recognition_names_still_work_and_the_view_says_why() {
    let pc = Pc::new("no-reader");
    pc.save_with("receipt.png", 1, Err(NoText::NoReader));
    pc.save_with("other.png", 2, Err(NoText::NoReader));

    assert_eq!(pc.searching("receipt").titles(), ["receipt"]);

    let empty = pc.searching("total").screen().list().empty.clone().expect("it says why");
    assert_eq!(empty.title, "No screenshot has that in its name");
}

#[test]
fn without_screenshots_the_view_says_so() {
    let pc = Pc::new("none");

    let launcher = pc.searching("");

    assert_eq!(launcher.screen().list().empty.as_ref().unwrap().title, "No screenshots yet");
}

#[test]
fn another_folder_can_be_set() {
    let pc = Pc::new("folder");
    pc.save("windows.png", 1, "");
    pc.save("sharex/mine.png", 1, "");
    let mut launcher = pc.start();
    let folder = serde_json::json!(pc.name("sharex"));
    launcher.settings_file(&format!(r#"{{ "plugins": {{ "screenshots": {{ "folder": {folder} }} }} }}"#));

    launcher.type_over("ss ");
    launcher.settle();

    assert_eq!(launcher.titles(), ["mine"]);
}

#[test]
fn enter_pastes_the_picture_and_ctrl_enter_copies_it() {
    let pc = Pc::new("paste");
    pc.save("a.png", 1, "");
    pc.save("b.jpg", 2, "");
    let image = ClipboardContent::Image { path: pc.name("a.png") };
    let file = ClipboardContent::Files { paths: vec![pc.name("b.jpg")] };

    let mut launcher = pc.searching("");
    launcher.press(Key::Enter);
    assert!(launcher.effects().contains(&Effect::PasteContent { content: image }));

    let mut launcher = pc.searching("");
    launcher.press(Key::Down);
    launcher.press_shortcut(Shortcut::ctrl("Enter"));
    assert!(launcher.effects().contains(&Effect::CopyContent { content: file }));
}

#[test]
fn the_text_in_a_screenshot_can_be_copied_when_there_is_some() {
    let pc = Pc::new("copy-text");
    pc.save("a.png", 1, "Line one\nLine two");
    pc.save("blank.png", 2, "");
    let actions = |launcher: &mut Harness| -> Vec<String> {
        launcher.press_shortcut(Shortcut::ctrl("K"));
        launcher.screen().action_panel.unwrap().actions.iter().map(|a| a.title.clone()).collect()
    };
    let mut launcher = pc.searching("");
    assert_eq!(
        actions(&mut launcher),
        ["Paste", "Copy to Clipboard", "Copy Text", "Open", "Reveal in Explorer", "Settings"]
    );

    launcher.type_text("Copy Text");
    launcher.press(Key::Enter);

    assert!(launcher.effects().contains(&Effect::CopyToClipboard { text: "Line one\nLine two".into() }));
    let mut launcher = pc.searching("");
    launcher.press(Key::Down);
    assert!(!actions(&mut launcher).contains(&"Copy Text".to_string()));
}

#[test]
fn it_shows_at_most_two_hundred_but_searches_all() {
    let pc = Pc::new("many");
    for n in 0..210 {
        pc.save(&format!("shot-{n}.png"), n, if n == 209 { "needle" } else { "" });
    }

    assert_eq!(pc.searching("").titles().len(), 200);
    assert_eq!(pc.searching("needle").titles(), ["shot-209"]);
}

#[test]
fn typing_is_answered_while_a_picture_is_still_being_read() {
    let pc = Pc::new("typing");
    pc.save("invoice.png", 1, "");
    pc.save("receipt.png", 2, "");
    pc.desktop.hold_picture(&pc.path("invoice.png"));
    let mut launcher = pc.start();
    launcher.type_over("ss ");
    launcher.wait_for_answer();

    launcher.type_text("receipt");
    launcher.settle();

    assert_eq!(launcher.titles(), ["receipt"]);
    pc.desktop.release_pictures();
}

#[test]
fn the_selected_screenshot_stays_selected_when_a_newer_one_is_found() {
    let pc = Pc::new("selected");
    pc.save("slow.png", 1, "invoice");
    pc.save("invoice-1.png", 2, "");
    pc.save("invoice-2.png", 3, "");
    pc.desktop.hold_picture(&pc.path("slow.png"));
    let mut launcher = pc.start();
    launcher.type_over("ss invoice");
    launcher.wait_for_answer();
    launcher.press(Key::Down);

    pc.desktop.release_pictures();
    launcher.settle();

    assert_eq!(launcher.titles(), ["slow", "invoice-1", "invoice-2"]);
    assert_eq!(launcher.screen().list().selected, Some(2));
}

#[test]
fn text_is_kept_while_the_folder_is_out_of_reach_or_another_is_set() {
    let pc = Pc::new("unplugged");
    pc.save("a.png", 1, "words");
    pc.searching("words");
    let (here, away) = (pc.folder.join("Screenshots"), pc.folder.join("away"));
    fs::rename(&here, &away).unwrap();
    assert!(pc.searching("words").titles().is_empty());
    fs::create_dir_all(pc.folder.join("other")).unwrap();
    pc.desktop.state().screenshots_folder = Some(pc.folder.join("other"));
    assert!(pc.searching("words").titles().is_empty());
    pc.desktop.state().screenshots_folder = Some(here.clone());
    fs::rename(&away, &here).unwrap();

    assert_eq!(pc.searching("words").titles(), ["a"]);
    assert_eq!(pc.times_read("a.png"), 1);
}

#[test]
fn the_whole_file_name_finds_it() {
    let pc = Pc::new("extension");
    pc.save("a.png", 1, "");
    pc.save("a.jpg", 2, "");

    assert_eq!(pc.searching("a.jpg").screen().list().results.len(), 1);
}

#[test]
fn the_preview_takes_names_that_mean_something_in_markdown() {
    let pc = Pc::new("markdown");
    pc.save("_old/(1) 50% R&D.png", 1, "");

    let detail = pc.searching("").screen().list().detail.clone().unwrap();

    assert!(detail.markdown.ends_with(r"/Screenshots/_old/(1) 50%25 R\&D.png>)"), "{}", detail.markdown);
}
