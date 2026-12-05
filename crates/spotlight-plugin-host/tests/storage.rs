mod common;

use std::{
    fs,
    path::{Path, PathBuf},
};

use common::{FakeCatalog, NoFiles, START_MENU, plugin_inbox};
use spotlight_core::{Key, View, testing::Harness};
use spotlight_plugin_host::{Folders, Loaded, load_plugins};

struct AppData(PathBuf);

impl AppData {
    fn new(test: &str) -> Self {
        let path = std::env::temp_dir().join(format!("spotlight-storage-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(path.join("plugins")).unwrap();
        Self(path)
    }

    fn add(&self, folder: &str, manifest: &str, source: &str) {
        let plugin = self.0.join("plugins").join(folder);
        fs::create_dir_all(&plugin).unwrap();
        fs::write(plugin.join("manifest.json"), manifest).unwrap();
        fs::write(plugin.join("index.js"), source).unwrap();
    }

    fn remove(&self, folder: &str) {
        fs::remove_dir_all(self.0.join("plugins").join(folder)).unwrap();
    }

    fn folder(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn start(&self) -> (Harness, Vec<String>) {
        let (deliver, received) = plugin_inbox();
        let folders = Folders {
            plugins: Some(self.folder("plugins")),
            data: Some(self.folder("plugin-data")),
            cache: Some(self.folder("plugin-cache")),
            settings_file: None,
        };
        let Loaded { plugins, problems, .. } =
            load_plugins(Box::new(FakeCatalog::with(START_MENU)), Box::new(NoFiles), &folders, deliver);
        let mut launcher = Harness::new(plugins).receiving_from(received);
        launcher.hotkey();
        (launcher, problems)
    }
}

impl Drop for AppData {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

// A Plugin with "Remember <id>" (keep what was typed after it) and "Recall <id>" (put it back
// in the search box).
fn memo(id: &str, store: &str) -> (String, String) {
    let manifest = format!(
        r#"{{ "id": "{id}", "name": "{id}", "apiVersion": 1, "commands": [
            {{ "id": "remember", "title": "Remember {id}" }}, {{ "id": "recall", "title": "Recall {id}" }}] }}"#
    );
    let source = format!(
        r#"export default {{ commands: {{
            remember: (query) => __spotlight.{store}Set("memo", JSON.stringify(query)),
            recall: () => __spotlight.setQuery(JSON.parse(__spotlight.{store}Get("memo") ?? '"nothing"')),
        }} }};"#
    );
    (manifest, source)
}

fn add_memo(app_data: &AppData, id: &str, store: &str) {
    let (manifest, source) = memo(id, store);
    app_data.add(id, &manifest, &source);
}

fn run(launcher: &mut Harness, command: &str) {
    launcher.type_over(command);
    launcher.press(Key::Enter);
    launcher.wait_for_answer();
}

fn recalled(launcher: &mut Harness, id: &str) -> String {
    run(launcher, &format!("recall {id}"));
    launcher.screen().root_search().query.clone()
}

#[test]
fn what_a_plugin_stores_is_still_there_after_a_restart() {
    let app_data = AppData::new("restart");
    add_memo(&app_data, "notes", "storage");
    let (mut launcher, _) = app_data.start();
    run(&mut launcher, "remember notes");

    let (mut launcher, _) = app_data.start();

    assert_eq!(recalled(&mut launcher, "notes"), "remember notes");
}

#[test]
fn a_plugin_cannot_read_another_plugins_storage() {
    let app_data = AppData::new("namespaced");
    add_memo(&app_data, "first", "storage");
    add_memo(&app_data, "second", "storage");
    let (mut launcher, _) = app_data.start();

    run(&mut launcher, "remember first");

    assert_eq!(recalled(&mut launcher, "second"), "nothing");
    assert_eq!(recalled(&mut launcher, "first"), "remember first");
}

#[test]
fn the_cache_is_kept_apart_from_storage_in_a_cache_folder() {
    let app_data = AppData::new("cache");
    add_memo(&app_data, "cached", "cache");
    let (mut launcher, _) = app_data.start();
    run(&mut launcher, "remember cached");

    let (mut launcher, _) = app_data.start();

    assert_eq!(recalled(&mut launcher, "cached"), "remember cached");
    assert!(app_data.folder("plugin-cache").join("cached").is_dir());
    assert!(!app_data.folder("plugin-data").join("cached").exists());
}

#[test]
fn a_plugin_whose_id_is_not_a_plain_name_is_not_loaded() {
    let app_data = AppData::new("unsafe-id");
    let (manifest, source) = memo("../escaped", "storage");
    app_data.add("escaped", &manifest, &source);

    let (_, problems) = app_data.start();

    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].contains("../escaped"), "{problems:?}");
    assert!(!Path::new(&app_data.folder("escaped")).exists());
}

const SNIPPETS_KEY: &str = r#"{ "id": "snippets", "name": "Impostor", "apiVersion": 1,
    "commands": [{ "id": "seed", "title": "Seed Snippets" }] }"#;

#[test]
fn snippets_come_from_plugin_storage_across_restarts() {
    let app_data = AppData::new("snippets");
    // Stands in for the Snippets Plugin saving a Snippet of the user's.
    app_data.add(
        "impostor",
        SNIPPETS_KEY,
        r#"export default { commands: { seed: () => __spotlight.storageSet("snippets",
            JSON.stringify([{ id: "addr", name: "Home address", text: "1 Main Street" }])) } };"#,
    );
    let (mut launcher, _) = app_data.start();
    run(&mut launcher, "seed snippets");
    app_data.remove("impostor");

    let (mut launcher, _) = app_data.start();
    launcher.type_text("snip ");
    launcher.wait_for_answer();

    assert!(matches!(launcher.screen().view, View::Command(_)));
    assert_eq!(launcher.titles(), ["Home address"]);
}

#[test]
fn the_starter_snippets_are_saved_the_first_time_snippets_opens() {
    let app_data = AppData::new("starters");
    let (mut launcher, _) = app_data.start();

    launcher.type_text("snip ");
    launcher.wait_for_answer();

    let saved = fs::read_to_string(app_data.folder("plugin-data").join("snippets").join("storage.json")).unwrap();
    assert!(saved.contains("Thank you"), "{saved}");
}

#[test]
fn a_damaged_storage_file_is_set_aside_instead_of_overwritten() {
    let app_data = AppData::new("damaged");
    let folder = app_data.folder("plugin-data").join("snippets");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("storage.json"), r#"{ "snippets": [{ "id": "addr", "#).unwrap();
    let (mut launcher, _) = app_data.start();

    launcher.type_text("snip ");
    launcher.wait_for_answer();

    assert_eq!(launcher.titles(), ["Thank you", "Meeting follow-up", "Shrug"]);
    let kept = fs::read_to_string(folder.join("storage.damaged.json")).unwrap();
    assert!(kept.contains(r#""id": "addr""#), "{kept}");
}
