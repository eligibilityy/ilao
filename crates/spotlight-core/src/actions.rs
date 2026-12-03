use crate::{
    ActionPanel, ActionRow, Effect, Key, Launcher, PRIMARY, RootResult, SECONDARY, Shortcut, Source, protocol::Request,
    ranking,
};

pub(crate) struct OpenActionPanel {
    result: RootResult,
    filter: String,
    selected: usize,
}

pub(crate) fn action_panel_shortcut() -> Shortcut {
    Shortcut::ctrl("K")
}

impl OpenActionPanel {
    fn shown(&self) -> Vec<usize> {
        ranking::matching(&self.filter, self.result.actions.iter().map(|a| a.title.as_str()))
    }
}

impl Launcher {
    pub(crate) fn run_acted_on(&mut self, index: usize) -> Vec<Effect> {
        let Some(result) = self.acted_on() else { return vec![] };
        self.run_action(result, index)
    }

    fn acted_on(&self) -> Option<RootResult> {
        match &self.action_panel {
            Some(panel) => Some(panel.result.clone()),
            None => self.results.get(self.selected).cloned(),
        }
    }

    pub(crate) fn shortcut_pressed(&mut self, shortcut: &Shortcut) -> Vec<Effect> {
        if *shortcut == action_panel_shortcut() {
            return self.toggle_action_panel();
        }
        if *shortcut == Shortcut::ctrl("Enter") {
            return self.run_acted_on(SECONDARY);
        }
        let Some(result) = self.acted_on() else { return vec![] };
        let own_shortcut = |(index, a): &(usize, &crate::protocol::ActionSpec)| {
            *index > SECONDARY && a.shortcut.as_ref() == Some(shortcut)
        };
        match result.actions.iter().enumerate().find(own_shortcut).map(|(index, _)| index) {
            Some(index) => self.run_action(result, index),
            None => vec![],
        }
    }

    pub(crate) fn action_panel_key(&mut self, key: Key) -> Vec<Effect> {
        let Some(panel) = self.action_panel.as_mut() else { return vec![] };
        let shown = panel.shown();
        match key {
            Key::Up => panel.selected = panel.selected.saturating_sub(1),
            Key::Down => panel.selected = (panel.selected + 1).min(shown.len().saturating_sub(1)),
            Key::Escape => self.action_panel = None,
            Key::Enter => {
                let selected = panel.selected;
                return self.run_shown_action(selected);
            }
        }
        vec![]
    }

    pub(crate) fn run_shown_action(&mut self, place: usize) -> Vec<Effect> {
        let Some(panel) = self.action_panel.as_ref() else { return vec![] };
        let Some(&index) = panel.shown().get(place) else { return vec![] };
        let result = panel.result.clone();
        self.run_action(result, index)
    }

    pub(crate) fn select_shown_action(&mut self, place: usize) {
        if let Some(panel) = self.action_panel.as_mut()
            && place < panel.shown().len()
        {
            panel.selected = place;
        }
    }

    pub(crate) fn filter_actions(&mut self, filter: String) {
        if let Some(panel) = self.action_panel.as_mut() {
            panel.filter = filter;
            panel.selected = 0;
        }
    }

    pub(crate) fn toggle_action_panel(&mut self) -> Vec<Effect> {
        if self.action_panel.take().is_some() {
            return vec![];
        }
        if let Some(result) = self.results.get(self.selected).cloned() {
            self.action_panel = Some(OpenActionPanel { result, filter: String::new(), selected: 0 });
        }
        vec![]
    }

    pub(crate) fn action_panel_screen(&self) -> Option<ActionPanel> {
        let panel = self.action_panel.as_ref()?;
        let actions: Vec<ActionRow> = panel
            .shown()
            .into_iter()
            .map(|index| (index, &panel.result.actions[index]))
            .map(|(index, a)| ActionRow {
                id: a.id.clone(),
                title: a.title.clone(),
                icon: a.icon.clone(),
                shortcut: match index {
                    PRIMARY => Some(Shortcut::plain("Enter")),
                    SECONDARY => Some(Shortcut::ctrl("Enter")),
                    _ => a.shortcut.clone(),
                },
            })
            .collect();
        let selected = (!actions.is_empty()).then_some(panel.selected);
        Some(ActionPanel { filter: panel.filter.clone(), actions, selected })
    }

    fn run_action(&mut self, result: RootResult, index: usize) -> Vec<Effect> {
        let Some(action) = result.actions.get(index) else { return vec![] };
        self.action_panel = None;
        let requests = match &result.source {
            Source::Command { plugin, command_id } => self.plugins[*plugin].run_command(command_id),
            Source::PluginResult { plugin, result_id } => self.plugins[*plugin].run_action(result_id, &action.id),
        };
        // Remembering Quit would make Alt+Space then Enter quit again after every restart.
        let remembered = !requests.contains(&Request::QuitLauncher);
        if remembered {
            self.remember(&result);
        }
        let mut effects = self.set_query(String::new());
        for request in requests {
            match request {
                Request::QuitLauncher => effects.push(Effect::Quit),
                Request::LaunchApp { id } => {
                    effects.push(Effect::LaunchApp { id });
                    effects.extend(self.hide(false));
                }
                Request::LaunchAppAsAdministrator { id } => {
                    effects.push(Effect::LaunchAppAsAdministrator { id });
                    effects.extend(self.hide(false));
                }
                Request::ShowInExplorer { path } => {
                    effects.push(Effect::ShowInExplorer { path });
                    effects.extend(self.hide(false));
                }
                Request::CopyToClipboard { text } => {
                    effects.push(Effect::CopyToClipboard { text });
                    effects.extend(self.hide(true));
                }
            }
        }
        if remembered {
            effects.push(Effect::SaveFrecency(self.frecency.clone()));
        }
        effects
    }
}
