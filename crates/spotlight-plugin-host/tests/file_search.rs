mod common;

use std::{
    sync::{Arc, Mutex, mpsc},
    time::Duration,
};

use common::{FakeCatalog, NoFiles, START_MENU};
use spotlight_core::{Effect, Key, Shortcut, View, testing::Harness};
use spotlight_plugin_host::{
    FileIndex, FileSearchPlugin, FoundFile, IndexUnavailable, rust_plugins, typescript::Deliver,
};

#[derive(Clone)]
struct FakeFiles(Vec<FoundFile>);

impl FakeFiles {
    fn with(paths: &[&str]) -> Self {
        Self(paths.iter().map(|path| FoundFile { path: path.to_string() }).collect())
    }
}

impl FileIndex for FakeFiles {
    fn search(&self, query: &str, limit: usize) -> Result<Vec<FoundFile>, IndexUnavailable> {
        let files = self.0.clone();
        let query = query.to_lowercase();
        let name = |f: &FoundFile| f.path.rsplit('\\').next().unwrap_or_default().to_lowercase();
        Ok(files.into_iter().filter(|f| name(f).contains(&query)).take(limit).collect())
    }
}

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
    let (inbox, received) = mpsc::channel();
    let inbox = Mutex::new(inbox);
    let deliver: Deliver = Arc::new(move |input| {
        let _ = inbox.lock().unwrap().send(input);
    });
    let mut plugins = rust_plugins(Box::new(FakeCatalog::with(START_MENU)));
    plugins.push(Box::new(FileSearchPlugin::new(files, deliver)));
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
    launcher.wait_for_answer();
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

#[test]
fn an_empty_query_shows_a_hint() {
    let mut launcher = launcher_with(FakeFiles::with(DISK));

    launcher.type_over("f ");

    assert_eq!(launcher.titles(), ["Type to search files by name"]);
}

#[test]
fn without_everything_only_the_install_result_shows() {
    let mut launcher = launcher_with_index(Box::new(NoFiles));
    in_file_search(&mut launcher, "report");

    assert_eq!(launcher.titles(), ["Install or start Everything"]);
    launcher.press(Key::Enter);
    assert!(launcher.effects().contains(&Effect::Open { target: "https://www.voidtools.com/".into() }));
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
fn a_late_answer_for_an_older_query_never_replaces_the_hint() {
    let mut launcher = launcher_with(FakeFiles::with(DISK));
    launcher.type_over("f ");

    launcher.type_over("rep");
    launcher.type_over("");
    launcher.wait_for_answer();

    assert_eq!(launcher.titles(), ["Type to search files by name"]);
}

#[test]
fn typing_on_before_the_box_catches_up_keeps_the_letters_after_the_keyword() {
    let mut launcher = launcher_with(FakeFiles::with(DISK));
    launcher.type_over("f ");
    let revision = launcher.screen().list().query_revision;

    launcher.type_over("f holi");
    launcher.wait_for_answer();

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
fn without_everything_root_search_shows_no_files_and_no_hint() {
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
