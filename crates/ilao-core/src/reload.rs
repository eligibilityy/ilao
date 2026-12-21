use crate::{Effect, Launcher, Toast, protocol::Plugin};

pub enum Reload {
    Loaded(Box<dyn Plugin>),
    Failed {
        plugin: Option<String>,
        problem: String,
    },
    /// The folder of the Plugin with this id was deleted.
    Removed(String),
}

impl Launcher {
    pub fn reload(&mut self, reload: Reload, now: crate::Timestamp) -> Vec<Effect> {
        self.now = now;
        match reload {
            Reload::Loaded(plugin) => {
                let id = plugin.manifest().id;
                if self.plugin_index(&id) == Some(self.settings_plugin) {
                    let message = format!("ilao's Settings already use the id \"{id}\". Give your Plugin another one.");
                    return vec![Effect::Notify { title: "A Plugin wasn't reloaded".into(), message }];
                }
                let unasked = !self.is_installed(&id) && !self.settings.approved.contains_key(&id);
                let name = plugin.manifest().name;
                self.stop_asking_about(&id);
                self.install(plugin);
                self.settle_installed();
                let mut effects = self.bring_plugins_up_to_date();
                let slot = self.plugin_index(&id).expect("an installed Plugin has a place");
                if self.is_held(&id) {
                    effects.extend(self.leave_swapped(&[slot]));
                } else {
                    self.reopen_view_of(slot);
                    if unasked && self.settings.enabled(&id) {
                        self.toast = Some(Toast::done(&format!("{name} installed"), ""));
                    }
                }
                self.plugin_loaded(&id);
                effects.extend(self.follow_command_hotkeys());
                self.settings_changed();
                effects.extend(self.follow_asking());
                effects
            }
            Reload::Removed(id) => self.plugin_folder_gone(&id),
            Reload::Failed { plugin, problem } => {
                let mut effects = plugin.as_ref().map(|id| self.plugin_didnt_load(id)).unwrap_or_default();
                let running = plugin.is_some_and(|id| self.plugin_index(&id).is_some() && !self.is_held(&id));
                let keeps = if running { " The previous version keeps running." } else { "" };
                let message = format!("{}.{keeps}", problem.trim_end_matches('.'));
                effects.push(Effect::Notify { title: "A Plugin wasn't reloaded".into(), message });
                effects
            }
        }
    }
}
