use std::collections::VecDeque;

use serde::Serialize;

use crate::{
    Effect, Icon, Input, Key, Launcher, Shortcut, Target, Toast,
    actions::Confirming,
    icons,
    navigation::root_search_shortcut,
    protocol::{Manifest, Permission, Plugin},
    settings::Settings,
    settings_views::permission_title,
    store_plugins::{FileHashes, PluginEntry},
};

/// Asks whether a Plugin may run with the Permissions it wants, or says that one was blocked.
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Approval {
    pub title: String,
    pub icon: Icon,
    pub description: Option<String>,
    /// Leads into `permissions`, such as "It will be able to:". Empty when there are none.
    pub intro: String,
    pub permissions: Vec<String>,
    /// The Built-in Plugin this one would replace.
    pub replaces: Option<String>,
    /// Which of the waiting Plugins this is, counted from 1.
    pub at: usize,
    pub of: usize,
    pub confirm: String,
    pub cancel: String,
}

pub(crate) struct Installed {
    manifest: Manifest,
    files: FileHashes,
    held: Option<Box<dyn Plugin>>,
    builtin: Option<Box<dyn Plugin>>,
    replaces: Option<String>,
}

pub(crate) struct Asking {
    question: Question,
    screen: Approval,
    then: VecDeque<Question>,
}

enum Question {
    TurnOn(Manifest),
    Install(PluginEntry),
    Update(PluginEntry),
    Blocked(String),
}

impl Question {
    fn is_about(&self, plugin: &str) -> bool {
        match self {
            Question::TurnOn(manifest) => manifest.id == plugin,
            Question::Install(entry) | Question::Update(entry) => entry.id == plugin,
            Question::Blocked(id) => id == plugin,
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct WaitingPlugin {
    pub manifest: Manifest,
    pub replaces: Option<String>,
}

struct Placeholder(Manifest);

impl Placeholder {
    fn boxed(manifest: &Manifest) -> Box<dyn Plugin> {
        Box::new(Self(Manifest {
            commands: vec![],
            fallbacks: vec![],
            permissions: vec![],
            root_search: false,
            bangs: false,
            ..manifest.clone()
        }))
    }
}

impl Plugin for Placeholder {
    fn manifest(&self) -> Manifest {
        self.0.clone()
    }
}

impl Settings {
    fn approves(&self, manifest: &Manifest) -> bool {
        !self.kept_off.contains_key(&manifest.id) && self.unapproved(manifest).is_empty()
    }

    fn unapproved(&self, manifest: &Manifest) -> Vec<Permission> {
        let approved = self.approved.get(&manifest.id);
        let missing = |p: &Permission| approved.is_none_or(|approved| !approved.contains(p));
        manifest.permissions.iter().copied().filter(missing).collect()
    }

    fn should_ask_about(&self, manifest: &Manifest) -> bool {
        let seen = self.kept_off.get(&manifest.id);
        let unseen = |p: Permission| seen.is_none_or(|seen| !seen.contains(&p));
        self.enabled(&manifest.id) && self.unapproved(manifest).into_iter().any(unseen)
    }
}

impl Launcher {
    pub fn may_run(&self, manifest: &Manifest) -> bool {
        self.settings.approves(manifest) && self.blocked_because(&manifest.id).is_none()
    }

    fn installed_at(&self, id: &str) -> Option<usize> {
        self.installed.iter().position(|i| i.manifest.id == id)
    }

    pub(crate) fn is_installed(&self, id: &str) -> bool {
        self.installed_at(id).is_some()
    }

    pub(crate) fn installed_manifest(&self, id: &str) -> Option<&Manifest> {
        self.installed_at(id).map(|at| &self.installed[at].manifest)
    }

    pub(crate) fn installed_files(&self, id: &str) -> Option<&FileHashes> {
        self.installed_at(id).map(|at| &self.installed[at].files)
    }

    pub(crate) fn installed_from(&mut self, id: &str, files: FileHashes) {
        if let Some(at) = self.installed_at(id) {
            self.installed[at].files = files;
        }
    }

    pub(crate) fn remove_installed(&mut self, id: &str) -> Option<usize> {
        let at = self.installed_at(id)?;
        let slot = self.plugin_index(id)?;
        let mut gone = match self.installed[at].held.take() {
            Some(held) => held,
            None => self.swap_out(at),
        };
        gone.stop();
        if self.installed.remove(at).replaces.is_none() {
            self.plugins[slot] = Placeholder::boxed(&Manifest::default());
        }
        self.forget_what_was_told(id);
        Some(slot)
    }

    pub(crate) fn is_held(&self, id: &str) -> bool {
        self.installed_at(id).is_some_and(|at| self.installed[at].held.is_some())
    }

    pub(crate) fn is_placeholder(&self, id: &str) -> bool {
        self.is_held(id) && self.installed.iter().any(|i| i.manifest.id == id && i.replaces.is_none())
    }

    pub(crate) fn waiting_plugins(&self) -> Vec<WaitingPlugin> {
        let held = self.installed.iter().filter(|i| i.held.is_some());
        held.map(|i| WaitingPlugin { manifest: i.manifest.clone(), replaces: i.replaces.clone() }).collect()
    }

    pub(crate) fn install(&mut self, plugin: Box<dyn Plugin>) {
        let manifest = plugin.manifest();
        let slot = self.plugin_index(&manifest.id);
        if let Some(at) = self.installed_at(&manifest.id) {
            if self.installed[at].held.is_none() {
                self.swap_out(at);
            }
            if self.installed[at].replaces.is_none() {
                self.plugins[slot.expect("an installed Plugin has a place")] = Placeholder::boxed(&manifest);
            }
            self.installed[at].manifest = manifest;
            self.installed[at].files = plugin.files();
            self.installed[at].held = Some(plugin);
            return;
        }
        let replaces = slot.map(|p| self.plugins[p].manifest().name);
        if replaces.is_none() {
            self.plugins.push(Placeholder::boxed(&manifest));
        }
        self.installed.push(Installed { manifest, files: plugin.files(), held: Some(plugin), builtin: None, replaces });
    }

    pub(crate) fn settle_installed(&mut self) -> Vec<usize> {
        let mut changed = vec![];
        for at in 0..self.installed.len() {
            let runs = self.may_run(&self.installed[at].manifest);
            if runs != self.installed[at].held.is_some() {
                continue;
            }
            if runs {
                self.swap_in(at);
            } else {
                let mut stopped = self.swap_out(at);
                stopped.stop();
                self.installed[at].held = Some(stopped);
            }
            changed.extend(self.plugin_index(&self.installed[at].manifest.id));
        }
        changed
    }

    fn swap_in(&mut self, at: usize) {
        let id = self.installed[at].manifest.id.clone();
        let slot = self.plugin_index(&id).expect("an installed Plugin has a place");
        let plugin = self.installed[at].held.take().expect("a held Plugin");
        let mut before = std::mem::replace(&mut self.plugins[slot], plugin);
        if self.installed[at].replaces.is_some() {
            before.turned_on(false);
            before.stop();
            self.installed[at].builtin = Some(before);
        }
        self.forget_what_was_told(&id);
    }

    fn swap_out(&mut self, at: usize) -> Box<dyn Plugin> {
        let manifest = self.installed[at].manifest.clone();
        let slot = self.plugin_index(&manifest.id).expect("an installed Plugin has a place");
        let instead = self.installed[at].builtin.take().unwrap_or_else(|| Placeholder::boxed(&manifest));
        self.forget_what_was_told(&manifest.id);
        std::mem::replace(&mut self.plugins[slot], instead)
    }

    fn forget_what_was_told(&mut self, id: &str) {
        self.delivered_settings.remove(id);
        self.told_on.remove(id);
        self.drop_working_toasts(id);
    }

    pub(crate) fn leave_swapped(&mut self, changed: &[usize]) -> Vec<Effect> {
        if changed.is_empty() {
            return vec![];
        }
        if self.views.iter().any(|v| changed.contains(&v.plugin())) {
            self.action_panel = None;
            self.abandon_run();
            self.leave_command_views();
            return self.set_query(String::new());
        }
        if self.visible && self.views.is_empty() {
            self.action_panel = None;
            self.reselect = self.results.get(self.selected).map(|r| r.row.id.clone());
            return self.search();
        }
        vec![]
    }

    pub(crate) fn open(&mut self) -> Vec<Effect> {
        let effects = self.show();
        if self.setup.is_none() && self.confirming.is_none() && self.settings_problem.is_none() {
            let blocked = self.blocked_to_tell().into_iter().map(Question::Blocked);
            let held = self.installed.iter().filter(|i| i.held.is_some() && !self.is_blocked(&i.manifest.id));
            let unasked = held.filter(|i| self.settings.should_ask_about(&i.manifest));
            let unasked = unasked.map(|i| Question::TurnOn(i.manifest.clone()));
            let updates = self.updates_to_ask_about().into_iter().map(Question::Update);
            let waiting: VecDeque<Question> = blocked.chain(unasked).chain(updates).collect();
            let of = waiting.len();
            self.ask_about_next(waiting, of);
        }
        effects
    }

    fn is_blocked(&self, id: &str) -> bool {
        self.blocked_because(id).is_some()
    }

    fn ask_about_next(&mut self, mut waiting: VecDeque<Question>, of: usize) {
        while let Some(question) = waiting.pop_front() {
            let Some(screen) = self.asked(&question) else { continue };
            let screen = Approval { at: of - waiting.len(), of, ..screen };
            self.confirming = Some(Confirming::Approval(Box::new(Asking { question, screen, then: waiting })));
            return;
        }
    }

    fn asked(&self, question: &Question) -> Option<Approval> {
        let screen = |title: String, icon: Icon, description: Option<String>| Approval {
            title,
            icon,
            description,
            intro: "It will be able to:".into(),
            permissions: vec![],
            replaces: None,
            at: 1,
            of: 1,
            confirm: "Turn On".into(),
            cancel: "Keep Off".into(),
        };
        let titles = |permissions: &[Permission]| permissions.iter().map(|p| permission_title(*p).into()).collect();
        Some(match question {
            Question::TurnOn(manifest) => {
                let id = &manifest.id;
                let installed = self.installed.iter().find(|i| i.manifest.id == *id && i.held.is_some())?;
                let more = self.settings.approved.contains_key(id) && !self.settings.kept_off.contains_key(id);
                let wanted = if more { self.settings.unapproved(manifest) } else { manifest.permissions.clone() };
                let title = match more {
                    true => format!("Turn {} back on?", manifest.name),
                    false => format!("Turn on {}?", manifest.name),
                };
                let mut asked = screen(title, icons::icon_for(manifest, None), manifest.description.clone());
                if more {
                    asked.intro = "It has changed, and now also wants to:".into();
                }
                Approval { permissions: titles(&wanted), replaces: installed.replaces.clone(), ..asked }
            }
            Question::Install(entry) => Approval {
                permissions: titles(entry.permissions()),
                confirm: "Install".into(),
                cancel: "Cancel".into(),
                ..screen(
                    format!("Install {}?", entry.name),
                    entry.shown_icon(&self.store.icons),
                    Some(entry.description.clone()),
                )
            },
            Question::Update(entry) => {
                let wanted = self.newly_wanted(entry);
                if wanted.is_empty() {
                    return None;
                }
                let icon = entry.shown_icon(&self.store.icons);
                Approval {
                    intro: "The new version also wants to:".into(),
                    permissions: titles(&wanted),
                    confirm: "Update".into(),
                    cancel: "Skip Update".into(),
                    ..screen(format!("Update {}?", entry.name), icon, Some(entry.description.clone()))
                }
            }
            Question::Blocked(id) => {
                let manifest = self.installed_manifest(id)?;
                let title = format!("{} was turned off", manifest.name);
                let why = self.blocked_because(id)?.to_string();
                Approval {
                    intro: String::new(),
                    confirm: "Uninstall".into(),
                    cancel: "Not Now".into(),
                    ..screen(title, icons::icon_for(manifest, None), Some(why))
                }
            }
        })
    }

    pub(crate) fn ask_to_install(&mut self, entry: PluginEntry) {
        self.ask_about_next([Question::Install(entry)].into(), 1);
    }

    pub(crate) fn ask_to_update(&mut self, entry: PluginEntry) {
        self.ask_about_next([Question::Update(entry)].into(), 1);
    }

    pub(crate) fn turn_on_installed(&mut self, id: &str) -> Vec<Effect> {
        let Some(at) = self.installed_at(id) else { return vec![] };
        let manifest = self.installed[at].manifest.clone();
        if self.is_blocked(id) {
            self.ask_about_next([Question::Blocked(id.into())].into(), 1);
            return vec![];
        }
        if manifest.permissions.is_empty() {
            return self.answer_about(&manifest, true);
        }
        self.ask_about_next([Question::TurnOn(manifest)].into(), 1);
        vec![]
    }

    pub(crate) fn approval_screen(&self) -> Option<Approval> {
        match &self.confirming {
            Some(Confirming::Approval(asking)) => Some(asking.screen.clone()),
            _ => None,
        }
    }

    pub(crate) fn stop_asking_about(&mut self, id: &str) {
        self.confirming.take_if(|c| matches!(c, Confirming::Approval(asking) if asking.question.is_about(id)));
    }

    pub(crate) fn answer_approval(&mut self, input: &Input) -> Option<Vec<Effect>> {
        let Some(Confirming::Approval(_)) = &self.confirming else { return None };
        let yes = match input {
            Input::Clicked(Target::Confirm) => true,
            Input::Shortcut(shortcut) if *shortcut == Shortcut::ctrl("Enter") => true,
            Input::Key(Key::Escape) | Input::Clicked(Target::Cancel) => false,
            Input::Shortcut(shortcut) if *shortcut == root_search_shortcut() => {
                self.confirming = None;
                return Some(vec![]);
            }
            Input::Clicked(Target::Elsewhere) => {
                self.confirming = None;
                return Some(vec![]);
            }
            Input::QueryChanged(_) => {
                self.query_revision = self.query_revision.wrapping_add(1);
                return Some(vec![]);
            }
            Input::FieldChanged { .. } => return Some(vec![]),
            input if input.is_key() || input.is_click() || input.is_typing() => return Some(vec![]),
            _ => return None,
        };
        let Some(Confirming::Approval(asking)) = self.confirming.take() else { return None };
        let Asking { question, screen, then } = *asking;
        let effects = match (question, yes) {
            (Question::TurnOn(manifest), yes) => self.answer_about(&manifest, yes),
            (Question::Install(entry), true) => self.download_plugin(entry, false, false),
            (Question::Install(_), false) => vec![],
            (Question::Update(entry), true) => self.download_plugin(entry, true, false),
            (Question::Update(entry), false) => self.keep_current(&entry),
            (Question::Blocked(id), true) => self.uninstall_plugin(&id),
            (Question::Blocked(id), false) => self.told_blocked(&id),
        };
        self.ask_about_next(then, screen.of);
        Some(effects)
    }

    fn answer_about(&mut self, manifest: &Manifest, turn_on: bool) -> Vec<Effect> {
        let mut settings = self.settings.clone();
        let id = manifest.id.clone();
        let permissions = manifest.permissions.iter().copied().collect();
        if turn_on {
            settings.kept_off.remove(&id);
            settings.disabled.remove(&id);
            settings.approved.insert(id, permissions);
        } else {
            settings.kept_off.insert(id, permissions);
        }
        let effects = self.save_changed_settings(settings);
        self.toast = Some(match turn_on {
            true => Toast::done(&format!("{} is on", manifest.name), ""),
            false => Toast::done(&format!("{} stays off", manifest.name), "Turn it on in Settings"),
        });
        effects
    }
}
