use crate::{Effect, Launcher, protocol::Plugin};

pub enum Reload {
    Loaded(Box<dyn Plugin>),
    Failed { plugin: Option<String>, problem: String },
}

impl Launcher {
    pub fn reload(&mut self, reload: Reload, now: crate::Timestamp) -> Vec<Effect> {
        self.now = now;
        match reload {
            Reload::Loaded(plugin) => {
                let id = plugin.manifest().id;
                match self.plugin_index(&id) {
                    Some(index) if index == self.settings_plugin => {
                        let message = format!("ilao's own Settings use the id \"{id}\".");
                        return vec![Effect::Notify { title: "A Plugin wasn't reloaded".into(), message }];
                    }
                    Some(index) => {
                        self.plugins[index] = plugin;
                        self.drop_working_toasts(&id);
                    }
                    None => self.plugins.push(plugin),
                }
                self.delivered_settings.remove(&id);
                self.told_on.remove(&id);
                let mut effects = self.bring_plugins_up_to_date();
                if let Some(index) = self.plugin_index(&id) {
                    self.reopen_view_of(index);
                }
                effects.extend(self.follow_command_hotkeys());
                self.settings_changed();
                effects.extend(self.follow_asking());
                effects
            }
            Reload::Failed { plugin, problem } => {
                let running = plugin.is_some_and(|id| self.plugin_index(&id).is_some());
                let keeps = if running { " The previous version keeps running." } else { "" };
                let message = format!("{}.{keeps}", problem.trim_end_matches('.'));
                vec![Effect::Notify { title: "A Plugin wasn't reloaded".into(), message }]
            }
        }
    }
}
