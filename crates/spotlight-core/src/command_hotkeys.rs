use std::collections::{BTreeMap, BTreeSet};

use crate::{Effect, Launcher, PRIMARY, Toast, protocol::CommandMode, settings::normalize_hotkey};

#[derive(Debug, Default)]
pub(crate) struct CommandHotkeys {
    registered: BTreeMap<String, String>,
    asked: BTreeMap<String, Asked>,
    refused: BTreeSet<String>,
}

#[derive(Debug)]
struct Asked {
    command: String,
    in_settings_view: bool,
}

impl CommandHotkeys {
    pub(crate) fn command_with(&self, hotkey: &str) -> Option<&str> {
        self.registered.get(hotkey).map(String::as_str)
    }
}

impl Launcher {
    fn wanted_command_hotkeys(&self) -> BTreeMap<String, String> {
        let launcher_hotkey = self.settings.hotkey();
        let mut wanted = BTreeMap::new();
        for (command, hotkey) in &self.settings.hotkeys {
            let Ok(hotkey) = normalize_hotkey(hotkey) else { continue };
            if hotkey == launcher_hotkey || wanted.contains_key(&hotkey) || !self.command_is_on(command) {
                continue;
            }
            wanted.insert(hotkey, command.clone());
        }
        wanted
    }

    fn command_is_on(&self, key: &str) -> bool {
        let Some((plugin, command)) = key.split_once('/') else { return false };
        let Some(index) = self.plugin_index(plugin) else { return false };
        self.manifest_of(index).commands.iter().any(|c| c.id == command)
    }

    pub(crate) fn follow_command_hotkeys(&mut self) -> Vec<Effect> {
        let wanted = self.wanted_command_hotkeys();
        let hotkeys = &mut self.command_hotkeys;
        let mut effects = vec![];
        let unwanted: Vec<String> = hotkeys.registered.keys().filter(|h| !wanted.contains_key(*h)).cloned().collect();
        for hotkey in unwanted {
            hotkeys.registered.remove(&hotkey);
            effects.push(Effect::UnregisterCommandHotkey { hotkey });
        }
        for (hotkey, command) in wanted {
            if let Some(registered) = hotkeys.registered.get_mut(&hotkey) {
                *registered = command;
            } else if !hotkeys.asked.contains_key(&hotkey) && !hotkeys.refused.contains(&hotkey) {
                hotkeys.asked.insert(hotkey.clone(), Asked { command, in_settings_view: false });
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
        self.command_hotkeys.asked.insert(hotkey.clone(), Asked { command, in_settings_view: true });
        vec![Effect::RegisterCommandHotkey { hotkey }]
    }

    pub(crate) fn command_hotkey_registered(&mut self, hotkey: String) -> Vec<Effect> {
        let Some(asked) = self.command_hotkeys.asked.remove(&hotkey) else {
            return vec![Effect::UnregisterCommandHotkey { hotkey }];
        };
        if !asked.in_settings_view && self.wanted_command_hotkeys().get(&hotkey) != Some(&asked.command) {
            return vec![Effect::UnregisterCommandHotkey { hotkey }];
        }
        self.command_hotkeys.registered.insert(hotkey.clone(), asked.command.clone());
        if !asked.in_settings_view {
            return vec![];
        }
        let mut settings = self.settings.clone();
        settings.hotkeys.insert(asked.command, hotkey);
        self.save_changed_settings(settings)
    }

    pub(crate) fn command_hotkey_unavailable(&mut self, hotkey: String) -> Vec<Effect> {
        let asked = self.command_hotkeys.asked.remove(&hotkey);
        self.command_hotkeys.refused.insert(hotkey.clone());
        match asked {
            Some(Asked { in_settings_view: true, .. }) => {
                self.toast =
                    Some(Toast { title: format!("{hotkey} is taken"), message: "Another app uses it.".into() });
                vec![]
            }
            Some(Asked { command, .. }) => {
                let title = self.command_spec(&command).map_or(command, |c| c.title);
                vec![Effect::Notify {
                    title: format!("Spotlight can't use {hotkey}"),
                    message: format!("Another app is using it, so {title} has no Hotkey."),
                }]
            }
            None => vec![],
        }
    }

    pub(crate) fn command_hotkey_pressed(&mut self, hotkey: &str) -> Vec<Effect> {
        let Some(key) = self.command_hotkeys.command_with(hotkey).map(String::from) else { return vec![] };
        let Some((plugin_id, command_id)) = key.split_once('/') else { return vec![] };
        let Some(plugin) = self.plugin_index(plugin_id) else { return vec![] };
        let manifest = self.manifest_of(plugin);
        let Some(command) = manifest.commands.iter().find(|c| c.id == command_id).cloned() else { return vec![] };
        if command.mode == CommandMode::View {
            return self.open_command_by_hotkey(plugin, command);
        }
        let result = self.command_result(plugin, &manifest, command);
        let mut effects = self.run_by_hotkey(result, PRIMARY);
        if self.confirming.is_some() && !self.visible {
            self.leave_command_views();
            effects.extend(self.set_query(String::new()));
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
        self.action_panel = None;
        self.confirming = None;
        self.abandon_run();
        self.leave_command_views();
        let mut effects = vec![];
        if !self.visible {
            self.visible = true;
            effects.push(Effect::Show);
        }
        effects.extend(self.open_view(plugin, command, None, String::new(), String::new(), false));
        effects
    }
}
