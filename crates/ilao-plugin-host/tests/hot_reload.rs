mod common;

use std::{fs, path::PathBuf};

use common::{FakeCatalog, FakeDesktop, NoFiles, START_MENU, plugin_inbox};
use ilao_core::{Effect, Key, testing::Harness};
use ilao_plugin_host::{Folders, Loaded, Reloader, load_plugins};

struct Folder(PathBuf);

impl Folder {
    fn new(test: &str) -> Self {
        let path = std::env::temp_dir().join(format!("ilao-reload-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn save(&self, folder: &str, manifest: &str, source: &str) {
        let plugin = self.0.join(folder);
        fs::create_dir_all(&plugin).unwrap();
        fs::write(plugin.join("manifest.json"), manifest).unwrap();
        fs::write(plugin.join("index.js"), source).unwrap();
    }

    fn save_bundle(&self, folder: &str, source: &str) {
        fs::write(self.0.join(folder).join("index.js"), source).unwrap();
    }

    fn load(&self) -> (Harness, Reloader) {
        let (deliver, received) = plugin_inbox();
        let folders = Folders { plugins: Some(self.0.clone()), ..Folders::default() };
        let Loaded { plugins, installed, problems, reloader } = load_plugins(
            Box::new(FakeCatalog::with(START_MENU)),
            Box::new(NoFiles),
            FakeDesktop::default().shared(),
            common::offline(),
            &folders,
            deliver,
        );
        assert_eq!(problems, Vec::<String>::new());
        let mut launcher = Harness::with_installed(plugins, installed).receiving_from(received);
        launcher.approve_installed();
        (launcher, reloader)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn reload(launcher: &mut Harness, reloader: &mut Reloader) {
    for reload in reloader.changed(|manifest| launcher.may_run(manifest)) {
        launcher.reload(reload);
    }
}

const GREETER: &str = r#"{ "id": "greeter", "name": "Greeter", "apiVersion": 1,
    "commands": [{ "id": "hi", "title": "Say Hi" }], "permissions": ["open"] }"#;

fn greeter_opening(url: &str) -> String {
    format!(r#"export default {{ commands: {{ hi: () => __ilao.open("{url}") }} }};"#)
}

fn say_hi(launcher: &mut Harness) {
    launcher.hotkey();
    launcher.type_text("say hi");
    launcher.press(Key::Enter);
    launcher.wait_for_run_answer();
}

#[test]
fn a_rebuilt_bundle_runs_without_restarting_the_launcher() {
    let folder = Folder::new("rebuilt");
    folder.save("greeter", GREETER, &greeter_opening("https://old.example"));
    let (mut launcher, mut reloader) = folder.load();

    folder.save_bundle("greeter", &greeter_opening("https://new.example"));
    reload(&mut launcher, &mut reloader);
    say_hi(&mut launcher);

    assert!(launcher.effects().contains(&Effect::Open { target: "https://new.example".into() }));
    assert!(!launcher.effects().contains(&Effect::Open { target: "https://old.example".into() }));
}

const LISTER: &str = r#"{ "id": "lister", "name": "Lister", "apiVersion": 1,
    "commands": [{ "id": "list", "title": "Show List", "mode": "view", "keyword": "ls" }] }"#;

fn lister_showing(title: &str) -> String {
    format!(
        r#"const view = () => JSON.stringify({{ results: [{{ id: "only", title: "{title}" }}] }});
        export default {{ commands: {{ list: {{}} }}, __view: {{ open: view, search: view, close: () => {{}} }} }};"#
    )
}

#[test]
fn an_open_view_of_the_reloaded_plugin_draws_again() {
    let folder = Folder::new("open-view");
    folder.save("lister", LISTER, &lister_showing("Before"));
    let (mut launcher, mut reloader) = folder.load();
    launcher.hotkey();
    launcher.type_text("ls ");
    launcher.wait_for_run_answer();
    assert_eq!(launcher.titles(), ["Before"]);

    folder.save_bundle("lister", &lister_showing("After"));
    reload(&mut launcher, &mut reloader);
    assert_eq!(launcher.titles(), Vec::<String>::new(), "the old Results can't be acted on");
    launcher.wait_for_run_answer();

    assert_eq!(launcher.titles(), ["After"]);
}

#[test]
fn a_bundle_that_fails_to_load_is_reported_and_the_previous_version_keeps_running() {
    let folder = Folder::new("broken-bundle");
    folder.save("greeter", GREETER, &greeter_opening("https://old.example"));
    let (mut launcher, mut reloader) = folder.load();

    folder.save_bundle("greeter", r#"throw new Error("half-written");"#);
    reload(&mut launcher, &mut reloader);

    assert_eq!(
        launcher.effects(),
        [Effect::Notify {
            title: "A Plugin wasn't reloaded".into(),
            message: "Greeter: Error: half-written. The previous version keeps running.".into(),
        }]
    );
    say_hi(&mut launcher);
    assert!(launcher.effects().contains(&Effect::Open { target: "https://old.example".into() }));
}

#[test]
fn only_the_changed_plugin_is_reloaded() {
    let folder = Folder::new("only-changed");
    folder.save("greeter", GREETER, &greeter_opening("https://old.example"));
    let counter = r#"{ "id": "counter", "name": "Counter", "apiVersion": 1,
        "commands": [{ "id": "count", "title": "Count Up" }], "permissions": ["open"] }"#;
    folder.save(
        "counter",
        counter,
        r#"let n = 0; export default { commands: { count: () => __ilao.open(`count ${++n}`) } };"#,
    );
    let (mut launcher, mut reloader) = folder.load();
    let count_up = |launcher: &mut Harness| {
        launcher.hotkey();
        launcher.type_text("count up");
        launcher.press(Key::Enter);
        launcher.wait_for_run_answer();
    };
    count_up(&mut launcher);

    folder.save_bundle("greeter", &greeter_opening("https://new.example"));
    reload(&mut launcher, &mut reloader);
    count_up(&mut launcher);

    assert!(launcher.effects().contains(&Effect::Open { target: "count 2".into() }), "{:?}", launcher.effects());
}

#[test]
fn a_plugin_added_while_the_launcher_runs_is_loaded() {
    let folder = Folder::new("added");
    let (mut launcher, mut reloader) = folder.load();

    folder.save("greeter", GREETER, &greeter_opening("https://hi.example"));
    reload(&mut launcher, &mut reloader);
    launcher.approve_installed();
    say_hi(&mut launcher);

    assert!(launcher.effects().contains(&Effect::Open { target: "https://hi.example".into() }));
}
