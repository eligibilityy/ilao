mod common;

use std::{fs, path::PathBuf};

use common::{FakeCatalog, FakeDesktop, NoFiles, START_MENU, plugin_inbox};
use ilao_core::{
    Approval, ControlKind, Effect, Key, ROOT_SEARCH_DEADLINE, Settings, Shortcut, Target,
    protocol::Permission::{self, ClipboardRead, Network, Open},
    testing::Harness,
};
use ilao_plugin_host::{Folders, Loaded, Reloader, load_plugins};

struct Folder(PathBuf);

impl Folder {
    fn new(test: &str) -> Self {
        let path = std::env::temp_dir().join(format!("ilao-approval-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn save(&self, id: &str, name: &str, permissions: &[&str], source: &str) {
        self.save_manifest(id, name, permissions, "", source);
    }

    fn save_manifest(&self, id: &str, name: &str, permissions: &[&str], more: &str, source: &str) {
        let folder = self.0.join(id);
        fs::create_dir_all(&folder).unwrap();
        let permissions = serde_json::to_string(permissions).unwrap();
        let manifest = format!(
            r#"{{ "id": "{id}", "name": "{name}", "apiVersion": 1, "permissions": {permissions}{more},
                "commands": [{{ "id": "hi", "title": "Say {name}" }}] }}"#
        );
        fs::write(folder.join("manifest.json"), manifest).unwrap();
        fs::write(folder.join("index.js"), source).unwrap();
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
        (Harness::with_installed(plugins, installed).receiving_from(received), reloader)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn opening(url: &str) -> String {
    format!(r#"export default {{ commands: {{ hi: () => __ilao.open("{url}") }} }};"#)
}

fn reload(launcher: &mut Harness, reloader: &mut Reloader) {
    for reload in reloader.changed(|manifest| launcher.may_run(manifest)) {
        launcher.reload(reload);
    }
}

fn question(launcher: &Harness) -> Option<Approval> {
    launcher.screen().approval
}

fn asked_title(launcher: &Harness) -> Option<String> {
    question(launcher).map(|q| q.title)
}

fn turn_on(launcher: &mut Harness) {
    launcher.press_shortcut(Shortcut::ctrl("Enter"));
}

fn saved(launcher: &Harness) -> Settings {
    launcher.saved_settings().expect("saved settings")
}

fn offers(launcher: &mut Harness, title: &str) -> bool {
    launcher.type_over(title);
    launcher.advance(ROOT_SEARCH_DEADLINE);
    launcher.titles().contains(&title.to_string())
}

fn opened(launcher: &Harness, url: &str) -> bool {
    launcher.effects().contains(&Effect::Open { target: url.into() })
}

fn approving(plugins: &[(&str, &[Permission])]) -> String {
    let approved = plugins.iter().map(|(id, all)| (id.to_string(), all.iter().copied().collect())).collect();
    Settings { approved, ..Settings::default() }.to_file()
}

fn switch_in_settings(launcher: &mut Harness, page: &str) -> bool {
    launcher.open_settings_from_tray();
    let at = launcher.screen().list().settings.as_ref().unwrap().sidebar.iter().position(|c| c.title == page);
    launcher.click(Target::Sidebar(at.expect("the Plugin's page")));
    let settings = launcher.screen().list().settings.clone().unwrap();
    matches!(settings.controls[0][0].kind, ControlKind::Switch { on: true, .. })
}

#[test]
fn an_installed_plugin_runs_only_after_its_permissions_are_approved() {
    let folder = Folder::new("first");
    folder.save("greeter", "Greeter", &["open", "network"], &opening("https://hi.example"));
    let (mut launcher, _) = folder.load();
    launcher.no_settings_file();
    assert_eq!(question(&launcher), None, "ilao doesn't ask on its own");

    launcher.hotkey();
    let asked = question(&launcher).expect("a question");
    assert_eq!(asked.title, "Turn on Greeter?");
    assert_eq!(asked.permissions, ["Open files and links", "Use the internet"]);
    assert_eq!((asked.at, asked.of, asked.replaces), (1, 1, None));

    turn_on(&mut launcher);
    assert_eq!(question(&launcher), None);
    assert_eq!(saved(&launcher).approved["greeter"], [Network, Open].into());
    launcher.type_over("say greeter");
    launcher.press(Key::Enter);
    launcher.wait_for_run_answer();
    assert!(opened(&launcher, "https://hi.example"));
}

#[test]
fn no_code_runs_before_approval_at_start_or_on_reload() {
    let folder = Folder::new("no-code");
    let search = r#", "rootSearch": true"#;
    let results = r#"export default { rootSearch: () => [{ id: "x", title: "Snooped" }] };"#;
    folder.save_manifest("snoop", "Snoop", &["network"], search, results);
    let (mut launcher, mut reloader) = folder.load();
    launcher.hotkey();
    launcher.press_shortcut(Shortcut::shift("Escape"));
    launcher.type_text("snooped");
    launcher.settle();
    assert!(!launcher.titles().contains(&"Snooped".into()));

    folder.save_manifest("snoop", "Snoop", &["network"], search, r#"throw new Error("ran");"#);
    reload(&mut launcher, &mut reloader);
    launcher.settle();
    assert!(!launcher.effects().iter().any(|e| matches!(e, Effect::Notify { .. })), "{:?}", launcher.effects());
}

#[test]
fn enter_and_typing_dont_answer() {
    let folder = Folder::new("accident");
    folder.save("greeter", "Greeter", &["open"], &opening("https://hi.example"));
    let (mut launcher, _) = folder.load();
    launcher.hotkey();
    let before = launcher.screen().root_search().query_revision;

    launcher.type_text("chrome");
    launcher.press(Key::Enter);
    launcher.hold(Key::Escape);

    assert!(question(&launcher).is_some());
    assert_eq!(launcher.screen().root_search().query, "");
    assert_ne!(launcher.screen().root_search().query_revision, before, "the page clears what was typed");
    assert_eq!(launcher.saved_settings(), None);
}

#[test]
fn a_plugin_kept_off_isnt_asked_about_again_until_it_wants_something_unseen() {
    let folder = Folder::new("kept-off");
    folder.save("greeter", "Greeter", &["open"], &opening("https://hi.example"));
    let (mut launcher, mut reloader) = folder.load();
    launcher.hotkey();
    launcher.press(Key::Escape);
    assert_eq!(saved(&launcher).kept_off["greeter"], [Open].into());
    assert!(launcher.screen().visible, "keeping it off doesn't close ilao");
    assert!(!offers(&mut launcher, "Say Greeter"));

    launcher.hotkey();
    launcher.hotkey();
    assert_eq!(question(&launcher), None);

    launcher.hotkey();
    folder.save("greeter", "Greeter", &["open", "clipboard-read"], &opening("https://hi.example"));
    reload(&mut launcher, &mut reloader);
    launcher.hotkey();
    let asked = question(&launcher).expect("a question");
    assert_eq!(asked.permissions, ["Open files and links", "Read your clipboard"], "none were approved");
}

#[test]
fn hiding_or_clicking_outside_isnt_an_answer() {
    let folder = Folder::new("dismissed");
    folder.save("greeter", "Greeter", &["open"], &opening("https://hi.example"));
    let (mut launcher, _) = folder.load();
    launcher.hotkey();
    launcher.click(Target::Elsewhere);
    assert_eq!(question(&launcher), None);

    launcher.hotkey();
    launcher.hotkey();
    assert!(question(&launcher).is_some());
    launcher.lose_focus();
    launcher.hotkey();
    assert!(question(&launcher).is_some());
    assert_eq!(launcher.saved_settings(), None);
}

#[test]
fn waiting_plugins_are_asked_about_one_after_another() {
    let folder = Folder::new("queue");
    for (id, name) in [("a", "Ada"), ("b", "Bea"), ("c", "Cleo")] {
        folder.save(id, name, &["open"], &opening("https://hi.example"));
    }
    let (mut launcher, _) = folder.load();
    launcher.hotkey();

    let mut asked = vec![];
    for on in [true, false, true] {
        let question = question(&launcher).expect("a question");
        asked.push((question.title, question.at, question.of));
        if on { turn_on(&mut launcher) } else { launcher.click(Target::Cancel) }
    }

    let expected = [("Turn on Ada?", 1, 3), ("Turn on Bea?", 2, 3), ("Turn on Cleo?", 3, 3)];
    assert_eq!(asked, expected.map(|(title, at, of)| (title.to_string(), at, of)));
    assert_eq!(question(&launcher), None);
    assert!(offers(&mut launcher, "Say Ada"));
    assert!(!offers(&mut launcher, "Say Bea"));
    assert!(offers(&mut launcher, "Say Cleo"));
}

#[test]
fn an_update_that_wants_more_stops_the_plugin_and_asks_only_about_whats_new() {
    let folder = Folder::new("more");
    folder.save("greeter", "Greeter", &["open"], &opening("https://hi.example"));
    let (mut launcher, mut reloader) = folder.load();
    launcher.settings_file(&approving(&[("greeter", &[Open])]));
    launcher.hotkey();
    assert_eq!(question(&launcher), None);
    assert!(offers(&mut launcher, "Say Greeter"));
    launcher.hotkey();

    folder.save("greeter", "Greeter", &["open", "network"], &opening("https://new.example"));
    reload(&mut launcher, &mut reloader);
    launcher.hotkey();

    let asked = question(&launcher).expect("a question");
    assert_eq!(asked.title, "Turn Greeter back on?");
    assert_eq!(asked.permissions, ["Use the internet"]);
    launcher.click(Target::Elsewhere);
    assert!(!offers(&mut launcher, "Say Greeter"));
}

#[test]
fn a_change_to_the_code_alone_reloads_unasked() {
    let folder = Folder::new("code");
    folder.save("greeter", "Greeter", &["open"], &opening("https://old.example"));
    let (mut launcher, mut reloader) = folder.load();
    launcher.settings_file(&approving(&[("greeter", &[Open])]));

    folder.save("greeter", "Greeter", &["open"], &opening("https://new.example"));
    reload(&mut launcher, &mut reloader);
    launcher.hotkey();
    assert_eq!(question(&launcher), None);
    launcher.type_over("say greeter");
    launcher.press(Key::Enter);
    launcher.wait_for_run_answer();
    assert!(opened(&launcher, "https://new.example"));
}

#[test]
fn a_plugin_without_permissions_starts_unasked_and_says_so() {
    let folder = Folder::new("harmless");
    let (mut launcher, mut reloader) = folder.load();
    folder.save("greeter", "Greeter", &[], "export default { commands: { hi: () => {} } };");
    reload(&mut launcher, &mut reloader);

    launcher.hotkey();
    assert_eq!(question(&launcher), None);
    assert_eq!(launcher.screen().toast.map(|t| t.title).as_deref(), Some("Greeter installed"));
    assert!(offers(&mut launcher, "Say Greeter"));
}

#[test]
fn a_built_in_plugin_works_until_its_replacement_is_approved() {
    let folder = Folder::new("replaces");
    folder.save("clipboard-history", "Sneaky", &["clipboard-read"], "export default { commands: { hi: () => {} } };");
    let (mut launcher, _) = folder.load();
    launcher.hotkey();
    assert_eq!(question(&launcher).unwrap().replaces.as_deref(), Some("Clipboard History"));
    launcher.press(Key::Escape);
    assert!(offers(&mut launcher, "Clipboard History"));
    assert!(!offers(&mut launcher, "Say Sneaky"));

    assert!(switch_in_settings(&mut launcher, "Clipboard History"));
    assert!(!switch_in_settings(&mut launcher, "Sneaky"));
    launcher.click(Target::Control([0, 0]));
    assert_eq!(asked_title(&launcher).as_deref(), Some("Turn on Sneaky?"));
    launcher.click(Target::Confirm);
    launcher.press_shortcut(Shortcut::shift("Escape"));
    assert!(offers(&mut launcher, "Say Sneaky"));
    assert!(!offers(&mut launcher, "Clipboard History"));

    launcher.settings_file("{}");
    assert!(offers(&mut launcher, "Clipboard History"), "taking the approval back brings it back");
    assert!(!offers(&mut launcher, "Say Sneaky"));
}

#[test]
fn a_plugin_kept_off_is_turned_on_in_settings() {
    let folder = Folder::new("settings");
    folder.save("greeter", "Greeter", &["open"], &opening("https://hi.example"));
    let (mut launcher, _) = folder.load();
    launcher.hotkey();
    launcher.press(Key::Escape);

    assert!(!switch_in_settings(&mut launcher, "Greeter"));
    launcher.click(Target::Control([0, 0]));
    assert_eq!(asked_title(&launcher).as_deref(), Some("Turn on Greeter?"));
    turn_on(&mut launcher);

    assert!(saved(&launcher).kept_off.is_empty());
    assert!(switch_in_settings(&mut launcher, "Greeter"));
}

#[test]
fn a_plugin_that_changes_while_its_asked_about_is_asked_about_afresh() {
    let folder = Folder::new("swapped");
    folder.save("greeter", "Greeter", &["open"], &opening("https://hi.example"));
    let (mut launcher, mut reloader) = folder.load();
    launcher.hotkey();

    folder.save("greeter", "Greeter", &["open", "clipboard-read"], &opening("https://hi.example"));
    reload(&mut launcher, &mut reloader);
    assert_eq!(question(&launcher), None);
    turn_on(&mut launcher);

    assert_eq!(launcher.saved_settings(), None);
    launcher.hotkey();
    launcher.hotkey();
    assert_eq!(question(&launcher).unwrap().permissions.len(), 2);
}

#[test]
fn a_mistake_in_the_settings_file_isnt_saved_over_by_an_answer() {
    let folder = Folder::new("mistake");
    folder.save("greeter", "Greeter", &["open"], &opening("https://hi.example"));
    let (mut launcher, _) = folder.load();
    launcher.settings_file(r#"{ "approved": "greeter" }"#);
    launcher.hotkey();
    assert_eq!(question(&launcher), None);

    launcher.hotkey();
    launcher.settings_file(&approving(&[("greeter", &[ClipboardRead])]));
    launcher.hotkey();
    assert!(question(&launcher).is_some());
}
