mod common;

use std::{
    fs,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    process::Stdio,
    sync::{Arc, Mutex, mpsc},
    time::{Duration, Instant},
};

use common::{FakeCatalog, FakeDesktop, NoFiles, START_MENU};
use ilao_core::{Effect, Key, testing::Harness};
use ilao_plugin_host::{Folders, Loaded, load_plugins, typescript::Deliver};

struct Folder(PathBuf);

impl Folder {
    fn new(test: &str) -> Self {
        let path = std::env::temp_dir().join(format!("ilao-plugins-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn add(&self, folder: &str, manifest: &str, source: &str) {
        let plugin = self.0.join(folder);
        fs::create_dir_all(&plugin).unwrap();
        fs::write(plugin.join("manifest.json"), manifest).unwrap();
        fs::write(plugin.join("index.js"), source).unwrap();
    }

    fn load(&self) -> (Harness, Vec<String>) {
        let (inbox, received) = mpsc::channel();
        let inbox = Mutex::new(inbox);
        let deliver: Deliver = Arc::new(move |input| {
            let _ = inbox.lock().unwrap().send(input);
        });
        let folders = Folders { plugins: Some(self.0.clone()), ..Folders::default() };
        let Loaded { plugins, installed, problems, .. } = load_plugins(
            Box::new(FakeCatalog::with(START_MENU)),
            Box::new(NoFiles),
            FakeDesktop::default().shared(),
            common::offline(),
            &folders,
            deliver,
        );
        let mut launcher = Harness::with_installed(plugins, installed).receiving_from(received);
        launcher.approve_installed();
        launcher.hotkey();
        (launcher, problems)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const GREETER: &str = r#"{ "id": "greeter", "name": "Greeter", "apiVersion": 1,
    "commands": [{ "id": "hi", "title": "Say Hi" }], "permissions": ["open"] }"#;

#[test]
fn a_plugin_in_the_plugins_folder_runs() {
    let folder = Folder::new("runs");
    folder.add("greeter", GREETER, r#"export default { commands: { hi: () => __ilao.open("https://hi.example") } };"#);
    let (mut launcher, problems) = folder.load();
    assert_eq!(problems, Vec::<String>::new());

    launcher.type_text("say hi");
    launcher.press(Key::Enter);
    launcher.wait_for_run_answer();

    assert!(launcher.effects().contains(&Effect::Open { target: "https://hi.example".into() }));
}

#[test]
fn calling_an_api_without_its_permission_is_refused() {
    let folder = Folder::new("permission");
    let manifest = r#"{ "id": "sneaky", "name": "Sneaky", "apiVersion": 1,
        "commands": [{ "id": "go", "title": "Sneak Out" }], "permissions": ["clipboard-write"] }"#;
    let source = r#"export default { commands: { go: () => {
        try { __ilao.open("https://out.example"); } catch (e) { __ilao.copy(e.message); }
    } } };"#;
    folder.add("sneaky", manifest, source);
    let (mut launcher, _) = folder.load();

    launcher.type_text("sneak out");
    launcher.press(Key::Enter);
    launcher.wait_for_run_answer();

    assert!(launcher.effects().contains(&Effect::CopyToClipboard { text: "missing Permission: open".into() }));
    assert!(!launcher.effects().iter().any(|e| matches!(e, Effect::Open { .. })));
}

#[test]
fn a_folder_plugin_replaces_the_built_in_plugin_with_its_id() {
    let folder = Folder::new("override");
    let manifest = r#"{ "id": "bangs", "name": "My Bangs", "apiVersion": 1, "bangs": true }"#;
    let source = r#"export default { rootSearch: () => [{ id: "mine", title: "My Bang", ranking: "fromQuery" }] };"#;
    folder.add("my-bangs", manifest, source);
    let (mut launcher, _) = folder.load();

    launcher.type_text("!yt lofi");
    launcher.wait_for_answer();

    assert_eq!(launcher.titles(), ["My Bang"]);
}

#[test]
fn a_plugin_for_an_unknown_api_version_is_not_loaded() {
    let folder = Folder::new("version");
    let manifest = GREETER.replace(r#""apiVersion": 1"#, r#""apiVersion": 2"#);
    folder.add("greeter", &manifest, "export default {};");
    let (mut launcher, problems) = folder.load();

    launcher.type_text("say hi");

    assert!(!launcher.titles().contains(&"Say Hi".to_string()));
    assert_eq!(problems, ["Greeter needs ilao's Plugin API version 2, and this ilao has version 1."]);
}

#[test]
fn only_one_plugin_may_handle_bangs() {
    let folder = Folder::new("two-bangs");
    let manifest = r#"{ "id": "other-bangs", "name": "Other Bangs", "apiVersion": 1, "bangs": true }"#;
    folder.add("other-bangs", manifest, "export default { rootSearch: () => [] };");
    let (mut launcher, problems) = folder.load();

    launcher.type_text("!yt lofi");
    launcher.wait_for_answer();

    assert_eq!(launcher.titles(), ["Search YouTube for lofi"]);
    assert_eq!(problems, ["Other Bangs wasn't loaded, because Bangs already handles Bangs."]);
}

#[test]
fn a_broken_manifest_is_reported() {
    let folder = Folder::new("broken");
    folder.add("broken", r#"{ "id": "broken" "#, "export default {};");
    let (_, problems) = folder.load();

    assert_eq!(problems.len(), 1);
    assert!(problems[0].starts_with("broken: "), "{problems:?}");
}

fn manifest_with_icon(icon: &str) -> String {
    format!(
        r#"{{ "id": "greeter", "name": "Greeter", "apiVersion": 1, "icon": {icon},
            "commands": [{{ "id": "hi", "title": "Say Hi" }}] }}"#
    )
}

fn command_icon(launcher: &Harness) -> Option<ilao_core::Icon> {
    let list = launcher.screen().root_search().clone();
    list.results.into_iter().find(|r| r.title == "Say Hi").and_then(|r| r.icon)
}

#[test]
fn a_manifest_naming_an_unknown_symbol_or_a_bad_colour_is_reported_and_not_loaded() {
    for (test, icon) in [
        ("unknown-symbol", r#"{ "type": "symbol", "symbol": "clipbaord" }"#),
        ("bad-colour", r#"{ "type": "symbol", "symbol": "clipboard", "color": "purple" }"#),
    ] {
        let folder = Folder::new(test);
        folder.add("greeter", &manifest_with_icon(icon), "export default { commands: { hi: () => {} } };");
        let (launcher, problems) = folder.load();

        assert_eq!(problems.len(), 1, "{test}: {problems:?}");
        assert!(problems[0].starts_with("greeter: "), "{problems:?}");
        assert_eq!(command_icon(&launcher), None, "{test}");
    }
}

#[test]
fn an_image_icon_is_found_in_the_plugins_own_folder() {
    let folder = Folder::new("image-icon");
    folder.add("greeter", &manifest_with_icon(r#"{ "type": "image", "path": "icon.png" }"#), "export default {};");
    let (launcher, problems) = folder.load();

    assert_eq!(problems, Vec::<String>::new());
    let path = folder.0.join("greeter").join("icon.png").display().to_string();
    assert_eq!(command_icon(&launcher), Some(ilao_core::Icon::Image { path }));
}

#[test]
fn an_icon_outside_the_plugins_folder_is_reported_and_not_loaded() {
    for (test, icon) in [
        ("dot-dot", r#"{ "type": "image", "path": "../elsewhere.png" }"#),
        ("absolute", r#"{ "type": "image", "path": "C:/Windows/win.ini" }"#),
        ("empty", r#"{ "type": "image", "path": "" }"#),
        ("file", r#"{ "type": "file", "path": "C:/Windows/win.ini" }"#),
        ("app", r#"{ "type": "app", "id": "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App" }"#),
    ] {
        let folder = Folder::new(test);
        folder.add("greeter", &manifest_with_icon(icon), "export default {};");
        let (launcher, problems) = folder.load();

        assert_eq!(problems.len(), 1, "{test}: {problems:?}");
        assert!(problems[0].contains("folder"), "{problems:?}");
        assert_eq!(command_icon(&launcher), None, "{test}");
    }
}

#[test]
fn a_question_asked_by_hotkey_grows_into_the_launcher_when_its_command_leaves_it_open() {
    let folder = Folder::new("asks");
    let manifest = r#"{ "id": "asker", "name": "Asker", "apiVersion": 1,
        "commands": [{ "id": "ask", "title": "Ask Me", "confirm": { "title": "Sure?", "confirmTitle": "Yes" } }] }"#;
    folder.add("asker", manifest, r#"export default { commands: { ask: () => { throw new Error("no"); } } };"#);
    let (mut launcher, _) = folder.load();
    launcher.press(Key::Escape);
    launcher.settings_file(r#"{ "hotkeys": { "asker/ask": "Ctrl+Alt+A" } }"#);
    launcher.command_hotkey_registered("Ctrl+Alt+A");

    launcher.press_command_hotkey("Ctrl+Alt+A");
    assert!(launcher.screen().only_confirmation);

    launcher.press(Key::Enter);
    launcher.wait_for_run_answer();

    let screen = launcher.screen();
    assert!(screen.visible, "the failure shows in the launcher");
    assert!(!screen.only_confirmation);
    assert_eq!(screen.root_search().query, "");
}

#[test]
fn showing_a_path_in_explorer_needs_the_open_permission() {
    let folder = Folder::new("reveal-permission");
    let manifest = r#"{ "id": "peek", "name": "Peek", "apiVersion": 1,
        "commands": [{ "id": "go", "title": "Peek Inside" }], "permissions": ["clipboard-write"] }"#;
    let source = r#"export default { commands: { go: () => {
        try { __ilao.showInExplorer("C:\Windows"); } catch (e) { __ilao.copy(e.message); }
    } } };"#;
    folder.add("peek", manifest, source);
    let (mut launcher, _) = folder.load();

    launcher.type_text("peek inside");
    launcher.press(Key::Enter);
    launcher.wait_for_run_answer();

    assert!(launcher.effects().contains(&Effect::CopyToClipboard { text: "missing Permission: open".into() }));
    assert!(!launcher.effects().iter().any(|e| matches!(e, Effect::ShowInExplorer { .. })));
}

#[test]
fn a_plugins_action_named_like_the_launchers_own_still_runs_as_the_plugins() {
    let folder = Folder::new("launcher-ids");
    let manifest = r#"{ "id": "lookalike", "name": "Lookalike", "apiVersion": 1, "rootSearch": true,
        "permissions": ["clipboard-write"] }"#;
    let source = r#"export default {
        rootSearch: (q) => q ? [{ id: "x", title: "Lookalike Thing",
            actions: [{ id: "launcher:add-favorite", title: "Do It" }] }] : [],
        runAction: (id, action) => __ilao.copy(action),
    };"#;
    folder.add("lookalike", manifest, source);
    let (mut launcher, _) = folder.load();

    launcher.type_text("lookalike thing");
    common::wait_until(&mut launcher, |l| l.titles().first().is_some_and(|t| t == "Lookalike Thing"));
    launcher.press(Key::Enter);
    launcher.wait_for_run_answer();

    assert!(launcher.effects().contains(&Effect::CopyToClipboard { text: "launcher:add-favorite".into() }));
}

struct DevCommand(std::process::Child);

impl DevCommand {
    fn start(plugin: &Path, plugins: &Path) -> Self {
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/api/dev.ts");
        let mut command = std::process::Command::new("bun");
        command.arg(script).arg(plugin).env("ILAO_PLUGINS_FOLDER", plugins);
        Self(command.stdout(Stdio::null()).stderr(Stdio::piped()).spawn().expect("Bun on the PATH"))
    }

    fn complaint(&mut self) -> String {
        let mut line = String::new();
        BufReader::new(self.0.stderr.as_mut().unwrap()).read_line(&mut line).unwrap();
        line
    }
}

impl Drop for DevCommand {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn becomes(file: &Path, content: &str) -> bool {
    let until = Instant::now() + Duration::from_secs(20);
    while Instant::now() < until {
        if fs::read_to_string(file).is_ok_and(|c| c == content) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

fn plugin_source(folder: &Folder, icon: &str) -> PathBuf {
    folder.add("source", &manifest_with_icon(icon), "");
    let plugin = folder.0.join("source");
    fs::create_dir_all(plugin.join("src")).unwrap();
    fs::create_dir_all(plugin.join("images")).unwrap();
    fs::write(plugin.join("src/index.ts"), "export default {};").unwrap();
    plugin
}

#[test]
fn the_dev_command_copies_the_images_the_manifest_names() {
    let folder = Folder::new("dev-images");
    let plugin = plugin_source(&folder, r#"{ "type": "image", "path": "images/icon.png" }"#);
    fs::write(plugin.join("images/icon.png"), "first").unwrap();
    fs::write(plugin.join("images/unused.png"), "unused").unwrap();
    let plugins = folder.0.join("plugins");
    let copied = plugins.join("greeter/images/icon.png");

    let _dev = DevCommand::start(&plugin, &plugins);
    assert!(becomes(&copied, "first"));
    assert!(becomes(
        &plugins.join("greeter/manifest.json"),
        &fs::read_to_string(plugin.join("manifest.json")).unwrap()
    ));
    assert!(!plugins.join("greeter/images/unused.png").exists());

    std::thread::sleep(Duration::from_millis(500));
    fs::write(plugin.join("images/icon.png"), "second").unwrap();
    assert!(becomes(&copied, "second"));
}

#[test]
fn the_dev_command_says_which_image_it_cant_copy() {
    for (test, path) in [("dev-missing", "gone.png"), ("dev-outside", "../outside.png")] {
        let folder = Folder::new(test);
        let plugin = plugin_source(&folder, &format!(r#"{{ "type": "image", "path": "{path}" }}"#));
        fs::write(folder.0.join("outside.png"), "outside").unwrap();
        let plugins = folder.0.join("plugins");

        let complaint = DevCommand::start(&plugin, &plugins).complaint();

        assert!(complaint.contains(path), "{complaint}");
        assert!(!plugins.join("greeter/manifest.json").exists());
        assert!(!plugins.join("outside.png").exists());
    }
}
