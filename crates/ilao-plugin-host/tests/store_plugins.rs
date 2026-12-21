mod common;

use std::{collections::BTreeMap, fs, path::PathBuf, sync::Mutex};

use common::{FakeCatalog, FakeDesktop, NoFiles, plugin_inbox};
use ilao_core::{
    Accessory, Approval, Effect, Icon, Key, NotPlaced, ROOT_SEARCH_DEADLINE, Settings, Shortcut, Target,
    protocol::SettingValue, testing::Harness,
};
use ilao_plugin_host::{
    Folders, Loaded, Reloader, load_plugins,
    packages::{Download, download_plugin, sha256},
};
use serde_json::{Value, json};

const BASE: &str = "https://store.example";

#[derive(Default)]
struct Site(Mutex<BTreeMap<String, Vec<u8>>>);

impl Download for Site {
    fn download(&self, address: &str, _most: u64) -> Result<Vec<u8>, String> {
        self.0.lock().unwrap().get(address).cloned().ok_or_else(|| "404".into())
    }
}

struct Pc {
    folder: PathBuf,
    site: Site,
    launcher: Harness,
    reloader: Reloader,
    done: usize,
}

impl Drop for Pc {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.folder);
    }
}

fn started(folder: &std::path::Path) -> (Harness, Reloader) {
    let (deliver, received) = plugin_inbox();
    let folders = Folders {
        plugins: Some(folder.join("plugins")),
        data: Some(folder.join("data")),
        cache: Some(folder.join("cache")),
    };
    let Loaded { plugins, installed, problems, reloader } = load_plugins(
        Box::new(FakeCatalog::with(&["Paint"])),
        Box::new(NoFiles),
        FakeDesktop::default().shared(),
        common::offline(),
        &folders,
        deliver,
    );
    assert_eq!(problems, Vec::<String>::new());
    (Harness::with_installed(plugins, installed).receiving_from(received), reloader)
}

impl Pc {
    fn new(test: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("ilao-store-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(folder.join("plugins")).unwrap();
        let (mut launcher, reloader) = started(&folder);
        launcher.store_files(None, None);
        launcher.no_settings_file();
        launcher.hotkey();
        Self { folder, site: Site::default(), launcher, reloader, done: 0 }
    }

    /// Starts ilao again with what it saved.
    fn restart(&mut self, catalogue: &Value) {
        self.carry_out();
        let effects = self.launcher.effects();
        let installed = effects.iter().rev().find_map(|e| match e {
            Effect::SaveInstalled { text } => Some(text.clone()),
            _ => None,
        });
        let settings = self.launcher.saved_settings().unwrap_or_default().to_file();
        (self.launcher, self.reloader) = started(&self.folder);
        self.done = 0;
        self.launcher.store_files(installed.as_deref(), None);
        self.launcher.settings_file(&settings);
        self.publish(catalogue);
    }

    fn carry_out(&mut self) {
        while let Some(effect) = self.launcher.effects().get(self.done).cloned() {
            self.done += 1;
            match effect {
                Effect::DownloadPlugin { id, files } => {
                    let folder = self.folder.join("downloaded").join(&id);
                    let arrived = download_plugin(&self.site, BASE, &files, &folder).is_ok();
                    self.launcher.plugin_downloaded(&id, arrived);
                }
                Effect::PlacePlugin { id, replacing } => {
                    let folder = self.folder.join("downloaded").join(&id);
                    let may_run = |manifest: &_| self.launcher.may_run(manifest);
                    match self.reloader.place(&id, &folder, replacing.as_ref(), may_run) {
                        Ok(reloads) => reloads.into_iter().for_each(|r| self.launcher.reload(r)),
                        Err(why) => self.launcher.plugin_not_placed(&id, why),
                    }
                }
                Effect::DeletePlugin { id, and_data } => self.reloader.delete(&id, and_data).unwrap(),
                _ => {}
            }
        }
    }

    fn publish(&mut self, catalogue: &Value) {
        self.launcher.unsigned_catalogue(&catalogue.to_string());
        self.carry_out();
    }

    fn folder_changed(&mut self) {
        for reload in self.reloader.changed(|manifest| self.launcher.may_run(manifest)) {
            self.launcher.reload(reload);
        }
        self.carry_out();
    }

    fn package(&self, plugin: &Package) -> Value {
        let mut manifest = json!({
            "id": plugin.id, "name": plugin.name, "apiVersion": 1, "permissions": plugin.permissions,
            "commands": [{ "id": "hi", "title": format!("Say {}", plugin.name) }],
            "settings": [{ "id": "who", "title": "Who", "kind": { "type": "text" } }],
        });
        if let Some(image) = plugin.image {
            manifest["icon"] = json!({ "type": "image", "path": image });
        }
        let source = format!(
            "export default {{ commands: {{ hi: () => __ilao.open(\"{}\") }} }};{}",
            plugin.opens, plugin.extra
        );
        let mut files = vec![("manifest.json", manifest.to_string().into_bytes()), ("index.js", source.into_bytes())];
        files.extend(plugin.image.map(|image| (image, vec![1, 2, 255])));
        let packed: Vec<Value> = files
            .into_iter()
            .map(|(path, bytes)| {
                let url = format!("files/{}/{path}", sha256(&bytes));
                let file = json!({ "path": path, "url": url, "sha256": sha256(&bytes), "size": bytes.len() });
                self.site.0.lock().unwrap().insert(format!("{BASE}/{url}"), bytes);
                file
            })
            .collect();
        json!({
            "id": plugin.id, "name": plugin.name, "description": "Says it.", "author": "someone", "license": "MIT",
            "updated": "2026-12-21T03:55:33.000Z", "needs": "0.1.0", "readme": "Needs no setup.",
            "icon": manifest.get("icon").cloned().unwrap_or(json!({ "type": "symbol", "symbol": "bell" })),
            "commands": [format!("Say {}", plugin.name)], "permissions": plugin.permissions, "files": packed,
        })
    }

    fn open_store(&mut self) {
        self.to_root_search();
        self.launcher.type_over("store");
        self.launcher.press(Key::Enter);
    }

    fn enter(&mut self) {
        self.launcher.press(Key::Enter);
        self.carry_out();
    }

    fn yes(&mut self) {
        self.launcher.press_shortcut(Shortcut::ctrl("Enter"));
        self.carry_out();
    }

    fn no(&mut self) {
        self.launcher.press(Key::Escape);
        self.carry_out();
    }

    fn act(&mut self, action: &str) {
        self.launcher.press_shortcut(Shortcut::ctrl("K"));
        self.launcher.type_text(action);
        self.enter();
    }

    fn offered(&mut self) -> Vec<String> {
        self.launcher.press_shortcut(Shortcut::ctrl("K"));
        let panel = self.launcher.screen().action_panel;
        self.launcher.press(Key::Escape);
        panel.map(|p| p.actions.into_iter().map(|a| a.title).collect()).unwrap_or_default()
    }

    fn choose(&mut self, filter: &str) {
        self.launcher.press_shortcut(Shortcut::ctrl("P"));
        self.launcher.type_text(filter);
        self.launcher.press(Key::Enter);
    }

    fn reopen(&mut self) {
        self.launcher.lose_focus();
        self.launcher.hotkey();
        self.carry_out();
    }

    fn to_root_search(&mut self) {
        if !self.launcher.screen().visible {
            self.launcher.hotkey();
        }
        self.launcher.press_shortcut(Shortcut::shift("Escape"));
    }

    fn question(&self) -> Option<Approval> {
        self.launcher.screen().approval
    }

    fn asked(&self) -> Option<String> {
        self.question().map(|q| q.title)
    }

    fn tag(&self) -> Option<String> {
        let accessories = self.launcher.screen().list().results[0].accessories.clone();
        accessories.into_iter().find_map(|a| if let Accessory::Tag { text, .. } = a { Some(text) } else { None })
    }

    fn detail(&self) -> String {
        self.launcher.screen().list().detail.clone().unwrap().markdown
    }

    fn toast(&self) -> String {
        self.launcher.screen().toast.map(|t| t.title).unwrap_or_default()
    }

    fn settings(&self) -> Settings {
        self.launcher.saved_settings().unwrap_or_default()
    }

    fn installed(&self, file: &str) -> Option<String> {
        fs::read_to_string(self.folder.join("plugins/greeter").join(file)).ok()
    }

    /// Whether the Command is there, and what it opens.
    fn runs(&mut self) -> Option<String> {
        self.to_root_search();
        self.launcher.type_over("say greeter");
        self.launcher.advance(ROOT_SEARCH_DEADLINE);
        if self.launcher.titles().first().map(String::as_str) != Some("Say Greeter") {
            return None;
        }
        self.launcher.press(Key::Enter);
        self.launcher.wait_for_run_answer();
        self.launcher.effects().iter().rev().find_map(|e| match e {
            Effect::Open { target } => Some(target.clone()),
            _ => None,
        })
    }
}

#[derive(Clone)]
struct Package {
    id: &'static str,
    name: &'static str,
    permissions: &'static [&'static str],
    opens: &'static str,
    extra: &'static str,
    image: Option<&'static str>,
}

const GREETER: Package = Package {
    id: "greeter",
    name: "Greeter",
    permissions: &["open"],
    opens: "https://one.example",
    extra: "",
    image: None,
};

fn catalogue(published: &str, plugins: Vec<Value>) -> Value {
    json!({ "format": 1, "published": published, "plugins": plugins, "themes": [], "removed": [] })
}

fn with_greeter(test: &str) -> Pc {
    let mut pc = Pc::new(test);
    pc.open_store();
    let greeter = pc.package(&GREETER);
    pc.publish(&catalogue("2026-12-21", vec![greeter]));
    pc
}

fn with_greeter_installed(test: &str) -> Pc {
    let mut pc = with_greeter(test);
    pc.enter();
    pc.yes();
    assert_eq!(pc.toast(), "Greeter installed");
    pc
}

#[test]
fn installing_asks_for_its_permissions_first_and_then_it_runs() {
    let mut pc = with_greeter("install");
    assert_eq!(pc.launcher.screen().list().sections[0].title, "Plugins");
    assert_eq!(pc.launcher.screen().list().primary_action.as_deref(), Some("Install"));
    let detail = pc.detail();
    assert!(detail.contains("### Commands\n\n- Say Greeter"), "{detail}");
    assert!(detail.contains("### Permissions\n\n- Open files and links"), "{detail}");
    assert!(detail.ends_with("Needs no setup."), "{detail}");

    pc.enter();
    let question = pc.question().unwrap();
    assert_eq!(question.title, "Install Greeter?");
    assert_eq!(question.permissions, ["Open files and links"]);
    assert_eq!((question.confirm.as_str(), question.cancel.as_str()), ("Install", "Cancel"));
    assert_eq!(pc.installed("index.js"), None, "nothing is downloaded yet");

    pc.yes();
    assert_eq!(pc.toast(), "Greeter installed");
    assert_eq!(pc.tag().as_deref(), Some("Installed"));
    assert_eq!(pc.launcher.screen().list().primary_action.as_deref(), Some("Open Settings"));
    assert_eq!(pc.asked(), None);
    assert_eq!(pc.runs().as_deref(), Some("https://one.example"));
}

#[test]
fn cancelling_installs_nothing() {
    let mut pc = with_greeter("cancel");
    pc.enter();
    pc.no();
    assert_eq!(pc.asked(), None);
    assert_eq!(pc.installed("index.js"), None);
    assert_eq!(pc.settings().approved.len(), 0);
    assert_eq!(pc.tag(), None);
}

#[test]
fn a_plugin_that_wants_nothing_installs_without_asking() {
    let mut pc = Pc::new("no-permissions");
    pc.open_store();
    let plain = pc.package(&Package { permissions: &[], ..GREETER });
    pc.publish(&catalogue("2026-12-21", vec![plain]));
    pc.enter();
    assert_eq!(pc.asked(), None);
    assert_eq!(pc.toast(), "Greeter installed");
}

#[test]
fn it_says_installing_until_the_download_is_done() {
    let mut pc = with_greeter("working");
    pc.enter();
    pc.launcher.press_shortcut(Shortcut::ctrl("Enter"));
    assert_eq!(pc.toast(), "Installing Greeter");
    assert_eq!(pc.tag().as_deref(), Some("Installing"));
    pc.launcher.press(Key::Enter);
    pc.carry_out();
    assert_eq!(pc.toast(), "Greeter installed");
}

#[test]
fn a_file_that_isnt_what_the_catalogue_says_installs_nothing() {
    let mut pc = with_greeter("tampered");
    for bytes in pc.site.0.lock().unwrap().values_mut() {
        let last = bytes.len() - 1;
        bytes[last] = b' ';
    }
    pc.enter();
    pc.yes();
    assert_eq!(pc.toast(), "Couldn't install Greeter");
    assert_eq!(pc.installed("manifest.json"), None);
    assert!(!pc.settings().approved.contains_key("greeter"), "what it wanted isn't approved");
    assert_eq!(pc.tag(), None);
    assert!(!pc.folder.join("downloaded/greeter").exists());
}

#[test]
fn a_plugin_that_doesnt_start_leaves_nothing_behind() {
    let mut pc = Pc::new("broken");
    pc.open_store();
    let broken = pc.package(&Package { extra: "throw new Error('no');", ..GREETER });
    pc.publish(&catalogue("2026-12-21", vec![broken]));
    pc.enter();
    pc.yes();
    assert_eq!(pc.toast(), "Couldn't install Greeter");
    assert_eq!(pc.installed("index.js"), None);
    assert!(!pc.settings().approved.contains_key("greeter"));

    let fixed = pc.package(&GREETER);
    pc.publish(&catalogue("2026-12-22", vec![fixed]));
    pc.enter();
    pc.yes();
    assert_eq!(pc.toast(), "Greeter installed");
}

#[test]
fn an_update_that_wants_nothing_new_installs_on_its_own() {
    let mut pc = with_greeter_installed("update");
    let newer = pc.package(&Package { opens: "https://two.example", ..GREETER });
    pc.publish(&catalogue("2026-12-22", vec![newer]));
    assert_eq!(pc.asked(), None);
    assert_eq!(pc.tag().as_deref(), Some("Installed"));
    assert_eq!(pc.runs().as_deref(), Some("https://two.example"));
}

#[test]
fn an_update_that_wants_more_waits_for_the_user_while_the_old_version_runs() {
    let mut pc = with_greeter_installed("update-asks");
    let more = Package { opens: "https://two.example", permissions: &["open", "network"], ..GREETER };
    let newer = catalogue("2026-12-22", vec![pc.package(&more)]);
    pc.publish(&newer);
    assert_eq!(pc.asked(), None, "it doesn't interrupt");
    assert_eq!(pc.tag().as_deref(), Some("Update"));

    pc.reopen();
    let question = pc.question().unwrap();
    assert_eq!(question.title, "Update Greeter?");
    assert_eq!(question.permissions, ["Use the internet"]);
    assert_eq!(question.cancel, "Skip Update");
    pc.no();
    pc.reopen();
    assert_eq!(pc.asked(), None, "it asks once");
    pc.restart(&newer);
    pc.reopen();
    assert_eq!(pc.asked(), None, "also after ilao starts again");
    assert_eq!(pc.runs().as_deref(), Some("https://one.example"));

    pc.open_store();
    pc.enter();
    assert_eq!(pc.asked().as_deref(), Some("Update Greeter?"), "the Store still offers it");
    pc.yes();
    assert_eq!(pc.toast(), "Greeter updated");
    assert_eq!(pc.runs().as_deref(), Some("https://two.example"));
}

#[test]
fn an_update_that_doesnt_start_keeps_the_old_one_running() {
    let mut pc = with_greeter_installed("update-broken");
    let broken = pc.package(&Package { extra: "throw new Error('no');", ..GREETER });
    pc.publish(&catalogue("2026-12-22", vec![broken]));
    assert_eq!(pc.runs().as_deref(), Some("https://one.example"));

    let fixed = pc.package(&Package { opens: "https://three.example", ..GREETER });
    pc.publish(&catalogue("2026-12-23", vec![fixed]));
    assert_eq!(pc.runs().as_deref(), Some("https://three.example"));
}

#[test]
fn a_copy_the_user_changed_is_never_overwritten() {
    let mut pc = with_greeter_installed("edited");
    let mine = "export default { commands: { hi: () => __ilao.open(\"https://mine.example\") } };";
    fs::write(pc.folder.join("plugins/greeter/index.js"), mine).unwrap();
    pc.folder_changed();
    let newer = pc.package(&Package { opens: "https://two.example", ..GREETER });
    pc.publish(&catalogue("2026-12-22", vec![newer]));
    assert_eq!(pc.installed("index.js").as_deref(), Some(mine));
    assert!(pc.detail().contains("You changed this Plugin"), "{}", pc.detail());
}

#[test]
fn a_file_the_user_added_stops_an_update_too() {
    let mut pc = with_greeter_installed("added");
    fs::write(pc.folder.join("plugins/greeter/notes.txt"), "mine").unwrap();
    let newer = pc.package(&Package { opens: "https://two.example", ..GREETER });
    pc.publish(&catalogue("2026-12-22", vec![newer]));
    assert_eq!(pc.installed("notes.txt").as_deref(), Some("mine"));
    assert_eq!(pc.runs().as_deref(), Some("https://one.example"));
}

#[test]
fn the_users_own_plugin_with_the_same_id_is_left_alone() {
    let mut pc = Pc::new("own");
    let own = pc.folder.join("plugins/greeter");
    fs::create_dir_all(&own).unwrap();
    fs::write(own.join("manifest.json"), "not finished yet").unwrap();
    pc.open_store();
    let greeter = pc.package(&GREETER);
    pc.publish(&catalogue("2026-12-21", vec![greeter]));
    pc.enter();
    pc.yes();
    assert_eq!(pc.toast(), "Couldn't install Greeter");
    assert_eq!(pc.installed("manifest.json").as_deref(), Some("not finished yet"));
    assert!(!pc.settings().approved.contains_key("greeter"));

    let manifest = r#"{ "id": "greeter", "name": "Mine", "apiVersion": 1 }"#;
    fs::write(own.join("manifest.json"), manifest).unwrap();
    fs::write(own.join("index.js"), "export default {};").unwrap();
    pc.folder_changed();
    assert_eq!(pc.tag().as_deref(), Some("Your Own"));
    assert!(!pc.offered().iter().any(|a| a == "Install" || a == "Uninstall"));
}

#[test]
fn uninstalling_removes_everything_it_had() {
    let mut pc = with_greeter_installed("uninstall");
    pc.runs();
    let mut settings = pc.settings();
    settings.hotkeys.insert("greeter/hi".into(), "Ctrl+Alt+G".into());
    settings.plugins.insert("greeter".into(), [("who".into(), SettingValue::text("me"))].into());
    settings.disabled.insert("greeter/hi".into());
    settings.disabled.insert("greeters/hi".into());
    pc.launcher.settings_file(&settings.to_file());
    for stored in ["data/greeter", "cache/greeter", "data/greeters"] {
        fs::create_dir_all(pc.folder.join(stored)).unwrap();
    }

    pc.open_store();
    pc.act("Uninstall");
    let confirmation = pc.launcher.screen().confirmation.unwrap();
    assert_eq!(confirmation.message.as_deref(), Some("This also deletes its data, settings and Hotkeys."));
    pc.launcher.click(Target::Confirm);
    pc.carry_out();

    assert_eq!(pc.toast(), "Greeter uninstalled");
    assert_eq!(pc.tag(), None);
    for gone in ["plugins/greeter", "data/greeter", "cache/greeter"] {
        assert!(!pc.folder.join(gone).exists(), "{gone}");
    }
    assert!(pc.folder.join("data/greeters").exists());
    let settings = pc.settings();
    assert!(settings.approved.is_empty() && settings.hotkeys.is_empty() && settings.plugins.is_empty());
    assert_eq!(settings.disabled.into_iter().collect::<Vec<_>>(), ["greeters/hi"]);
    assert_eq!(pc.runs(), None);

    pc.open_store();
    pc.enter();
    pc.yes();
    assert_eq!(pc.toast(), "Greeter installed", "it can come back");
    assert_eq!(pc.runs().as_deref(), Some("https://one.example"));
}

#[test]
fn it_can_be_uninstalled_from_its_settings_page() {
    let mut pc = with_greeter_installed("from-settings");
    pc.enter();
    let settings = pc.launcher.screen().list().settings.clone().expect("its settings");
    assert_eq!(settings.sidebar[settings.category].title, "Greeter");
    pc.launcher.press(Key::Tab);
    pc.act("Uninstall");
    pc.launcher.click(Target::Confirm);
    pc.carry_out();
    assert_eq!(pc.installed("index.js"), None);
    let settings = pc.launcher.screen().list().settings.clone().expect("still in Settings");
    assert!(settings.sidebar.iter().all(|page| page.title != "Greeter" && !page.title.is_empty()));
}

#[test]
fn deleting_its_folder_stops_it_and_keeps_its_data() {
    let mut pc = with_greeter_installed("deleted");
    fs::create_dir_all(pc.folder.join("data/greeter")).unwrap();
    fs::remove_dir_all(pc.folder.join("plugins/greeter")).unwrap();
    pc.folder_changed();
    assert_eq!(pc.tag(), None);
    assert!(pc.settings().approved.contains_key("greeter"));
    assert!(pc.folder.join("data/greeter").exists());
    assert_eq!(pc.runs(), None);
}

#[test]
fn a_blocked_plugin_is_turned_off_everywhere_and_says_why() {
    let mut pc = with_greeter_installed("blocked");
    let mut blocked = catalogue("2026-12-22", vec![]);
    blocked["removed"] =
        json!([{ "kind": "plugin", "id": "greeter", "reason": "It sent your notes away.", "blocked": true }]);
    pc.publish(&blocked);
    assert_eq!(pc.runs(), None);

    pc.restart(&blocked);
    pc.reopen();
    let question = pc.question().unwrap();
    assert_eq!(question.title, "Greeter was turned off");
    assert_eq!(question.description.as_deref(), Some("It sent your notes away."));
    assert_eq!((question.permissions.len(), question.confirm.as_str()), (0, "Uninstall"));
    pc.no();
    pc.reopen();
    assert_eq!(pc.asked(), None, "it's said once");
    assert_eq!(pc.runs(), None);

    pc.open_store();
    pc.choose("Installed");
    assert_eq!(pc.tag().as_deref(), Some("Turned Off"));
    assert!(pc.detail().contains("> Turned off: It sent your notes away."), "{}", pc.detail());

    let back = catalogue("2026-12-23", vec![pc.package(&GREETER)]);
    pc.publish(&back);
    assert_eq!(pc.runs().as_deref(), Some("https://one.example"), "it runs again once it isn't blocked");
}

#[test]
fn a_removed_plugin_keeps_working() {
    let mut pc = with_greeter_installed("removed");
    let mut gone = catalogue("2026-12-22", vec![]);
    gone["removed"] = json!([{ "kind": "plugin", "id": "greeter", "reason": "Its author asked.", "blocked": false }]);
    pc.publish(&gone);
    pc.choose("Installed");
    assert!(pc.detail().contains("> Removed from the Store: Its author asked."), "{}", pc.detail());
    assert_eq!(pc.runs().as_deref(), Some("https://one.example"));
}

#[test]
fn an_entry_this_ilao_doesnt_understand_needs_a_newer_one() {
    let mut pc = Pc::new("newer");
    pc.open_store();
    let mut newer = pc.package(&GREETER);
    newer["needs"] = json!("99.0.0");
    newer["permissions"] = json!(["open", "telepathy"]);
    newer["icon"] = json!({ "type": "hologram" });
    let mut escaping = pc.package(&Package { id: "escaping", ..GREETER });
    escaping["files"][0]["path"] = json!("../../settings.json");
    pc.publish(&catalogue("2026-12-21", vec![newer, escaping]));
    assert_eq!(pc.launcher.titles(), ["Greeter"], "one that writes outside its folder isn't listed");
    assert_eq!(pc.tag().as_deref(), Some("Needs ilao 99.0.0"));
    pc.enter();
    assert_eq!(pc.asked(), None);
}

#[test]
fn an_image_shows_once_its_fetched_and_is_installed_too() {
    let mut pc = Pc::new("image");
    pc.open_store();
    let pictured = pc.package(&Package { image: Some("icon.png"), ..GREETER });
    let hash = pictured["files"][2]["sha256"].as_str().unwrap().to_string();
    pc.publish(&catalogue("2026-12-21", vec![pictured]));
    let icon = |pc: &Pc| pc.launcher.screen().list().results[0].icon.clone().unwrap();
    assert!(matches!(icon(&pc), Icon::Letter { .. }));
    let asked = |e: &Effect| matches!(e, Effect::FetchStoreIcons { files } if files[0].sha256 == hash);
    assert!(pc.launcher.effects().iter().any(asked));
    pc.launcher.store_icon(&hash, r"C:\icons\a.png");
    assert_eq!(icon(&pc), Icon::Image { path: r"C:\icons\a.png".into() });

    pc.enter();
    pc.yes();
    assert_eq!(fs::read(pc.folder.join("plugins/greeter/icon.png")).unwrap(), [1, 2, 255]);
    let newer = pc.package(&Package { opens: "https://two.example", image: Some("icon.png"), ..GREETER });
    pc.publish(&catalogue("2026-12-22", vec![newer]));
    assert_eq!(pc.runs().as_deref(), Some("https://two.example"));
}

#[test]
fn a_folder_that_cant_be_written_installs_nothing() {
    let mut pc = with_greeter("read-only");
    pc.launcher.press(Key::Enter);
    pc.launcher.press_shortcut(Shortcut::ctrl("Enter"));
    pc.launcher.plugin_downloaded("greeter", true);
    pc.launcher.plugin_not_placed("greeter", NotPlaced::Failed);
    assert_eq!(pc.toast(), "Couldn't install Greeter");
    assert_eq!(pc.tag(), None);
    assert!(!pc.settings().approved.contains_key("greeter"));
}

#[test]
fn the_filters_split_plugins_from_themes() {
    let mut pc = Pc::new("filters");
    pc.open_store();
    let mut both = catalogue("2026-12-21", vec![pc.package(&GREETER)]);
    both["themes"] = json!([{
        "id": "greeter", "name": "Greeter Dark", "description": "A Theme.", "author": "someone", "license": "MIT",
        "updated": "2026-12-21", "needs": "0.1.0", "readme": null,
        "theme": { "name": "Greeter Dark", "appearance": "dark" },
    }]);
    pc.publish(&both);
    assert_eq!(pc.launcher.titles(), ["Greeter", "Greeter Dark"]);
    pc.choose("Plugins");
    assert_eq!(pc.launcher.titles(), ["Greeter"]);
    pc.choose("Themes");
    assert_eq!(pc.launcher.titles(), ["Greeter Dark"]);
}

const GITHUB: Package =
    Package { id: "github", name: "GitHub", permissions: &["network", "open", "clipboard-write"], ..GREETER };

impl Pc {
    fn with_token(test: &str, settings: &Settings) -> Self {
        let mut pc = Self::new(test);
        pc.launcher.passwords(&[("github", "token", "ghp_secret")]);
        pc.launcher.settings_file(&settings.to_file());
        pc
    }

    fn has_github(&self) -> bool {
        self.folder.join("plugins/github/index.js").exists()
    }

    fn fetches(&self) -> usize {
        self.launcher.effects().iter().filter(|e| matches!(e, Effect::FetchCatalogue)).count()
    }
}

#[test]
fn whoever_used_github_when_it_came_with_ilao_gets_it_from_the_store() {
    let mut before = Settings::default();
    before.hotkeys.insert("github/hi".into(), "Ctrl+Alt+G".into());
    before.disabled.insert("github/other".into());
    let mut pc = Pc::with_token("moved", &before);
    pc.launcher.update_check_due();
    assert_eq!(pc.fetches(), 1);
    let github = pc.package(&GITHUB);
    let store = catalogue("2026-12-22", vec![github]);
    pc.publish(&store);

    assert!(pc.has_github());
    assert_eq!((pc.asked(), pc.toast()), (None, String::new()), "it says nothing");
    assert!(!pc.launcher.effects().iter().any(|e| matches!(e, Effect::SavePassword { .. })), "the token stays");
    let after = pc.settings();
    assert_eq!((&after.hotkeys, &after.disabled), (&before.hotkeys, &before.disabled));
    assert_eq!(after.approved["github"].len(), 3);
    pc.reopen();
    assert_eq!(pc.asked(), None);
    pc.launcher.type_over("say github");
    pc.launcher.advance(ROOT_SEARCH_DEADLINE);
    assert_eq!(pc.launcher.titles()[0], "Say GitHub");
}

#[test]
fn it_moves_even_when_automatic_updates_are_off() {
    let settings = Settings { update_from_store: Some(false), ..Settings::default() };
    let mut pc = Pc::with_token("moved-no-updates", &settings);
    pc.launcher.update_check_due();
    assert_eq!(pc.fetches(), 1);
    let github = pc.package(&GITHUB);
    pc.publish(&catalogue("2026-12-22", vec![github]));
    assert!(pc.has_github());
}

#[test]
fn offline_it_moves_later() {
    let mut pc = Pc::with_token("moved-offline", &Settings::default());
    pc.launcher.update_check_due();
    pc.launcher.catalogue_fetched(None);
    pc.launcher.update_check_due();
    assert_eq!(pc.fetches(), 2);

    let github = pc.package(&GITHUB);
    let files = std::mem::take(&mut *pc.site.0.lock().unwrap());
    let store = catalogue("2026-12-22", vec![github]);
    pc.publish(&store);
    assert!(!pc.has_github());
    assert!(!pc.settings().approved.contains_key("github"));

    *pc.site.0.lock().unwrap() = files;
    pc.publish(&store);
    assert!(pc.has_github());
}

#[test]
fn github_isnt_installed_for_anyone_who_didnt_use_it() {
    let off = Settings { disabled: ["github".to_string()].into(), ..Settings::default() };
    let mut without = Pc::new("moved-no-token");
    let mut turned_off = Pc::with_token("moved-turned-off", &off);
    for pc in [&mut without, &mut turned_off] {
        pc.launcher.update_check_due();
        assert_eq!(pc.fetches(), 0);
        let github = pc.package(&GITHUB);
        pc.publish(&catalogue("2026-12-22", vec![github]));
        assert!(!pc.has_github());
    }
}

#[test]
fn github_doesnt_move_on_its_own_once_it_wants_more_than_it_had() {
    let mut pc = Pc::with_token("moved-more", &Settings::default());
    let more = Package { permissions: &["network", "open", "clipboard-write", "clipboard-read"], ..GITHUB };
    let github = pc.package(&more);
    pc.publish(&catalogue("2026-12-22", vec![github]));
    assert!(!pc.has_github());
}

#[test]
fn github_stays_gone_once_the_user_removes_it() {
    let mut pc = Pc::with_token("moved-deleted", &Settings::default());
    let github = pc.package(&GITHUB);
    let store = catalogue("2026-12-22", vec![github]);
    pc.publish(&store);
    fs::remove_dir_all(pc.folder.join("plugins/github")).unwrap();
    pc.folder_changed();
    pc.publish(&store);
    assert!(!pc.has_github());

    pc.restart(&store);
    pc.launcher.passwords(&[("github", "token", "ghp_secret")]);
    pc.publish(&store);
    assert!(!pc.has_github(), "also after ilao starts again");
}

#[test]
fn the_users_own_github_is_left_alone() {
    let mut pc = Pc::with_token("moved-own", &Settings::default());
    let own = pc.folder.join("plugins/github");
    fs::create_dir_all(&own).unwrap();
    fs::write(own.join("manifest.json"), "mine").unwrap();
    let github = pc.package(&GITHUB);
    pc.publish(&catalogue("2026-12-22", vec![github]));
    assert_eq!(fs::read_to_string(own.join("manifest.json")).unwrap(), "mine");
    assert!(!pc.settings().approved.contains_key("github"));
}
