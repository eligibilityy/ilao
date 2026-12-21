use std::{
    collections::{BTreeMap, BTreeSet},
    time::Duration,
};

use minisign_verify::{PublicKey, Signature};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

use crate::{
    Effect, Icon, Launcher, Theme, Timestamp, Toast,
    protocol::Permission,
    settings::Settings,
    store_plugins::{InstalledPlugin, PluginEntry, Working},
    theme,
};

/// Where the signed Catalogue is.
pub const CATALOGUE_URL: &str = "https://getilao.github.io/store/catalogue.json";

const PUBLIC_KEY: &str = "RWTDbQoSMe1VFUz42uhor+6+2gJXwi++2JibbWxA7uvXt/tkcFpw8/6q";
const FORMAT: u32 = 1;
const FETCH_EVERY: Duration = Duration::from_secs(24 * 60 * 60);

#[derive(Deserialize)]
struct Signed {
    signature: String,
    catalogue: String,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Catalogue {
    format: u32,
    published: String,
    #[serde(default)]
    pub plugins: Vec<PluginEntry>,
    themes: Vec<ThemeEntry>,
    removed: Vec<Removed>,
}

#[derive(Debug, Clone, Deserialize)]
struct ThemeEntry {
    id: String,
    name: String,
    description: String,
    author: String,
    license: String,
    updated: String,
    needs: String,
    readme: Option<String>,
    theme: Box<RawValue>,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Removed {
    kind: String,
    id: String,
    pub reason: String,
    #[serde(default)]
    pub blocked: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Plugin,
    Theme,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Plugin => "plugin",
            Kind::Theme => "theme",
        }
    }
}

/// What was installed from the Store: each Theme's file as ilao wrote it, and what each Plugin's files were, by id.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Installed {
    themes: BTreeMap<String, String>,
    pub plugins: BTreeMap<String, InstalledPlugin>,
    /// Plugins that came with ilao before, whose folder the user deleted.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub left_out: BTreeSet<String>,
}

#[derive(Debug, Default)]
pub(crate) struct Store {
    pub catalogue: Option<Catalogue>,
    pub installed: Installed,
    pub working: BTreeMap<String, Working>,
    /// Where each image fetched for the Store is, by its SHA-256.
    pub icons: BTreeMap<String, String>,
    fetching: bool,
    failed: bool,
    fetched_at: Option<Timestamp>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StoreChange {
    Install(Kind, String),
    Update(Kind, String),
    Uninstall(Kind, String),
    OpenSettings(String),
    Refresh,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct StoreSnapshot {
    pub entries: Vec<StoreEntry>,
    pub loading: bool,
    pub loaded: bool,
    /// When the Catalogue shown was published, if a newer one couldn't be fetched.
    pub stale: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct StoreEntry {
    pub kind: Kind,
    pub id: String,
    pub name: String,
    pub description: String,
    pub author: String,
    pub license: String,
    pub updated: Option<String>,
    pub readme: Option<String>,
    pub icon: Option<Icon>,
    pub theme: Option<Theme>,
    pub commands: Vec<String>,
    pub permissions: Vec<Permission>,
    pub status: Status,
    pub listed: bool,
    pub removed_because: Option<String>,
    pub blocked: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Status {
    New,
    Working {
        updating: bool,
    },
    NeedsNewer(String),
    Installed,
    UpdateReady,
    /// Installed, but the user changed its file, so updates leave it alone.
    Edited,
    /// A Theme of the user's own has the same id.
    UsersOwn,
}

impl Status {
    pub(crate) fn is_installed(&self) -> bool {
        matches!(self, Status::Installed | Status::UpdateReady | Status::Edited)
    }
}

fn verified(text: &str) -> Result<Catalogue, String> {
    let signed: Signed = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let key = PublicKey::from_base64(PUBLIC_KEY).map_err(|e| e.to_string())?;
    let signature = Signature::decode(&signed.signature).map_err(|e| e.to_string())?;
    key.verify(signed.catalogue.as_bytes(), &signature, false).map_err(|e| e.to_string())?;
    read(&signed.catalogue)
}

fn read(text: &str) -> Result<Catalogue, String> {
    let mut catalogue: Catalogue = serde_json::from_str(text).map_err(|e| e.to_string())?;
    if catalogue.format != FORMAT {
        return Err(format!("format {} isn't one this ilao knows", catalogue.format));
    }
    catalogue.themes.retain(|t| is_id(&t.id));
    catalogue.plugins.retain(PluginEntry::is_sound);
    Ok(catalogue)
}

pub(crate) fn is_id(id: &str) -> bool {
    let allowed = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
    !id.is_empty() && id.len() <= 40 && id.chars().all(allowed)
}

pub(crate) fn runs_here(needs: &str) -> bool {
    let parts = |version: &str| version.split('.').map(|n| n.parse::<u32>().unwrap_or(u32::MAX)).collect::<Vec<_>>();
    parts(needs) <= parts(env!("CARGO_PKG_VERSION"))
}

fn file_of(id: &str) -> String {
    format!("{id}.json")
}

fn indented(json: &str) -> String {
    let (mut out, mut depth, mut in_text, mut escaped) = (String::new(), 0, false, false);
    let line = |out: &mut String, depth: usize| {
        out.push('\n');
        out.push_str(&"  ".repeat(depth));
    };
    for c in json.chars() {
        if in_text {
            out.push(c);
            in_text = escaped || c != '"';
            escaped = c == '\\' && !escaped;
            continue;
        }
        match c {
            '{' | '[' => {
                depth += 1;
                out.push(c);
                line(&mut out, depth);
            }
            '}' | ']' => {
                depth = depth.saturating_sub(1);
                line(&mut out, depth);
                out.push(c);
            }
            ',' => {
                out.push(c);
                line(&mut out, depth);
            }
            ':' => out.push_str(": "),
            c if c.is_whitespace() => {}
            c => {
                in_text = c == '"';
                out.push(c);
            }
        }
    }
    out.push('\n');
    out
}

impl ThemeEntry {
    fn file(&self) -> String {
        indented(self.theme.get())
    }

    fn installable(&self) -> bool {
        runs_here(&self.needs) && theme::from_file(self.theme.get()).is_ok()
    }
}

impl Store {
    fn theme(&self, id: &str) -> Option<&ThemeEntry> {
        self.catalogue.as_ref()?.themes.iter().find(|t| t.id == id)
    }

    pub(crate) fn removal(&self, kind: Kind, id: &str) -> Option<&Removed> {
        self.catalogue.as_ref()?.removed.iter().find(|r| r.kind == kind.name() && r.id == id)
    }
}

impl Launcher {
    fn status_of(&self, id: &str) -> Status {
        let entry = self.store.theme(id);
        let on_disk = self.theme_files.get(&file_of(id));
        match (on_disk, self.store.installed.themes.get(id), entry) {
            (Some(now), Some(written), _) if now != written => Status::Edited,
            (Some(now), Some(_), Some(entry)) if entry.installable() && entry.file() != *now => Status::UpdateReady,
            (Some(_), Some(_), _) => Status::Installed,
            (Some(_), None, _) => Status::UsersOwn,
            (None, _, Some(entry)) if !entry.installable() => Status::NeedsNewer(entry.needs.clone()),
            (None, _, _) => Status::New,
        }
    }

    pub(crate) fn store_snapshot(&self) -> StoreSnapshot {
        let catalogue = self.store.catalogue.as_ref();
        let listed = catalogue.map(|c| c.themes.as_slice()).unwrap_or_default();
        let mut entries: Vec<StoreEntry> = listed
            .iter()
            .map(|entry| StoreEntry {
                kind: Kind::Theme,
                id: entry.id.clone(),
                name: entry.name.clone(),
                description: entry.description.clone(),
                author: entry.author.clone(),
                license: entry.license.clone(),
                updated: Some(entry.updated.clone()),
                readme: entry.readme.clone(),
                icon: None,
                theme: theme::from_file(entry.theme.get()).ok(),
                commands: vec![],
                permissions: vec![],
                status: self.status_of(&entry.id),
                listed: true,
                removed_because: None,
                blocked: false,
            })
            .collect();
        let unlisted = self.store.installed.themes.keys().filter(|id| self.store.theme(id).is_none());
        entries.extend(unlisted.filter_map(|id| self.unlisted_theme(id)));
        entries.extend(self.store_plugins());
        entries.sort_by_key(|e| e.name.to_lowercase());
        StoreSnapshot {
            entries,
            loading: self.store.fetching,
            loaded: catalogue.is_some(),
            stale: catalogue.filter(|_| self.store.failed).map(|c| c.published.clone()),
        }
    }

    fn unlisted_theme(&self, id: &str) -> Option<StoreEntry> {
        let text = self.theme_files.get(&file_of(id))?;
        let about: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
        let field = |name: &str| about.get(name).and_then(|v| v.as_str()).unwrap_or_default().to_string();
        let removed = self.store.removal(Kind::Theme, id);
        Some(StoreEntry {
            kind: Kind::Theme,
            id: id.into(),
            name: Some(field("name")).filter(|n| !n.is_empty()).unwrap_or_else(|| id.into()),
            description: field("description"),
            author: field("author"),
            license: field("license"),
            updated: None,
            readme: None,
            icon: None,
            theme: theme::from_file(text).ok(),
            commands: vec![],
            permissions: vec![],
            status: self.status_of(id),
            listed: false,
            removed_because: removed.map(|r| r.reason.clone()),
            blocked: false,
        })
    }

    pub(crate) fn store_read(&mut self, installed: Option<String>, catalogue: Option<String>) {
        self.store.installed = installed.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        self.store.catalogue = catalogue.and_then(|text| verified(&text).ok());
        self.settings_changed();
    }

    pub(crate) fn store_opened(&mut self) -> Vec<Effect> {
        if self.store.fetching {
            return vec![];
        }
        self.store.fetching = true;
        self.store.fetched_at = Some(self.now);
        self.settings_changed();
        [Effect::FetchCatalogue].into_iter().chain(self.icons_to_fetch()).collect()
    }

    pub(crate) fn store_check_due(&mut self) -> Vec<Effect> {
        let recent = self.store.fetched_at.is_some_and(|at| self.now.since(at) < FETCH_EVERY);
        let installed = self.store.installed.themes.keys().any(|id| self.theme_files.contains_key(&file_of(id)))
            || self.store.installed.plugins.keys().any(|id| self.is_installed(id));
        let due = installed && self.settings.updates_from_store() || self.has_plugins_to_move();
        if recent || !due { vec![] } else { self.store_opened() }
    }

    pub(crate) fn catalogue_fetched(&mut self, text: Option<String>) -> Vec<Effect> {
        match text.as_deref().map(verified) {
            Some(Ok(catalogue)) => {
                let text = text.unwrap_or_default();
                match self.catalogue_arrived(catalogue) {
                    Some(effects) => [Effect::SaveCatalogue { text }].into_iter().chain(effects).collect(),
                    None => vec![],
                }
            }
            _ => {
                self.catalogue_failed();
                vec![]
            }
        }
    }

    #[cfg(feature = "testing")]
    pub(crate) fn unsigned_catalogue(&mut self, text: &str) -> Vec<Effect> {
        self.catalogue_arrived(read(text).expect("a Catalogue")).unwrap_or_default()
    }

    fn catalogue_failed(&mut self) {
        (self.store.fetching, self.store.failed, self.store.fetched_at) = (false, true, None);
        self.settings_changed();
    }

    fn catalogue_arrived(&mut self, catalogue: Catalogue) -> Option<Vec<Effect>> {
        if self.store.catalogue.as_ref().is_some_and(|c| c.published > catalogue.published) {
            self.catalogue_failed();
            return None;
        }
        (self.store.fetching, self.store.failed) = (false, false);
        self.store.catalogue = Some(catalogue);
        let mut effects = self.adopt(self.settings.clone());
        effects.extend(self.move_plugins());
        if self.settings.updates_from_store() {
            effects.extend(self.update_from_store());
        }
        if self.shelves().is_some() {
            effects.extend(self.icons_to_fetch());
        }
        self.settings_changed();
        Some(effects)
    }

    pub(crate) fn update_from_store(&mut self) -> Vec<Effect> {
        let ids: Vec<String> = self.store.installed.themes.keys().cloned().collect();
        let behind = ids.into_iter().filter(|id| self.status_of(id) == Status::UpdateReady).collect::<Vec<_>>();
        let mut effects: Vec<Effect> = behind.iter().flat_map(|id| self.write_theme(id)).collect();
        effects.extend(self.update_plugins());
        effects
    }

    fn write_theme(&mut self, id: &str) -> Vec<Effect> {
        let Some(text) = self.store.theme(id).map(ThemeEntry::file) else { return vec![] };
        let file = file_of(id);
        self.theme_files.insert(file.clone(), text.clone());
        self.store.installed.themes.insert(id.into(), text.clone());
        let mut effects = vec![Effect::SaveTheme { file, text }, self.save_installed()];
        effects.extend(self.retheme());
        effects
    }

    pub(crate) fn save_installed(&self) -> Effect {
        let text = serde_json::to_string_pretty(&self.store.installed).expect("what's installed is JSON");
        Effect::SaveInstalled { text: text + "\n" }
    }

    pub(crate) fn change_store(&mut self, change: StoreChange) -> Vec<Effect> {
        let name = |launcher: &Self, id: &str| {
            let snapshot = launcher.store_snapshot();
            snapshot
                .entries
                .into_iter()
                .find(|e| e.kind == Kind::Theme && e.id == id)
                .map(|e| e.name)
                .unwrap_or_default()
        };
        let effects = match change {
            StoreChange::Refresh => return self.store_opened(),
            StoreChange::OpenSettings(id) => return self.open_plugin_settings(&id),
            StoreChange::Install(Kind::Plugin, id) => return self.install_plugin(&id),
            StoreChange::Update(Kind::Plugin, id) => return self.update_plugin(&id),
            StoreChange::Uninstall(Kind::Plugin, id) => return self.uninstall_plugin(&id),
            StoreChange::Install(_, id) if self.status_of(&id) == Status::New && self.store.theme(&id).is_some() => {
                let mut effects = self.write_theme(&id);
                effects
                    .extend(self.save_changed_settings(Settings { theme: Some(id.clone()), ..self.settings.clone() }));
                self.toast = Some(Toast::done(&format!("{} installed", name(self, &id)), ""));
                effects
            }
            StoreChange::Update(_, id) if self.status_of(&id) == Status::UpdateReady => {
                let effects = self.write_theme(&id);
                self.toast = Some(Toast::done(&format!("{} updated", name(self, &id)), ""));
                effects
            }
            StoreChange::Uninstall(_, id) if self.status_of(&id).is_installed() => {
                let name = name(self, &id);
                let mut effects = vec![Effect::DeleteTheme { file: file_of(&id) }];
                effects.extend(self.forget_theme(&id));
                self.toast = Some(Toast::done(&format!("{name} uninstalled"), ""));
                effects
            }
            _ => vec![],
        };
        self.settings_changed();
        effects
    }

    fn forget_theme(&mut self, id: &str) -> Vec<Effect> {
        self.theme_files.remove(&file_of(id));
        self.store.installed.themes.remove(id);
        let mut effects = vec![self.save_installed()];
        let mut settings = self.settings.clone();
        for theme in [&mut settings.theme, &mut settings.light_theme, &mut settings.dark_theme] {
            theme.take_if(|t| t == id);
        }
        if settings != self.settings {
            effects.extend(self.save_changed_settings(settings));
        }
        effects
    }

    pub(crate) fn theme_not_saved(&mut self, file: &str, on_disk: Option<String>) -> Vec<Effect> {
        let id = file.strip_suffix(".json").unwrap_or(file).to_string();
        let name = self.store.theme(&id).map_or(id.clone(), |t| t.name.clone());
        let verb = if on_disk.is_some() { "update" } else { "install" };
        let effects = match on_disk {
            Some(before) => {
                self.theme_files.insert(file.into(), before.clone());
                self.store.installed.themes.insert(id, before);
                let mut effects = vec![self.save_installed()];
                effects.extend(self.retheme());
                effects
            }
            None => self.forget_theme(&id),
        };
        self.toast = Some(Toast::problem(
            &format!("Couldn't {verb} {name}"),
            "Check that the themes folder isn't read-only, then try again.",
        ));
        self.settings_changed();
        effects
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIVE: &str = include_str!("../tests/catalogue.json");

    #[test]
    fn only_a_catalogue_signed_with_the_stores_key_is_read() {
        let catalogue = verified(LIVE).expect("the published Catalogue");
        assert!(catalogue.themes.iter().any(|t| t.id == "dracula"));

        assert!(verified(&LIVE.replace("Dracula", "Dracule")).is_err(), "changed after it was signed");
        assert!(verified("{}").is_err());
        assert!(verified("<html>").is_err());
    }

    #[test]
    fn every_published_theme_is_one_ilao_can_use_as_a_file() {
        for entry in verified(LIVE).unwrap().themes {
            let file = entry.file();
            theme::from_file(&file).unwrap_or_else(|e| panic!("{}: {e}", entry.id));
            let value = |text: &str| serde_json::from_str::<serde_json::Value>(text).unwrap();
            assert_eq!(value(&file), value(entry.theme.get()), "{}", entry.id);
            assert!(file.starts_with("{\n  \""), "{file}");
        }
    }

    #[test]
    fn indenting_leaves_text_alone() {
        let file = indented(r#"{"name":"A, {b}: \"c\" \\","colors":{"text":"rgb(1, 2, 3)"}}"#);
        assert_eq!(
            file,
            "{\n  \"name\": \"A, {b}: \\\"c\\\" \\\\\",\n  \"colors\": {\n    \"text\": \"rgb(1, 2, 3)\"\n  }\n}\n"
        );
    }

    #[test]
    fn only_a_plain_id_can_name_a_file() {
        for id in ["dracula", "solarized-light", "a1"] {
            assert!(is_id(id), "{id}");
        }
        for id in ["", "..", "../settings", "a/b", "A", "a.b", "a\\b"] {
            assert!(!is_id(id), "{id}");
        }
    }

    #[test]
    fn versions_compare_by_number() {
        assert!(runs_here("0.1.0"));
        assert!(runs_here(env!("CARGO_PKG_VERSION")));
        assert!(!runs_here("0.10.0"));
        assert!(!runs_here("99.0.0"));
        assert!(!runs_here("soon"));
    }
}
