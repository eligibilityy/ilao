use crate::{Color, Effect, Launcher};

impl Launcher {
    pub(crate) fn pick_color(&mut self, plugin: usize) -> Option<Effect> {
        if self.picking_color.is_some() {
            return None;
        }
        self.picking_color = Some(self.manifest_of(plugin).id);
        Some(Effect::PickColor)
    }

    pub(crate) fn color_picked(&mut self, color: Option<Color>) -> Vec<Effect> {
        let plugin = self.picking_color.take().filter(|plugin| self.settings.enabled(plugin));
        let Some((plugin, color)) = plugin.and_then(|id| self.plugin_index(&id)).zip(color) else { return vec![] };
        let requests = self.plugins[plugin].color_picked(&color);
        let name = self.manifest_of(plugin).name;
        self.carry_out_in_background(&name, requests)
    }
}
