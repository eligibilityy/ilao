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
};

const NEEDED: &str = "Needed to continue";

#[derive(Clone)]
pub(crate) enum Opening {
    Run { result: Box<RootResult>, index: usize },
    Keyword(String),
    Hotkey(String),
}

pub(crate) struct Asking {
    settings: Vec<String>,
    opening: Opening,
    pub(crate) hides_after: bool,
}

impl SettingSpec {
    pub(crate) fn must_be_set(&self) -> bool {
        let default = self.default.as_ref().filter(|_| !self.kind.is_password());
        let default = default.and_then(|d| settings::fits(&self.kind, d).ok());
        self.required && !matches!(self.kind, SettingKind::Checkbox { .. }) && default.is_none_or(|d| self.is_empty(&d))
    }

    pub(crate) fn is_empty(&self, value: &SettingValue) -> bool {
        let typed = matches!(self.kind, SettingKind::Text { .. } | SettingKind::Password { .. });
        typed && matches!(value, SettingValue::Text(text) if text.trim().is_empty())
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
        let chosen = matches!(self.kind, SettingKind::Dropdown { .. });
        match entered {
            Some(FieldValue::Text(text)) if !chosen && text.trim().is_empty() => Err(NEEDED.into()),
            entered => entered_value(self, entered),
        }
    }
}

impl Launcher {
    fn missing_settings(&self, plugin: usize) -> Vec<String> {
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
        let missing = manifest.settings.into_iter().filter(|s| s.must_be_set() && !is_set(s));
        missing.map(|s| s.id).collect()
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
        self.ask_for_missing(*plugin, command, opening, self.query.clone(), false)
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
        let mut beneath = self.query.clone();
        if hidden || is_view {
            self.leave_command_views();
            beneath.clear();
        }
        let mut effects = vec![];
        if hidden {
            self.visible = true;
            effects.push(Effect::Show);
        }
        let opening = Opening::Hotkey(hotkey.into());
        effects.extend(self.ask_for_missing(plugin, command.clone(), opening, beneath, hidden && !is_view)?);
        Some(effects)
    }

    pub(crate) fn ask_for_missing(
        &mut self,
        plugin: usize,
        command: CommandSpec,
        opening: Opening,
        beneath: String,
        hides_after: bool,
    ) -> Option<Vec<Effect>> {
        let settings = self.missing_settings(plugin);
        if settings.is_empty() {
            return None;
        }
        Some(self.open_asking(plugin, command, Asking { settings, opening, hides_after }, beneath))
    }

    pub(crate) fn asking_hotkey_pressed(&mut self, plugin: usize, command: &str) -> Option<Vec<Effect>> {
        self.views.last().filter(|v| v.asking.is_some() && v.plugin() == plugin && v.command_id() == command)?;
        if self.visible {
            return Some(self.hide(true));
        }
        self.visible = true;
        self.show_view_again();
        Some(vec![Effect::Show])
    }

    pub(crate) fn typed_while_asked(&mut self, text: &str) -> Option<Vec<Effect>> {
        let asking = self.views.last_mut()?.asking.as_mut()?;
        if let Opening::Keyword(opened) = &mut asking.opening
            && let (Some((before, _)), Some((now, _))) = (opened.split_once(' '), text.split_once(' '))
            && before.eq_ignore_ascii_case(now)
        {
            *opened = text.into();
        }
        Some(vec![])
    }

    pub(crate) fn is_asking(&self) -> bool {
        self.views.last().is_some_and(|v| v.asking.is_some())
    }

    fn asked_settings(&self) -> Vec<SettingSpec> {
        let Some((view, asking)) = self.views.last().and_then(|v| Some((v, v.asking.as_ref()?))) else {
            return vec![];
        };
        let mut specs = self.plugins[view.plugin()].manifest().settings;
        specs.retain(|s| asking.settings.contains(&s.id));
        specs
    }

    pub(crate) fn asking_view(&self) -> Option<ViewSpec> {
        let view = self.views.last().filter(|v| v.asking.is_some())?;
        let title = format!("Set Up {}", self.plugins[view.plugin()].manifest().name);
        let save = ActionSpec::new("save", "Save and Continue").with_icon(Symbol::Check);
        Some(ViewSpec {
            results: vec![ResultSpec { actions: vec![save], ..ResultSpec::new("set-up", &title) }],
            layout: Layout::Form,
            title: Some(title),
            form: Some(self.asked_settings().iter().map(SettingSpec::field).collect()),
            ..ViewSpec::default()
        })
    }

    pub(crate) fn save_asked(&mut self) -> Vec<Effect> {
        let Some((view, asking)) = self.views.last().and_then(|v| Some((v, v.asking.as_ref()?))) else {
            return vec![];
        };
        let opening = asking.opening.clone();
        let plugin = self.plugins[view.plugin()].manifest().id;
        let entered = self.form_values().unwrap_or_default();
        let mut problems = BTreeMap::new();
        let mut changes = vec![];
        let mut values = self.settings.plugins.get(&plugin).cloned().unwrap_or_default();
        let mut others_changed = false;
        for spec in self.asked_settings() {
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
        let mut effects: Vec<Effect> = changes.into_iter().flat_map(|change| self.change_setting(change)).collect();
        effects.extend(self.go_back());
        effects.extend(match opening {
            Opening::Run { result, index } => self.run_action(*result, index),
            Opening::Keyword(text) => self.open_by_keyword(&text).unwrap_or_default(),
            Opening::Hotkey(hotkey) => self.command_hotkey_pressed(&hotkey),
        });
        effects
    }
}
