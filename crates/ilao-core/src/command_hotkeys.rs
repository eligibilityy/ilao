use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use crate::{
    Effect, Input, Launcher, PRIMARY, RootResult, Toast,
    form::FormState,
    protocol::{CommandMode, CommandSpec, FieldValue},
    selected_text::Starting,
    settings::{SettingChange, normalize_hotkey},
};

#[derive(Debug, Default)]
pub(crate) struct CommandHotkeys {
    registered: BTreeMap<String, String>,
    asked: BTreeMap<String, Asked>,
    refused: BTreeSet<String>,
    clashes: Clashes,
}

type Clashes = BTreeMap<(String, String), Option<String>>;

#[derive(Debug)]
struct Asked {
    command: String,
    by_user: bool,
}

impl CommandHotkeys {
    pub(crate) fn command_with(&self, hotkey: &str) -> Option<&str> {
        self.registered.get(hotkey).map(String::as_str)
    }

    pub(crate) fn lost(&self) -> BTreeMap<String, Option<String>> {
        self.clashes.iter().map(|((command, _), holder)| (command.clone(), holder.clone())).collect()
    }
}

impl Launcher {
    pub(crate) fn hotkey_of(&self, command: &str) -> Option<&str> {
        self.settings.hotkeys.get(command).map(String::as_str)
    }

    pub(crate) fn working_hotkey_of(&self, command: &str) -> Option<&str> {
        let registered = &self.command_hotkeys.registered;
        registered.iter().find(|(_, theirs)| *theirs == command).map(|(hotkey, _)| hotkey.as_str())
    }

    pub(crate) fn remove_command_hotkey(&mut self, result: &RootResult) -> Vec<Effect> {
        let command = result.row.id.clone();
        let mut effects = self.change_setting(SettingChange::CommandHotkey { command, hotkey: None });
        effects.extend(self.show_command_hotkeys());
        self.toast = Some(Toast::done("Hotkey removed", &result.row.title));
        effects
    }

    pub(crate) fn show_command_hotkeys(&mut self) -> Vec<Effect> {
        if self.in_command_view() || !self.visible {
            return vec![];
        }
        self.reselect = self.results.get(self.selected).map(|r| r.row.id.clone());
        self.search()
    }

    fn wanted_command_hotkeys(&self) -> BTreeMap<String, String> {
        self.command_hotkeys_and_clashes().0
    }

    fn command_hotkeys_and_clashes(&self) -> (BTreeMap<String, String>, Clashes) {
        let launcher_hotkey = self.settings.hotkey();
        let mut wanted = BTreeMap::new();
        let mut clashes = BTreeMap::new();
        for (command, hotkey) in &self.settings.hotkeys {
            let Ok(hotkey) = normalize_hotkey(hotkey) else { continue };
            if !self.command_is_on(command) {
                continue;
            }
            if hotkey == launcher_hotkey {
                clashes.insert((command.clone(), hotkey), None);
            } else if let Some(holder) = wanted.get(&hotkey) {
                clashes.insert((command.clone(), hotkey), Some(String::clone(holder)));
            } else {
                wanted.insert(hotkey, command.clone());
            }
        }
        (wanted, clashes)
    }

    fn tell_new_clashes(&mut self, clashes: Clashes) -> Vec<Effect> {
        let told = &self.command_hotkeys.clashes;
        let new: Vec<_> = clashes.iter().filter(|(clash, _)| !told.contains_key(*clash)).collect();
        let title_of = |command: &String| self.command_spec(command).map_or_else(|| command.clone(), |c| c.title);
        let effects = new
            .into_iter()
            .map(|((command, hotkey), holder)| {
                let held_by =
                    holder.as_ref().map_or("ilao's Hotkey".into(), |h| format!("the Hotkey for {}", title_of(h)));
                Effect::Notify {
                    title: format!("ilao can't use {hotkey}"),
                    message: format!("It's already {held_by}, so {} has no Hotkey.", title_of(command)),
                }
            })
            .collect();
        self.command_hotkeys.clashes = clashes;
        effects
    }

    fn command_is_on(&self, key: &str) -> bool {
        let Some((plugin, command)) = key.split_once('/') else { return false };
        let Some(index) = self.plugin_index(plugin) else { return false };
        self.manifest_of(index).commands.iter().any(|c| c.id == command)
    }

    pub(crate) fn follow_command_hotkeys(&mut self) -> Vec<Effect> {
        let (wanted, clashes) = self.command_hotkeys_and_clashes();
        let mut effects = self.tell_new_clashes(clashes);
        let hotkeys = &mut self.command_hotkeys;
        let unwanted: Vec<String> = hotkeys.registered.keys().filter(|h| !wanted.contains_key(*h)).cloned().collect();
        for hotkey in unwanted {
            hotkeys.registered.remove(&hotkey);
            effects.push(Effect::UnregisterCommandHotkey { hotkey });
        }
        for (hotkey, command) in wanted {
            if let Some(registered) = hotkeys.registered.get_mut(&hotkey) {
                *registered = command;
            } else if !hotkeys.asked.contains_key(&hotkey) && !hotkeys.refused.contains(&hotkey) {
                hotkeys.asked.insert(hotkey.clone(), Asked { command, by_user: false });
                effects.push(Effect::RegisterCommandHotkey { hotkey });
            }
        }
        effects
    }

    pub(crate) fn set_command_hotkey(&mut self, command: String, hotkey: String) -> Vec<Effect> {
        let Ok(hotkey) = normalize_hotkey(&hotkey) else { return vec![] };
        if self.command_hotkeys.command_with(&hotkey) == Some(command.as_str()) {
            return vec![];
        }
        if !self.command_is_on(&command) {
            let mut settings = self.settings.clone();
            settings.hotkeys.insert(command, hotkey);
            return self.save_changed_settings(settings);
        }
        self.command_hotkeys.refused.remove(&hotkey);
        self.command_hotkeys.asked.insert(hotkey.clone(), Asked { command, by_user: true });
        vec![Effect::RegisterCommandHotkey { hotkey }]
    }

    pub(crate) fn command_hotkey_registered(&mut self, hotkey: String) -> Vec<Effect> {
        let Some(asked) = self.command_hotkeys.asked.remove(&hotkey) else {
            return vec![Effect::UnregisterCommandHotkey { hotkey }];
        };
        if !asked.by_user && self.wanted_command_hotkeys().get(&hotkey) != Some(&asked.command) {
            return vec![Effect::UnregisterCommandHotkey { hotkey }];
        }
        self.command_hotkeys.registered.insert(hotkey.clone(), asked.command.clone());
        if !asked.by_user {
            return vec![];
        }
        let mut settings = self.settings.clone();
        settings.hotkeys.insert(asked.command, hotkey.clone());
        let mut effects = self.save_changed_settings(settings);
        effects.extend(self.show_command_hotkeys());
        effects.extend(self.recorder_heard(&hotkey, true).unwrap_or_default());
        effects
    }

    pub(crate) fn asks_for_command_hotkey(&self, hotkey: &str) -> bool {
        self.command_hotkeys.asked.get(hotkey).is_some_and(|a| a.by_user)
    }

    pub(crate) fn command_hotkey_unavailable(&mut self, hotkey: String) -> Vec<Effect> {
        let asked = self.command_hotkeys.asked.remove(&hotkey);
        self.command_hotkeys.refused.insert(hotkey.clone());
        if let Some(Asked { by_user: true, .. }) = asked
            && let Some(effects) = self.recorder_heard(&hotkey, false)
        {
            return effects;
        }
        match asked {
            Some(Asked { by_user: true, .. }) => {
                self.toast = Some(Toast::problem(&format!("{hotkey} is taken"), "Another app uses it."));
                vec![]
            }
            Some(Asked { command, .. }) => {
                let title = self.command_spec(&command).map_or(command, |c| c.title);
                vec![Effect::Notify {
                    title: format!("ilao can't use {hotkey}"),
                    message: format!("Another app is using it, so {title} has no Hotkey."),
                }]
            }
            None => vec![],
        }
    }

    pub(crate) fn recorded(&self, input: Input) -> Input {
        let pressed = match &input {
            Input::Hotkey => self.launcher_hotkey(),
            Input::CommandHotkeyPressed(hotkey) => Some(hotkey.as_str()),
            _ => None,
        };
        let recording = self.shown_form().and_then(FormState::recording);
        match (pressed, recording) {
            (Some(hotkey), Some(field)) if self.visible && self.action_panel.is_none() => {
                Input::FieldChanged { field: field.id.clone(), value: FieldValue::Text(hotkey.into()) }
            }
            _ => input,
        }
    }

    pub(crate) fn command_hotkey_pressed(&mut self, hotkey: &str) -> Vec<Effect> {
        let Some(key) = self.command_hotkeys.command_with(hotkey).map(String::from) else { return vec![] };
        let Some((plugin_id, command_id)) = key.split_once('/') else { return vec![] };
        let Some(plugin) = self.plugin_index(plugin_id) else { return vec![] };
        let manifest = self.manifest_of(plugin);
        let Some(command) = manifest.commands.iter().find(|c| c.id == command_id).cloned() else { return vec![] };
        if let Some(effects) = self.asking_hotkey_pressed(plugin, &command.id) {
            return effects;
        }
        if let Some(effects) = self.ask_before_hotkey(plugin, &command, hotkey) {
            return effects;
        }
        if command.mode == CommandMode::View {
            return self.open_command_by_hotkey(plugin, command);
        }
        let result = self.command_result(plugin, &manifest, command);
        let mut effects = self.run_by_hotkey(result, PRIMARY);
        if self.confirming.is_some() && !self.visible {
            if !self.has_unsaved_form() {
                self.leave_command_views();
                effects.extend(self.set_query(String::new()));
            }
            self.visible = true;
            effects.insert(0, Effect::Show);
        }
        effects
    }

    fn open_command_by_hotkey(&mut self, plugin: usize, command: crate::protocol::CommandSpec) -> Vec<Effect> {
        let showing = self.views.first().is_some_and(|v| v.plugin() == plugin && v.command_id() == command.id);
        if self.visible && showing {
            return self.hide(true);
        }
        if let Some(effects) = self.ask_before_losing_form() {
            return effects;
        }
        if command.selected_text {
            let command = Box::new(command);
            return vec![self.read_selected_text(Starting::ViewByHotkey { plugin, command })];
        }
        self.show_command_by_hotkey(plugin, command, None)
    }

    pub(crate) fn show_command_by_hotkey(
        &mut self,
        plugin: usize,
        command: CommandSpec,
        selected_text: Option<Arc<str>>,
    ) -> Vec<Effect> {
        self.action_panel = None;
        self.confirming = None;
        self.abandon_run();
        self.leave_command_views();
        let mut effects = vec![];
        if !self.visible {
            self.visible = true;
            effects.push(Effect::Show);
        }
        effects.extend(self.open_view_with_selected_text(plugin, command, selected_text, String::new()));
        effects
    }
}
