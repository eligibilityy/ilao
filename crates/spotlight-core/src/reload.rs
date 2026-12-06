use crate::{Effect, Launcher, protocol::Plugin};

/// A Plugin read again from the plugins folder, such as after the dev command rebuilt it.
pub enum Reload {
    Loaded(Box<dyn Plugin>),
    /// `plugin` is the id of the Plugin it would have replaced, when the Manifest could be read.
    Failed {
        plugin: Option<String>,
        problem: String,
    },
}

impl Launcher {
    /// A loaded Plugin replaces the one with its id, or joins the others if it is new.
    pub fn reload(&mut self, reload: Reload, now: crate::Timestamp) -> Vec<Effect> {
        self.now = now;
        match reload {
            Reload::Loaded(plugin) => {
                let id = plugin.manifest().id;
                match self.plugin_index(&id) {
                    Some(index) if index == self.settings_plugin => {
                        let message = format!("Spotlight's own Settings use the id \"{id}\".");
                        return vec![Effect::Notify { title: "A Plugin wasn't reloaded".into(), message }];
                    }
                    Some(index) => {
                        self.plugins[index] = plugin;
                        // The new Plugin has no View open, so it is asked to show it from the start.
                        self.reopen_view_of(index);
                    }
                    None => self.plugins.push(plugin),
                }
                // The new Plugin hasn't had its settings yet.
                self.delivered_settings.remove(&id);
                let effects = self.send_plugin_settings();
                self.settings_changed();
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
