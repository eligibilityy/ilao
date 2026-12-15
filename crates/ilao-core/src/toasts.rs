use crate::{Effect, Launcher, Toast, ToastKind, protocol::PluginFailure};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToastId(pub u32);

pub(crate) struct PluginToast {
    plugin: String,
    id: ToastId,
    toast: Toast,
}

impl Launcher {
    pub(crate) fn shown_toast(&self) -> Option<Toast> {
        self.toast.clone().or_else(|| self.working_toasts.last().map(|t| t.toast.clone()))
    }

    pub(crate) fn plugin_toast(&mut self, plugin: String, id: ToastId, toast: Toast, news: bool) -> Vec<Effect> {
        if self.plugin_index(&plugin).is_none() || !self.settings.enabled(&plugin) {
            return vec![];
        }
        let showing =
            self.outcome_shown.as_ref().is_some_and(|(shown, t)| *shown == id && self.toast.as_ref() == Some(t));
        let working = self.working_toasts.iter().position(|t| t.id == id);
        if toast.kind == ToastKind::Working {
            if showing || working.is_none() {
                self.toast = None;
            }
            match working {
                Some(at) => self.working_toasts[at].toast = toast,
                None => self.working_toasts.push(PluginToast { plugin, id, toast }),
            }
            return vec![];
        }
        if let Some(at) = working {
            self.working_toasts.remove(at);
        }
        if !news && !showing {
            return vec![];
        }
        self.outcome_shown = Some((id, toast.clone()));
        self.show_outcome(toast)
    }

    pub(crate) fn plugin_toast_ended(&mut self, id: ToastId, failure: Option<&PluginFailure>) -> Vec<Effect> {
        let Some(at) = self.working_toasts.iter().position(|t| t.id == id) else { return vec![] };
        let PluginToast { plugin, .. } = self.working_toasts.remove(at);
        let (Some(failure), Some(plugin)) = (failure, self.plugin_index(&plugin)) else { return vec![] };
        self.show_outcome(Toast::failure(&self.plugins[plugin].manifest().name, failure))
    }

    pub(crate) fn drop_working_toasts(&mut self, plugin_id: &str) {
        self.working_toasts.retain(|t| t.plugin != plugin_id);
    }

    pub(crate) fn drop_toasts_of_plugins_turned_off(&mut self) {
        let settings = &self.settings;
        self.working_toasts.retain(|t| settings.enabled(&t.plugin));
    }

    fn show_outcome(&mut self, toast: Toast) -> Vec<Effect> {
        if self.visible && !self.asking_alone() {
            self.toast = Some(toast);
            return vec![];
        }
        self.toast.take_if(|shown| *shown == toast);
        let message = match toast.message.as_str() {
            "" => toast.title,
            message => format!("{}: {message}", toast.title),
        };
        vec![Effect::Hud { message, kind: toast.kind }]
    }
}
