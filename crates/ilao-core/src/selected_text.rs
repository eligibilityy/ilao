use std::sync::Arc;

use crate::{Effect, Launcher, RootResult, Source, protocol::CommandSpec};

pub(crate) struct Reading {
    id: u32,
    starting: Starting,
}

pub(crate) enum Starting {
    Run { result: Box<RootResult>, index: usize, by_hotkey: bool },
    ViewByHotkey { plugin: usize, command: Box<CommandSpec> },
}

impl Launcher {
    pub(crate) fn read_before_running(
        &mut self,
        result: &RootResult,
        index: usize,
        by_hotkey: bool,
    ) -> Option<Vec<Effect>> {
        let Source::Command { plugin, command_id } = &result.source else { return None };
        let reads = self.manifest_of(*plugin).commands.iter().any(|c| c.id == *command_id && c.selected_text);
        let starting = Starting::Run { result: Box::new(result.clone()), index, by_hotkey };
        reads.then(|| vec![self.read_selected_text(starting)])
    }

    pub(crate) fn read_selected_text(&mut self, starting: Starting) -> Effect {
        let id = self.next_reading;
        self.next_reading = self.next_reading.wrapping_add(1);
        self.reading = Some(Reading { id, starting });
        Effect::ReadSelectedText { id }
    }

    pub(crate) fn selected_text_read(&mut self, id: u32, text: Option<String>) -> Vec<Effect> {
        let Some(reading) = self.reading.take_if(|r| r.id == id) else { return vec![] };
        let text: Option<Arc<str>> = text.filter(|t| !t.trim().is_empty()).map(Arc::from);
        match reading.starting {
            Starting::Run { result, index, by_hotkey } => self.run_with_selected_text(*result, index, by_hotkey, text),
            Starting::ViewByHotkey { plugin, command } => self.show_command_by_hotkey(plugin, *command, text),
        }
    }
}
