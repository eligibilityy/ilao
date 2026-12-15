mod common;

use std::{fs, path::Path};

use common::AppData;
use ilao_core::{Key, View, testing::Harness};

fn memo(id: &str, store: &str) -> (String, String) {
    let manifest = format!(
        r#"{{ "id": "{id}", "name": "{id}", "apiVersion": 1, "commands": [
            {{ "id": "remember", "title": "Remember {id}" }}, {{ "id": "recall", "title": "Recall {id}" }}] }}"#
    );
    let source = format!(
        r#"export default {{ commands: {{
            remember: (query) => __ilao.{store}Set("memo", JSON.stringify(query)),
            recall: () => __ilao.setQuery(JSON.parse(__ilao.{store}Get("memo") ?? '"nothing"')),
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
    launcher.wait_for_run_answer();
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
    app_data.add(
        "impostor",
        SNIPPETS_KEY,
        r#"export default { commands: { seed: () => __ilao.storageSet("snippets",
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
