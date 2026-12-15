use std::collections::BTreeMap;

use crate::{
    Effect, Launcher, Layout, Password, RootResult, Source, Symbol,
    favorites::is_launchers_own,
    protocol::{
        ActionSpec, CommandMode, CommandSpec, FieldKind, FieldSpec, FieldValue, ResultSpec, SettingKind, SettingSpec,
        SettingValue, ViewSpec,
    },
    settings::{self, SettingChange},
    settings_views::entered_value,
    views::OpenView,
};

const NEEDED: &str = "Needed to continue";

#[derive(Clone)]
pub(crate) enum Opening {
    Run { result: Box<RootResult>, index: usize },
    Keyword(String),
    Hotkey(String),
}

pub(crate) struct Asking {
    opening: Opening,
    pub(crate) hides_after: bool,
}

impl SettingSpec {
    fn must_be_set(&self) -> bool {
        let default = self.default.as_ref().filter(|_| !self.kind.is_password());
        let default = default.and_then(|d| settings::fits(&self.kind, d).ok());
        self.required && !matches!(self.kind, SettingKind::Checkbox { .. }) && default.is_none_or(|d| self.is_empty(&d))
    }

    pub(crate) fn may_be_dropped(&self, value: &SettingValue) -> bool {
        settings::default_of(self) == *value && (!self.must_be_set() || self.is_empty(value))
    }

    fn is_empty(&self, value: &SettingValue) -> bool {
        let is_text = matches!(self.kind, SettingKind::Text { .. } | SettingKind::Password { .. });
        is_text && matches!(value, SettingValue::Text(text) if text.trim().is_empty())
    }

    fn field(&self) -> FieldSpec {
        let (kind, placeholder) = match &self.kind {
            SettingKind::Text { placeholder } => (FieldKind::Text, placeholder.clone()),
            SettingKind::Password { placeholder } => (FieldKind::Password, placeholder.clone()),
            SettingKind::Number { .. } => (FieldKind::Text, None),
            SettingKind::Dropdown { options } => (FieldKind::Dropdown { options: options.clone() }, None),
            SettingKind::Checkbox { label } => (FieldKind::Checkbox { label: label.clone() }, None),
        };
        FieldSpec {
            id: self.id.clone(),
            title: self.title.clone(),
            description: self.description.clone(),
            kind,
            placeholder,
            value: None,
            error: None,
        }
    }

    fn answered_with(&self, entered: Option<&FieldValue>) -> Result<SettingValue, String> {
        let is_dropdown = matches!(self.kind, SettingKind::Dropdown { .. });
        match entered {
            Some(FieldValue::Text(text)) if !is_dropdown && text.trim().is_empty() => Err(NEEDED.into()),
            entered => entered_value(self, entered),
        }
    }
}

impl Launcher {
    fn missing_settings(&self, plugin: usize) -> Vec<SettingSpec> {
        let manifest = self.plugins[plugin].manifest();
        let given = self.settings.plugins.get(&manifest.id);
        let passwords = self.passwords.get(&manifest.id);
        let is_set = |spec: &SettingSpec| {
            let value = match &spec.kind {
                SettingKind::Password { .. } => {
                    passwords.and_then(|p| p.get(&spec.id)).map(|p| SettingValue::text(p.reveal()))
                }
                kind => given.and_then(|g| g.get(&spec.id)).and_then(|v| settings::fits(kind, v).ok()),
            };
            value.is_some_and(|v| !spec.is_empty(&v))
        };
        manifest.settings.into_iter().filter(|s| s.must_be_set() && !is_set(s)).collect()
    }

    pub(crate) fn ask_before_running(&mut self, result: &RootResult, index: usize) -> Option<Vec<Effect>> {
        let (Source::Command { plugin, command_id } | Source::Fallback { plugin, command_id }) = &result.source else {
            return None;
        };
        if is_launchers_own(result.actions.get(index)?) {
            return None;
        }
        let command = CommandSpec::new(command_id, &result.row.title);
        let opening = Opening::Run { result: Box::new(result.clone()), index };
        self.ask_if_missing(*plugin, command, opening, self.query.clone())
    }

    pub(crate) fn ask_before_hotkey(
        &mut self,
        plugin: usize,
        command: &CommandSpec,
        hotkey: &str,
    ) -> Option<Vec<Effect>> {
        if self.missing_settings(plugin).is_empty() {
            return None;
        }
        let (hidden, is_view) = (!self.visible, command.mode == CommandMode::View);
        self.action_panel = None;
        self.confirming = None;
        self.abandon_run();
        let mut effects = vec![];
        let mut hides_after = hidden;
        if hidden || is_view {
            self.leave_command_views();
            self.query.clear();
        } else if let Some(replaced) = self.asking_mut() {
            hides_after = std::mem::take(&mut replaced.hides_after);
            effects.extend(self.go_back());
        }
        if hidden {
            self.visible = true;
            effects.push(Effect::Show);
        }
        let opening = Opening::Hotkey(hotkey.into());
        let asking = Asking { opening, hides_after: hides_after && !is_view };
        effects.extend(self.open_asking(plugin, command.clone(), asking, self.query.clone()));
        Some(effects)
    }

    pub(crate) fn ask_before_keyword(
        &mut self,
        plugin: usize,
        command: &CommandSpec,
        text: &str,
    ) -> Option<Vec<Effect>> {
        self.ask_if_missing(plugin, command.clone(), Opening::Keyword(text.into()), String::new())
    }

    fn ask_if_missing(
        &mut self,
        plugin: usize,
        command: CommandSpec,
        opening: Opening,
        beneath: String,
    ) -> Option<Vec<Effect>> {
        if self.missing_settings(plugin).is_empty() {
            return None;
        }
        Some(self.open_asking(plugin, command, Asking { opening, hides_after: false }, beneath))
    }

    pub(crate) fn asking_hotkey_pressed(&mut self, plugin: usize, command: &str) -> Option<Vec<Effect>> {
        self.asking_view().filter(|v| v.plugin() == plugin && v.command_id() == command)?;
        if self.visible {
            return Some(self.hide(true));
        }
        self.visible = true;
        self.show_view_again();
        Some(vec![Effect::Show])
    }

    pub(crate) fn query_changed_while_asking(&mut self, text: &str) -> Option<Vec<Effect>> {
        let asking = self.asking_mut()?;
        if let Opening::Keyword(opened) = &mut asking.opening
            && let (Some((before, _)), Some((now, _))) = (opened.split_once(' '), text.split_once(' '))
            && before.eq_ignore_ascii_case(now)
        {
            *opened = text.into();
        }
        Some(vec![])
    }

    pub(crate) fn is_asking(&self) -> bool {
        self.asking_view().is_some()
    }

    fn asking_view(&self) -> Option<&OpenView> {
        self.views.last().filter(|v| v.asking.is_some())
    }

    fn asking_mut(&mut self) -> Option<&mut Asking> {
        self.views.last_mut()?.asking.as_mut()
    }

    pub(crate) fn follow_asking(&mut self) -> Vec<Effect> {
        let Some(view) = self.asking_view() else { return vec![] };
        let manifest = self.manifest_of(view.plugin());
        let id = view.command_id();
        let is_on = manifest.commands.iter().any(|c| c.id == id) || manifest.fallbacks.iter().any(|f| f.id == id);
        if !is_on || self.missing_settings(view.plugin()).is_empty() {
            self.action_panel = None;
            return self.go_back();
        }
        self.show_view_again();
        vec![]
    }

    pub(crate) fn asking_form(&self) -> Option<ViewSpec> {
        let view = self.asking_view()?;
        let title = format!("Set Up {}", self.plugins[view.plugin()].manifest().name);
        let save = ActionSpec::new("save", "Save and Continue").with_icon(Symbol::Check);
        Some(ViewSpec {
            results: vec![ResultSpec { actions: vec![save], ..ResultSpec::new("set-up", &title) }],
            layout: Layout::Form,
            title: Some(title),
            form: Some(self.missing_settings(view.plugin()).iter().map(SettingSpec::field).collect()),
            ..ViewSpec::default()
        })
    }

    pub(crate) fn save_asked(&mut self) -> Vec<Effect> {
        let Some(view) = self.asking_view() else { return vec![] };
        let Some(opening) = view.asking.as_ref().map(|a| a.opening.clone()) else { return vec![] };
        let missing = self.missing_settings(view.plugin());
        let plugin = self.plugins[view.plugin()].manifest().id;
        let entered = self.form_values().unwrap_or_default();
        let mut problems = BTreeMap::new();
        let mut changes = vec![];
        let mut values = self.settings.plugins.get(&plugin).cloned().unwrap_or_default();
        let mut others_changed = false;
        for spec in missing {
            match spec.answered_with(entered.get(&spec.id)) {
                Err(problem) => {
                    problems.insert(spec.id, problem);
                }
                Ok(SettingValue::Text(text)) if spec.kind.is_password() => {
                    let password = Some(Password::new(text));
                    changes.push(SettingChange::Password { plugin: plugin.clone(), setting: spec.id, password });
                }
                Ok(value) => {
                    values.insert(spec.id, value);
                    others_changed = true;
                }
            }
        }
        if !problems.is_empty() {
            self.refuse_form(problems);
            return vec![];
        }
        if others_changed {
            changes.push(SettingChange::PluginSettings { plugin, values });
        }
        let mut effects = self.go_back();
        for change in changes {
            effects.extend(self.change_setting(change));
        }
        effects.extend(match opening {
            Opening::Run { result, index } => self.run_action(*result, index),
            Opening::Keyword(text) => self.open_by_keyword(&text).unwrap_or_default(),
            Opening::Hotkey(hotkey) => self.command_hotkey_pressed(&hotkey),
        });
        effects
    }
}
