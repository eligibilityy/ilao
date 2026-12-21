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
};

/// Asks whether an installed Plugin may run with the Permissions it wants.
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Approval {
    pub title: String,
    pub icon: Icon,
    pub description: Option<String>,
    /// Leads into `permissions`, such as "It will be able to:".
    pub intro: String,
    pub permissions: Vec<String>,
    /// The Built-in Plugin this one would replace.
    pub replaces: Option<String>,
    /// Which of the waiting Plugins this is, counted from 1.
    pub at: usize,
    pub of: usize,
}

pub(crate) struct Installed {
    manifest: Manifest,
    held: Option<Box<dyn Plugin>>,
    builtin: Option<Box<dyn Plugin>>,
    replaces: Option<String>,
}

pub(crate) struct Asking {
    manifest: Manifest,
    screen: Approval,
    then: VecDeque<String>,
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
        self.settings.approves(manifest)
    }

    fn installed_at(&self, id: &str) -> Option<usize> {
        self.installed.iter().position(|i| i.manifest.id == id)
    }

    pub(crate) fn is_installed(&self, id: &str) -> bool {
        self.installed_at(id).is_some()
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
            self.installed[at].held = Some(plugin);
            return;
        }
        let replaces = slot.map(|p| self.plugins[p].manifest().name);
        if replaces.is_none() {
            self.plugins.push(Placeholder::boxed(&manifest));
        }
        self.installed.push(Installed { manifest, held: Some(plugin), builtin: None, replaces });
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
            let held = self.installed.iter().filter(|i| i.held.is_some());
            let unasked = held.filter(|i| self.settings.should_ask_about(&i.manifest));
            let waiting: VecDeque<String> = unasked.map(|i| i.manifest.id.clone()).collect();
            let of = waiting.len();
            self.ask_about_next(waiting, of);
        }
        effects
    }

    fn ask_about_next(&mut self, mut waiting: VecDeque<String>, of: usize) {
        while let Some(id) = waiting.pop_front() {
            let Some(installed) = self.installed.iter().find(|i| i.manifest.id == id && i.held.is_some()) else {
                continue;
            };
            let manifest = installed.manifest.clone();
            let more = self.settings.approved.contains_key(&id) && !self.settings.kept_off.contains_key(&id);
            let wanted = if more { self.settings.unapproved(&manifest) } else { manifest.permissions.clone() };
            let (title, intro) = match more {
                true => (format!("Turn {} back on?", manifest.name), "It has changed, and now also wants to:"),
                false => (format!("Turn on {}?", manifest.name), "It will be able to:"),
            };
            let screen = Approval {
                title,
                icon: icons::icon_for(&manifest, None),
                description: manifest.description.clone(),
                intro: intro.into(),
                permissions: wanted.into_iter().map(|p| permission_title(p).into()).collect(),
                replaces: installed.replaces.clone(),
                at: of - waiting.len(),
                of,
            };
            self.confirming = Some(Confirming::Approval(Box::new(Asking { manifest, screen, then: waiting })));
            return;
        }
    }

    pub(crate) fn turn_on_installed(&mut self, id: &str) -> Vec<Effect> {
        let Some(at) = self.installed_at(id) else { return vec![] };
        let manifest = self.installed[at].manifest.clone();
        if manifest.permissions.is_empty() {
            return self.answer_about(&manifest, true);
        }
        self.ask_about_next([id.to_string()].into(), 1);
        vec![]
    }

    pub(crate) fn approval_screen(&self) -> Option<Approval> {
        match &self.confirming {
            Some(Confirming::Approval(asking)) => Some(asking.screen.clone()),
            _ => None,
        }
    }

    pub(crate) fn stop_asking_about(&mut self, id: &str) {
        self.confirming.take_if(|c| matches!(c, Confirming::Approval(asking) if asking.manifest.id == id));
    }

    pub(crate) fn answer_approval(&mut self, input: &Input) -> Option<Vec<Effect>> {
        let Some(Confirming::Approval(_)) = &self.confirming else { return None };
        let turn_on = match input {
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
        let Asking { manifest, screen, then } = *asking;
        let effects = self.answer_about(&manifest, turn_on);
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
