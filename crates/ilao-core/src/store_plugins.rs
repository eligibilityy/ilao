use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Deserializer, Serialize, de::DeserializeOwned};

use crate::{
    Color, Effect, Icon, Launcher, Toast, ToastKind, icons,
    protocol::{Manifest, Permission},
    settings::Settings,
    settings_views::plugin_category,
    store::{Kind, Status, StoreEntry, is_id, runs_here},
};

const NEEDED: [&str; 2] = ["manifest.json", "index.js"];

struct Moved {
    id: &'static str,
    password: &'static str,
    permissions: &'static [Permission],
}

/// Plugins that came with ilao before they were in the Store. Whoever has saved the password each needs gets it from
/// there, with no question if it wants nothing it didn't have.
const MOVED: &[Moved] = &[Moved {
    id: "github",
    password: "token",
    permissions: &[Permission::Network, Permission::Open, Permission::ClipboardWrite],
}];

/// The SHA-256 of each of a Plugin's files, in hex, by the file's path in the Plugin's folder.
pub type FileHashes = BTreeMap<String, String>;

/// A file of a Plugin in the Store. `url` starts from where the Catalogue is.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct PackedFile {
    pub path: String,
    pub url: String,
    pub sha256: String,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub(crate) struct PluginEntry {
    pub id: String,
    pub name: String,
    pub description: String,
    pub author: String,
    pub license: String,
    pub updated: String,
    pub needs: String,
    #[serde(default, deserialize_with = "if_known")]
    icon: Option<Icon>,
    #[serde(default, deserialize_with = "if_known")]
    color: Option<Color>,
    #[serde(default)]
    commands: Vec<String>,
    /// None when one of them is newer than this ilao.
    #[serde(default, deserialize_with = "if_known")]
    permissions: Option<Vec<Permission>>,
    readme: Option<String>,
    files: Vec<PackedFile>,
}

fn if_known<'de, D: Deserializer<'de>, T: DeserializeOwned>(from: D) -> Result<Option<T>, D::Error> {
    let value = serde_json::Value::deserialize(from)?;
    Ok(serde_json::from_value(value).ok())
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct InstalledPlugin {
    files: FileHashes,
    /// The Permissions a new version wanted when the user kept the one they have.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    declined: BTreeSet<Permission>,
    #[serde(default)]
    told_blocked: bool,
}

#[derive(Debug)]
pub(crate) struct Working {
    entry: PluginEntry,
    updating: bool,
    quiet: bool,
    /// What it replaced, once its files are put in place.
    placed: Option<Option<InstalledPlugin>>,
}

/// Why an `Effect::PlacePlugin` failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotPlaced {
    /// The Plugin's folder holds something the Store didn't put there.
    UsersOwn,
    Failed,
}

fn is_inside(path: &str) -> bool {
    let plain = |part: &str| !part.is_empty() && part != "." && part != ".." && !part.contains(['\\', ':']);
    path.split('/').all(plain)
}

impl PluginEntry {
    pub(crate) fn is_sound(&self) -> bool {
        is_id(&self.id)
            && NEEDED.iter().all(|name| self.files.iter().any(|f| f.path == *name))
            && self.files.iter().all(|f| is_inside(&f.path) && is_inside(&f.url))
    }

    fn installable(&self) -> bool {
        runs_here(&self.needs) && self.permissions.is_some()
    }

    fn hashes(&self) -> FileHashes {
        self.files.iter().map(|f| (f.path.clone(), f.sha256.clone())).collect()
    }

    pub(crate) fn permissions(&self) -> &[Permission] {
        self.permissions.as_deref().unwrap_or_default()
    }

    fn icon_file(&self) -> Option<&PackedFile> {
        let Some(Icon::Image { path }) = &self.icon else { return None };
        self.files.iter().find(|f| f.path == *path)
    }

    pub(crate) fn shown_icon(&self, fetched: &BTreeMap<String, String>) -> Icon {
        let icon = match &self.icon {
            Some(Icon::Image { .. }) => {
                let path = self.icon_file().and_then(|f| fetched.get(&f.sha256));
                path.map(|path| Icon::Image { path: path.clone() })
            }
            icon => icon.clone(),
        };
        let manifest = Manifest {
            id: self.id.clone(),
            name: self.name.clone(),
            color: self.color.clone(),
            icon,
            ..Manifest::default()
        };
        icons::icon_for(&manifest, None)
    }
}

impl Launcher {
    pub(crate) fn store_plugin(&self, id: &str) -> Option<&PluginEntry> {
        self.store.catalogue.as_ref()?.plugins.iter().find(|p| p.id == id)
    }

    fn comes_with_ilao(&self, id: &str) -> bool {
        self.plugin_index(id).is_some() && !self.is_installed(id)
    }

    pub(crate) fn plugin_status(&self, id: &str) -> Status {
        if let Some(working) = self.store.working.get(id) {
            return if working.quiet { Status::Installed } else { Status::Working { updating: working.updating } };
        }
        let entry = self.store_plugin(id);
        match (self.installed_files(id), self.store.installed.plugins.get(id), entry) {
            (Some(now), Some(written), _) if now.iter().any(|(f, hash)| written.files.get(f) != Some(hash)) => {
                Status::Edited
            }
            (Some(_), Some(written), Some(entry)) if entry.installable() && entry.hashes() != written.files => {
                Status::UpdateReady
            }
            (Some(_), Some(_), _) => Status::Installed,
            (Some(_), None, _) => Status::UsersOwn,
            (None, _, Some(entry)) if !entry.installable() => Status::NeedsNewer(entry.needs.clone()),
            (None, _, _) => Status::New,
        }
    }

    pub(crate) fn store_plugins(&self) -> Vec<StoreEntry> {
        let listed = self.store.catalogue.iter().flat_map(|c| &c.plugins).filter(|p| !self.comes_with_ilao(&p.id));
        let mut entries: Vec<StoreEntry> = listed
            .map(|entry| StoreEntry {
                kind: Kind::Plugin,
                id: entry.id.clone(),
                name: entry.name.clone(),
                description: entry.description.clone(),
                author: entry.author.clone(),
                license: entry.license.clone(),
                updated: Some(entry.updated.clone()),
                readme: entry.readme.clone(),
                icon: Some(entry.shown_icon(&self.store.icons)),
                theme: None,
                commands: entry.commands.clone(),
                permissions: entry.permissions().to_vec(),
                status: self.plugin_status(&entry.id),
                listed: true,
                removed_because: None,
                blocked: false,
            })
            .collect();
        let unlisted = self.store.installed.plugins.keys().filter(|id| self.store_plugin(id).is_none());
        entries.extend(unlisted.filter_map(|id| self.unlisted_plugin(id)));
        entries
    }

    fn unlisted_plugin(&self, id: &str) -> Option<StoreEntry> {
        let manifest = self.installed_manifest(id)?;
        let removed = self.store.removal(Kind::Plugin, id);
        Some(StoreEntry {
            kind: Kind::Plugin,
            id: id.into(),
            name: manifest.name.clone(),
            description: manifest.description.clone().unwrap_or_default(),
            author: manifest.author.clone().unwrap_or_default(),
            license: manifest.license.clone().unwrap_or_default(),
            updated: None,
            readme: None,
            icon: Some(icons::icon_for(manifest, None)),
            theme: None,
            commands: manifest.commands.iter().map(|c| c.title.clone()).collect(),
            permissions: manifest.permissions.clone(),
            status: self.plugin_status(id),
            listed: false,
            removed_because: removed.map(|r| r.reason.clone()),
            blocked: removed.is_some_and(|r| r.blocked),
        })
    }

    pub(crate) fn blocked_because(&self, id: &str) -> Option<&str> {
        self.store.installed.plugins.get(id)?;
        self.store.removal(Kind::Plugin, id).filter(|r| r.blocked).map(|r| r.reason.as_str())
    }

    pub(crate) fn blocked_to_tell(&self) -> Vec<String> {
        let untold = self.store.installed.plugins.iter().filter(|(_, p)| !p.told_blocked).map(|(id, _)| id);
        untold.filter(|id| self.is_installed(id) && self.blocked_because(id).is_some()).cloned().collect()
    }

    pub(crate) fn told_blocked(&mut self, id: &str) -> Vec<Effect> {
        let Some(plugin) = self.store.installed.plugins.get_mut(id) else { return vec![] };
        plugin.told_blocked = true;
        vec![self.save_installed()]
    }

    /// The Permissions a new version wants that the running one doesn't have.
    pub(crate) fn newly_wanted(&self, entry: &PluginEntry) -> Vec<Permission> {
        if self.is_held(&entry.id) || !self.settings.enabled(&entry.id) {
            return vec![];
        }
        let approved = self.settings.approved.get(&entry.id);
        let new = |p: &Permission| approved.is_none_or(|approved| !approved.contains(p));
        entry.permissions().iter().copied().filter(new).collect()
    }

    pub(crate) fn updates_to_ask_about(&self) -> Vec<PluginEntry> {
        if !self.settings.updates_from_store() {
            return vec![];
        }
        let installed = self.store.installed.plugins.iter();
        let undecided = installed.filter_map(|(id, plugin)| {
            let entry = self.store_plugin(id).filter(|_| self.plugin_status(id) == Status::UpdateReady)?;
            let wanted = self.newly_wanted(entry);
            wanted.iter().any(|p| !plugin.declined.contains(p)).then(|| entry.clone())
        });
        undecided.collect()
    }

    pub(crate) fn keep_current(&mut self, entry: &PluginEntry) -> Vec<Effect> {
        let wanted = self.newly_wanted(entry);
        let Some(plugin) = self.store.installed.plugins.get_mut(&entry.id) else { return vec![] };
        plugin.declined.extend(wanted);
        vec![self.save_installed()]
    }

    pub(crate) fn update_plugins(&mut self) -> Vec<Effect> {
        let ids: Vec<String> = self.store.installed.plugins.keys().cloned().collect();
        let behind = ids.iter().filter(|id| self.plugin_status(id) == Status::UpdateReady);
        let entries: Vec<PluginEntry> = behind.filter_map(|id| self.store_plugin(id).cloned()).collect();
        let quiet: Vec<PluginEntry> = entries.into_iter().filter(|e| self.newly_wanted(e).is_empty()).collect();
        quiet.into_iter().flat_map(|entry| self.download_plugin(entry, true, true)).collect()
    }

    fn plugins_to_move(&self) -> impl Iterator<Item = &'static Moved> {
        MOVED.iter().filter(|moved| {
            self.passwords.get(moved.id).is_some_and(|saved| saved.contains_key(moved.password))
                && self.settings.enabled(moved.id)
                && self.plugin_index(moved.id).is_none()
                && !self.is_installed(moved.id)
                && !self.store.installed.plugins.contains_key(moved.id)
                && !self.store.installed.left_out.contains(moved.id)
        })
    }

    pub(crate) fn has_plugins_to_move(&self) -> bool {
        self.plugins_to_move().next().is_some()
    }

    pub(crate) fn move_plugins(&mut self) -> Vec<Effect> {
        let ready = self.plugins_to_move().filter_map(|moved| {
            let entry = self.store_plugin(moved.id)?;
            entry.permissions().iter().all(|p| moved.permissions.contains(p)).then(|| entry.clone())
        });
        let ready: Vec<PluginEntry> = ready.collect();
        ready.into_iter().flat_map(|entry| self.download_plugin(entry, false, true)).collect()
    }

    pub(crate) fn install_plugin(&mut self, id: &str) -> Vec<Effect> {
        let Some(entry) = self.store_plugin(id).cloned() else { return vec![] };
        if self.plugin_status(id) != Status::New {
            return vec![];
        }
        if entry.permissions().is_empty() {
            return self.download_plugin(entry, false, false);
        }
        self.ask_to_install(entry);
        vec![]
    }

    pub(crate) fn update_plugin(&mut self, id: &str) -> Vec<Effect> {
        let Some(entry) = self.store_plugin(id).cloned() else { return vec![] };
        if self.plugin_status(id) != Status::UpdateReady {
            return vec![];
        }
        if self.newly_wanted(&entry).is_empty() {
            return self.download_plugin(entry, true, false);
        }
        self.ask_to_update(entry);
        vec![]
    }

    pub(crate) fn download_plugin(&mut self, entry: PluginEntry, updating: bool, quiet: bool) -> Vec<Effect> {
        let id = entry.id.clone();
        let expected = if updating { Status::UpdateReady } else { Status::New };
        if self.plugin_status(&id) != expected {
            return vec![];
        }
        if !quiet {
            let verb = if updating { "Updating" } else { "Installing" };
            let title = format!("{verb} {}", entry.name);
            self.toast = Some(Toast { title, message: String::new(), kind: ToastKind::Working });
        }
        let files = entry.files.clone();
        self.store.working.insert(id.clone(), Working { entry, updating, quiet, placed: None });
        self.settings_changed();
        vec![Effect::DownloadPlugin { id, files }]
    }

    pub(crate) fn plugin_downloaded(&mut self, id: &str, arrived: bool) -> Vec<Effect> {
        let Some(working) = self.store.working.get(id) else { return vec![] };
        let (entry, updating, quiet) = (working.entry.clone(), working.updating, working.quiet);
        let wanted = self.newly_wanted(&entry);
        let unwanted = updating != self.is_installed(id)
            || self.store.removal(Kind::Plugin, id).is_some_and(|r| r.blocked)
            || quiet && updating && !wanted.is_empty();
        if !arrived || unwanted {
            self.plugin_failed(id, "Check your connection and try again.");
            self.settings_changed();
            return vec![];
        }
        let before = self.store.installed.plugins.get(id).cloned();
        let replacing = before.as_ref().map(|b| b.files.clone());
        let record = InstalledPlugin { files: entry.hashes(), ..InstalledPlugin::default() };
        self.store.installed.plugins.insert(id.into(), record);
        if let Some(working) = self.store.working.get_mut(id) {
            working.placed = Some(before);
        }
        let mut effects = vec![self.save_installed()];
        if !updating || !wanted.is_empty() {
            let mut settings = self.settings.clone();
            settings.disabled.remove(id);
            settings.kept_off.remove(id);
            settings.approved.insert(id.into(), entry.permissions().iter().copied().collect());
            effects.extend(self.save_changed_settings(settings));
        }
        effects.push(Effect::PlacePlugin { id: id.into(), replacing });
        self.settings_changed();
        effects
    }

    fn plugin_failed(&mut self, id: &str, message: &str) -> Option<Working> {
        let working = self.store.working.remove(id)?;
        if !working.quiet {
            let verb = if working.updating { "update" } else { "install" };
            self.toast = Some(Toast::problem(&format!("Couldn't {verb} {}", working.entry.name), message));
        }
        Some(working)
    }

    pub(crate) fn plugin_not_placed(&mut self, id: &str, why: NotPlaced) -> Vec<Effect> {
        let name = self.store.working.get(id).map(|w| w.entry.name.clone()).unwrap_or_default();
        let message = match why {
            NotPlaced::UsersOwn => {
                format!("{name} is already in your plugins folder. Delete that copy to install this one.")
            }
            NotPlaced::Failed => "Check that the plugins folder isn't read-only, then try again.".into(),
        };
        let Some(working) = self.plugin_failed(id, &message) else { return vec![] };
        let effects = self.back_to(id, working);
        self.settings_changed();
        effects
    }

    fn back_to(&mut self, id: &str, working: Working) -> Vec<Effect> {
        match working.placed.flatten() {
            Some(before) => self.store.installed.plugins.insert(id.into(), before),
            None => self.store.installed.plugins.remove(id),
        };
        let mut effects = vec![self.save_installed()];
        if !working.updating {
            let mut settings = self.settings.clone();
            settings.approved.remove(id);
            effects.extend(self.save_changed_settings(settings));
        }
        effects
    }

    pub(crate) fn plugin_loaded(&mut self, id: &str) {
        let Some(working) = self.store.working.remove(id) else { return };
        if working.placed.is_none() {
            self.store.working.insert(id.into(), working);
        } else if !working.quiet && !self.is_held(id) {
            let verb = if working.updating { "updated" } else { "installed" };
            self.toast = Some(Toast::done(&format!("{} {verb}", working.entry.name), ""));
        }
    }

    pub(crate) fn plugin_didnt_load(&mut self, id: &str) -> Vec<Effect> {
        if self.store.working.get(id).is_none_or(|w| w.placed.is_none()) {
            return vec![];
        }
        let Some(working) = self.plugin_failed(id, "This version doesn't start.") else { return vec![] };
        let effects = if working.updating {
            let files = self.store.installed.plugins.get(id).map(|p| p.files.clone()).unwrap_or_default();
            self.installed_from(id, files);
            vec![]
        } else {
            let mut effects = self.back_to(id, working);
            effects.push(Effect::DeletePlugin { id: id.into(), and_data: false });
            effects
        };
        self.settings_changed();
        effects
    }

    pub(crate) fn uninstall_plugin(&mut self, id: &str) -> Vec<Effect> {
        let Some(name) = self.installed_manifest(id).map(|m| m.name.clone()) else { return vec![] };
        if !self.store.installed.plugins.contains_key(id) || self.store.working.contains_key(id) {
            return vec![];
        }
        self.stop_asking_about(id);
        let slot = self.remove_installed(id);
        self.store.installed.plugins.remove(id);
        let mut effects = vec![self.save_installed()];
        for setting in self.passwords.remove(id).unwrap_or_default().into_keys() {
            effects.push(Effect::SavePassword { plugin: id.into(), setting, password: None });
        }
        effects.extend(self.save_changed_settings(self.settings.without(id)));
        self.frecency.forget_plugin(id);
        effects.push(Effect::SaveFrecency(self.frecency.clone()));
        effects.extend(self.leave_swapped(slot.as_slice()));
        effects.push(Effect::DeletePlugin { id: id.into(), and_data: true });
        self.toast = Some(Toast::done(&format!("{name} uninstalled"), ""));
        effects
    }

    /// The user deleted the Plugin's folder. Its data and settings stay.
    pub(crate) fn plugin_folder_gone(&mut self, id: &str) -> Vec<Effect> {
        self.stop_asking_about(id);
        let Some(slot) = self.remove_installed(id) else { return vec![] };
        self.store.working.remove(id);
        let mut effects = vec![];
        let left_out = MOVED.iter().any(|m| m.id == id) && self.store.installed.left_out.insert(id.into());
        if self.store.installed.plugins.remove(id).is_some() || left_out {
            effects.push(self.save_installed());
        }
        effects.extend(self.adopt(self.settings.clone()));
        effects.extend(self.leave_swapped(&[slot]));
        effects
    }

    pub(crate) fn icons_to_fetch(&self) -> Option<Effect> {
        let plugins = self.store.catalogue.iter().flat_map(|c| &c.plugins);
        let missing = plugins.filter_map(|p| p.icon_file()).filter(|f| !self.store.icons.contains_key(&f.sha256));
        let files: Vec<PackedFile> = missing.cloned().collect();
        (!files.is_empty()).then_some(Effect::FetchStoreIcons { files })
    }

    pub(crate) fn open_plugin_settings(&mut self, id: &str) -> Vec<Effect> {
        self.open_settings_at(Some(plugin_category(id)))
    }
}

impl Settings {
    fn without(&self, plugin: &str) -> Settings {
        let mut settings = self.clone();
        let commands = format!("{plugin}/");
        let other = |id: &String| id != plugin && !id.starts_with(&commands);
        settings.disabled.retain(|id| other(id));
        settings.keywords.retain(|id, _| other(id));
        settings.hotkeys.retain(|id, _| other(id));
        settings.approved.remove(plugin);
        settings.kept_off.remove(plugin);
        settings.plugins.remove(plugin);
        settings
    }
}
