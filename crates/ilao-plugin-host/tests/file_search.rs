mod common;

use std::{
    sync::{Arc, Mutex, mpsc},
    time::{Duration, Instant},
};

use common::{AppData, FakeCatalog, FakeFiles, NoFiles, START_MENU};
use ilao_core::{Effect, Key, Shortcut, View, testing::Harness};
use ilao_plugin_host::{FileIndex, FileScope, FileSearchPlugin, FoundFile, rust_plugins, typescript::Deliver};

const DISK: &[&str] = &[
    r"C:\Users\Eli\Documents\report-2026.docx",
    r"C:\Users\Eli\Documents\Old\report-2019.docx",
    r"C:\Users\Eli\Pictures\holiday.png",
    r"C:\Users\Eli\Documents\Reports",
];

fn launcher_with(files: FakeFiles) -> Harness {
    launcher_with_index(Box::new(files))
}

fn launcher_with_index(files: Box<dyn FileIndex>) -> Harness {
    launcher_keeping(files, None)
}

fn launcher_keeping(files: Box<dyn FileIndex>, folder: Option<std::path::PathBuf>) -> Harness {
    let (inbox, received) = mpsc::channel();
    let inbox = Mutex::new(inbox);
    let deliver: Deliver = Arc::new(move |input| {
        let _ = inbox.lock().unwrap().send(input);
    });
    let mut plugins = rust_plugins(Box::new(FakeCatalog::with(START_MENU)));
    plugins.push(Box::new(FileSearchPlugin::new(files, folder, deliver)));
    let mut launcher = Harness::new(plugins).receiving_from(received);
    launcher.hotkey();
    launcher
}

fn title(launcher: &Harness) -> Option<String> {
    match launcher.screen().view {
        View::Command(view) => Some(view.title),
        View::RootSearch(_) => None,
    }
}

#[test]
fn a_keyword_and_a_space_open_its_command_with_the_rest_as_the_query() {
    let mut launcher = launcher_with(FakeFiles::with(DISK));

    launcher.type_over("f report");
    launcher.wait_for_answer();

    assert_eq!(title(&launcher), Some("Search Files".into()));
    assert_eq!(launcher.screen().list().query, "report");
    assert_eq!(launcher.titles(), ["report-2026.docx", "report-2019.docx", "Reports"]);
}

fn in_file_search(launcher: &mut Harness, query: &str) {
    launcher.type_over(&format!("f {query}"));
    launcher.wait_for_answer();
}

#[test]
fn esc_goes_back_to_root_search() {
    let mut launcher = launcher_with(FakeFiles::with(DISK));
    in_file_search(&mut launcher, "report");

    launcher.press(Key::Escape);

    assert!(launcher.screen().visible);
    assert_eq!(title(&launcher), None);
    assert_eq!(launcher.screen().root_search().query, "");
}

#[test]
fn opening_the_command_from_root_search_keeps_that_query_for_going_back() {
    let mut launcher = launcher_with(FakeFiles::with(DISK));
    launcher.type_over("search fi");
    assert_eq!(launcher.titles()[0], "Search Files");

    launcher.press(Key::Enter);
    assert_eq!(title(&launcher), Some("Search Files".into()));
    assert_eq!(launcher.screen().list().query, "");

    launcher.press(Key::Escape);
    launcher.settle();
    assert_eq!(launcher.screen().root_search().query, "search fi");
    assert_eq!(launcher.titles()[0], "Search Files");
}

#[test]
fn results_follow_the_query_inside_the_view() {
    let mut launcher = launcher_with(FakeFiles::with(DISK));
    in_file_search(&mut launcher, "report");

    launcher.type_over("holi");
    launcher.wait_for_answer();

    assert_eq!(title(&launcher), Some("Search Files".into()));
    assert_eq!(launcher.titles(), ["holiday.png"]);
    assert_eq!(launcher.screen().list().results[0].subtitle, r"C:\Users\Eli\Pictures");
}

fn empty_title(launcher: &Harness) -> Option<String> {
    launcher.screen().list().empty.as_ref().map(|empty| empty.title.clone())
}

#[test]
fn with_nothing_to_show_yet_there_is_a_hint() {
    let mut launcher = launcher_with_index(Box::new(NoFiles));

    in_file_search(&mut launcher, "");

    assert_eq!(launcher.titles(), Vec::<String>::new());
    assert_eq!(empty_title(&launcher).as_deref(), Some("Type to search files by name"));
}

const REPORT: &str = r"C:\Users\Eli\Documents\report-2026.docx";

#[test]
fn enter_opens_the_file_and_goes_back_to_root_search() {
    let mut launcher = launcher_with(FakeFiles::with(DISK));
    in_file_search(&mut launcher, "report-2026");

    launcher.press(Key::Enter);

    assert!(launcher.effects().contains(&Effect::Open { target: REPORT.into() }));
    assert!(!launcher.screen().visible);
    launcher.hotkey();
    assert_eq!(title(&launcher), None);
}

#[test]
fn ctrl_enter_reveals_the_file_in_explorer() {
    let mut launcher = launcher_with(FakeFiles::with(DISK));
    in_file_search(&mut launcher, "report-2026");

    launcher.press_shortcut(Shortcut::ctrl("Enter"));

    assert!(launcher.effects().contains(&Effect::ShowInExplorer { path: REPORT.into() }));
}

#[test]
fn the_action_panel_offers_copy_path_and_open_with() {
    let mut launcher = launcher_with(FakeFiles::with(DISK));
    in_file_search(&mut launcher, "report-2026");

    launcher.press_shortcut(Shortcut::ctrl("K"));
    let actions: Vec<String> = launcher.screen().action_panel.unwrap().actions.into_iter().map(|a| a.title).collect();
    assert_eq!(actions, ["Open", "Reveal in Explorer", "Copy Path", "Open With…", "Settings"]);

    launcher.press_shortcut(Shortcut::ctrl_shift("C"));
    assert!(launcher.effects().contains(&Effect::CopyToClipboard { text: REPORT.into() }));
}

#[test]
fn open_with_asks_windows_which_app_to_use() {
    let mut launcher = launcher_with(FakeFiles::with(DISK));
    in_file_search(&mut launcher, "report-2026");

    launcher.press_shortcut(Shortcut::ctrl_shift("O"));

    assert!(launcher.effects().contains(&Effect::OpenWith { path: REPORT.into() }));
}

#[test]
fn reopening_soon_keeps_the_view_and_after_90_seconds_starts_over() {
    let mut launcher = launcher_with(FakeFiles::with(DISK));
    in_file_search(&mut launcher, "report");

    launcher.hotkey();
    launcher.hotkey();
    launcher.wait_for_answer();
    assert_eq!(title(&launcher), Some("Search Files".into()));
    assert_eq!(launcher.screen().list().query, "report");

    launcher.hotkey();
    launcher.advance(Duration::from_secs(90));
    launcher.hotkey();
    assert_eq!(title(&launcher), None);
}

#[test]
fn a_late_answer_for_an_older_query_never_replaces_recent_files() {
    let mut launcher = launcher_with(FakeFiles::with(DISK));
    launcher.type_over("f ");

    launcher.type_over("rep");
    launcher.type_over("");
    launcher.settle();

    assert_eq!(launcher.titles().len(), DISK.len());
}

#[test]
fn typing_on_before_the_box_catches_up_keeps_the_letters_after_the_keyword() {
    let mut launcher = launcher_with(FakeFiles::with(DISK));
    launcher.type_over("f ");
    let revision = launcher.screen().list().query_revision;

    launcher.type_over("f holi");
    launcher.settle();

    assert_eq!(launcher.screen().list().query, "holi");
    assert_ne!(launcher.screen().list().query_revision, revision);
    assert_eq!(launcher.titles(), ["holiday.png"]);
}

const VOICE_NOTES: &[&str] = &[
    r"C:\Users\Eli\Documents\voice-memo-1.m4a",
    r"C:\Users\Eli\Documents\voice-memo-2.m4a",
    r"C:\Users\Eli\Documents\voice-memo-3.m4a",
    r"C:\Users\Eli\Documents\voice-memo-4.m4a",
];

fn searched(launcher: &mut Harness, query: &str) -> Vec<String> {
    launcher.type_text(query);
    launcher.wait_for_answer();
    launcher.titles()
}

#[test]
fn root_search_shows_up_to_three_files_after_everything_else() {
    let mut launcher = launcher_with(FakeFiles::with(VOICE_NOTES));

    let titles = searched(&mut launcher, "voice");

    assert_eq!(titles, ["Voice Recorder", "voice-memo-1.m4a", "voice-memo-2.m4a", "voice-memo-3.m4a"]);
    assert_eq!(launcher.screen().root_search().selected, Some(0));
}

#[test]
fn root_search_shows_no_files_for_fewer_than_three_characters() {
    let mut launcher = launcher_with(FakeFiles::with(VOICE_NOTES));
    launcher.type_text("vo");

    assert_eq!(launcher.titles()[0], "Voice Recorder", "shown at once, without waiting for File Search");
    assert!(!launcher.titles().iter().any(|t| t.starts_with("voice-memo")), "{:?}", launcher.titles());
}

#[test]
fn files_in_root_search_can_be_turned_off_in_file_searchs_settings() {
    let mut launcher = launcher_with(FakeFiles::with(VOICE_NOTES));
    launcher.settings_file(r#"{ "plugins": { "files": { "root-search": false } } }"#);

    launcher.type_text("voice");

    assert_eq!(launcher.titles(), ["Voice Recorder"]);
}

#[test]
fn with_no_files_found_root_search_shows_no_hint() {
    let mut launcher = launcher_with_index(Box::new(NoFiles));

    let titles = searched(&mut launcher, "voice");

    assert_eq!(titles, ["Voice Recorder"]);
}

#[test]
fn a_file_windows_cant_open_is_told() {
    let mut launcher = launcher_with(FakeFiles::with(DISK));
    in_file_search(&mut launcher, "report-2026");
    launcher.press(Key::Enter);

    launcher.open_failed(REPORT);

    let told: Vec<&Effect> = launcher.effects().iter().filter(|e| matches!(e, Effect::Notify { .. })).collect();
    assert_eq!(
        told,
        [&Effect::Notify {
            title: "Couldn't open report-2026.docx".into(),
            message: "It may have been moved, renamed or deleted.".into(),
        }]
    );
}

fn sections(launcher: &Harness) -> Vec<(String, Vec<String>)> {
    let list = launcher.screen().list().clone();
    let ends = list.sections.iter().skip(1).map(|s| s.start).chain([list.results.len()]);
    let titles = |from: usize, to: usize| list.results[from..to].iter().map(|r| r.title.clone()).collect();
    list.sections.iter().zip(ends).map(|(s, end)| (s.title.clone(), titles(s.start, end))).collect()
}

fn open(launcher: &mut Harness, query: &str) {
    in_file_search(launcher, query);
    launcher.press(Key::Enter);
    launcher.hotkey();
}

#[test]
fn the_best_name_comes_first_then_the_newest() {
    let disk =
        [r"C:\a\unreported.txt", r"C:\a\my report.txt", r"C:\a\report-2.txt", r"C:\a\report-1.txt", r"C:\a\report.txt"];
    let mut launcher = launcher_with(FakeFiles::with(&disk));

    in_file_search(&mut launcher, "report");

    assert_eq!(launcher.titles(), ["report.txt", "report-2.txt", "report-1.txt", "my report.txt", "unreported.txt"]);
}

#[test]
fn a_file_opened_often_moves_up_but_never_above_the_whole_name() {
    let disk = [r"C:\a\report.txt", r"C:\a\report-new.txt", r"C:\a\my report.txt"];
    let mut launcher = launcher_with(FakeFiles::with(&disk));
    open(&mut launcher, "my report");
    open(&mut launcher, "my report");

    in_file_search(&mut launcher, "report");

    assert_eq!(launcher.titles(), ["report.txt", "my report.txt", "report-new.txt"]);
}

#[test]
fn an_opened_file_is_found_even_among_many_newer_ones() {
    let newer: Vec<String> = (0..60).map(|n| format!(r"C:\a\note-{n}.txt")).collect();
    let mut disk: Vec<&str> = newer.iter().map(String::as_str).collect();
    disk.push(r"C:\a\note-opened.txt");
    let mut launcher = launcher_with(FakeFiles::with(&disk));
    open(&mut launcher, "note-opened");

    in_file_search(&mut launcher, "note");

    assert_eq!(launcher.titles()[0], "note-opened.txt");
    assert_eq!(launcher.titles().len(), 50);
}

#[test]
fn before_typing_opened_files_come_first_then_recently_changed_ones() {
    let mut launcher = launcher_with(FakeFiles::with(DISK));
    open(&mut launcher, "report-2019");
    open(&mut launcher, "holiday");

    in_file_search(&mut launcher, "");

    assert_eq!(
        sections(&launcher),
        [
            ("Opened".into(), vec!["holiday.png".into(), "report-2019.docx".into()]),
            ("Recently Changed".into(), vec!["report-2026.docx".into(), "Reports".into()]),
        ]
    );
}

#[test]
fn opened_files_are_remembered_after_a_restart_unless_they_are_gone() {
    let data = AppData::new("opened-files");
    let files = FakeFiles::with(DISK);
    let start = || launcher_keeping(Box::new(files.clone()), Some(data.folder("files")));
    let mut launcher = start();
    open(&mut launcher, "report-2019");
    open(&mut launcher, "holiday");
    in_file_search(&mut launcher, "");
    files.disk().files.retain(|f| !f.path.ends_with("holiday.png"));

    let mut launcher = start();
    in_file_search(&mut launcher, "");

    assert_eq!(sections(&launcher)[0], ("Opened".into(), vec!["report-2019.docx".into()]));
}

#[test]
fn while_files_are_still_read_the_view_says_so_and_fills_up() {
    let files = FakeFiles::with(&[r"C:\a\report-1.txt"]);
    files.disk().still_reading = true;
    let mut launcher = launcher_with(files.clone());

    in_file_search(&mut launcher, "");
    assert_eq!(sections(&launcher)[0].0, "Found so far, still reading your files");

    launcher.type_over("holiday");
    launcher.settle();
    assert_eq!(empty_title(&launcher).as_deref(), Some("Still reading your files"));

    launcher.type_over("report");
    launcher.settle();
    assert_eq!(sections(&launcher)[0].0, "Found so far, still reading your files");

    let mut disk = files.disk();
    disk.files.push(FoundFile { path: r"C:\a\report-2.txt".into(), changed: 9 });
    disk.still_reading = false;
    drop(disk);
    while launcher.titles().len() < 2 {
        launcher.wait_for_answer();
    }
    assert_eq!(launcher.titles(), ["report-2.txt", "report-1.txt"]);
    assert_eq!(sections(&launcher)[0].0, "Search Files");
}

#[test]
fn the_folders_in_settings_are_covered_and_turning_file_search_off_covers_nothing() {
    let files = FakeFiles::with(DISK);
    let mut launcher = launcher_with(files.clone());
    let covered = |wanted: Option<FileScope>| {
        let started = Instant::now();
        while files.disk().covered.last() != Some(&wanted) {
            assert!(started.elapsed() < Duration::from_secs(5), "{:?}", files.disk().covered);
            std::thread::sleep(Duration::from_millis(1));
        }
    };

    launcher.settings_file(r#"{ "plugins": { "files": { "also-search": "E:/Photos", "never-search": "D:/Games" } } }"#);
    covered(Some(FileScope::new(r"E:\Photos", r"D:\Games")));

    launcher.settings_file(r#"{ "disabled": ["files"] }"#);
    covered(None);

    launcher.settings_file("{}");
    covered(Some(FileScope::default()));
}

#[test]
fn turned_off_from_the_start_nothing_is_ever_covered() {
    let files = FakeFiles::with(DISK);
    let mut launcher = launcher_with(files.clone());

    launcher.settings_file(r#"{ "disabled": ["files"] }"#);
    launcher.type_text("report");
    launcher.settle();

    assert!(files.disk().covered.iter().all(Option::is_none));
}
