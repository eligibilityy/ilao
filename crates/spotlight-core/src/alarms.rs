use crate::{Effect, Launcher, Timer, Timestamp, protocol::Request};

pub(crate) struct Alarm {
    key: u32,
    plugin: String,
    id: String,
}

#[derive(Default)]
pub(crate) struct Alarms {
    set: Vec<Alarm>,
    next_key: u32,
}

impl Launcher {
    pub(crate) fn set_alarm(&mut self, plugin: usize, id: String, at: Timestamp) -> Effect {
        let key = self.alarms.next_key;
        self.alarms.next_key = key.wrapping_add(1);
        let plugin = self.manifest_of(plugin).id;
        self.alarms.set.push(Alarm { key, plugin, id });
        Effect::StartTimer { timer: Timer::Alarm(key), after: at.since(self.now) }
    }

    pub(crate) fn alarm_went_off(&mut self, key: u32) -> Vec<Effect> {
        let Some(at) = self.alarms.set.iter().position(|a| a.key == key) else { return vec![] };
        let Alarm { plugin, id, .. } = self.alarms.set.remove(at);
        let Some(plugin) = self.plugin_index(&plugin) else { return vec![] };
        let requests = self.plugins[plugin].alarm(&id, self.now);
        let mut effects = vec![];
        for request in requests {
            match request {
                Request::Alarm { id, at } => effects.push(self.set_alarm(plugin, id, at)),
                Request::Notify { title, message } => effects.push(Effect::Remind { title, message }),
                _ => {}
            }
        }
        effects
    }
}
