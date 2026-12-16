use std::collections::BTreeMap;

use crate::{
    ArgumentField, Arguments, Effect, Key, Launcher, RootResult, Source,
    dropdown::ViewDropdown,
    protocol::{ArgumentKind, ArgumentSpec, CommandMode, DropdownItemSpec, DropdownSpec},
    search::result_id,
};

#[derive(Default)]
pub(crate) struct TypedArguments {
    command: String,
    values: BTreeMap<String, String>,
    focused: Option<usize>,
    refused: bool,
    choosing: Option<ViewDropdown>,
}

impl ArgumentSpec {
    fn items(&self) -> Option<Vec<DropdownItemSpec>> {
        let ArgumentKind::Dropdown { options } = &self.kind else { return None };
        let item =
            |value: &str, title: &str| DropdownItemSpec { value: value.into(), title: title.into(), section: None };
        let none = (!self.required).then(|| item("", "None"));
        Some(none.into_iter().chain(options.iter().map(|o| item(&o.value, &o.title))).collect())
    }
}

fn first_missing(specs: &[ArgumentSpec], values: &BTreeMap<String, String>) -> Option<usize> {
    specs.iter().position(|s| s.required && values.get(&s.id).is_none_or(|v| v.trim().is_empty()))
}

fn filling_first(specs: &[ArgumentSpec], text: &str) -> BTreeMap<String, String> {
    let first = specs.first().filter(|s| s.kind == ArgumentKind::Text && !text.is_empty());
    first.map(|s| (s.id.clone(), text.to_string())).into_iter().collect()
}

impl Launcher {
    fn arguments_of(&self, source: &Source) -> Vec<ArgumentSpec> {
        let (Source::Command { plugin, command_id } | Source::Fallback { plugin, command_id }) = source else {
            return vec![];
        };
        let mut commands = self.manifest_of(*plugin).commands.into_iter();
        let command = commands.find(|c| c.id == *command_id && c.mode == CommandMode::NoView);
        command.map(|c| c.arguments).unwrap_or_default()
    }

    fn offered_arguments(&self) -> Option<(&str, Vec<ArgumentSpec>)> {
        let selected = self.results.get(self.selected).filter(|_| self.visible && !self.in_command_view())?;
        let is_command = matches!(selected.source, Source::Command { .. });
        let specs = if is_command { self.arguments_of(&selected.source) } else { vec![] };
        (!specs.is_empty()).then_some((&selected.row.id, specs))
    }

    pub(crate) fn follow_arguments(&mut self) {
        let offered = self.offered_arguments().map(|(command, _)| command.to_string());
        if self.arguments.as_ref().map(|a| &a.command) != offered.as_ref() {
            self.arguments = offered.map(|command| TypedArguments { command, ..TypedArguments::default() });
        }
    }

    pub(crate) fn arguments_screen(&self) -> Option<Arguments> {
        let (command, specs) = self.offered_arguments()?;
        let typed = self.arguments.as_ref().filter(|a| a.command == command)?;
        let missing = first_missing(&specs, &typed.values).filter(|_| typed.refused);
        let field = |(at, spec): (usize, &ArgumentSpec)| {
            let value = typed.values.get(&spec.id).cloned().unwrap_or_default();
            let title_of = |items: Vec<DropdownItemSpec>| {
                items.into_iter().find(|i| !value.is_empty() && i.value == value).map(|i| i.title).unwrap_or_default()
            };
            ArgumentField {
                id: spec.id.clone(),
                title: spec.title.clone(),
                required: spec.required,
                chosen: spec.items().map(title_of),
                missing: missing == Some(at),
                value,
            }
        };
        Some(Arguments {
            fields: specs.iter().enumerate().map(field).collect(),
            focused: typed.focused,
            choosing: typed.choosing.as_ref().and_then(|d| d.screen().list),
        })
    }

    pub(crate) fn argument_dropdown(&self) -> Option<&ViewDropdown> {
        self.arguments.as_ref()?.choosing.as_ref()
    }

    pub(crate) fn argument_dropdown_mut(&mut self) -> Option<&mut ViewDropdown> {
        self.arguments.as_mut()?.choosing.as_mut()
    }

    pub(crate) fn stop_choosing_argument(&mut self) -> bool {
        self.arguments.as_mut().is_some_and(|a| a.choosing.take().is_some())
    }

    pub(crate) fn choose_argument(&mut self, value: &str) -> bool {
        if !self.stop_choosing_argument() {
            return false;
        }
        if let Some(spec) = self.focused_argument() {
            self.change_argument(&spec.id, value.into());
        }
        true
    }

    fn focused_argument(&self) -> Option<ArgumentSpec> {
        let at = self.arguments.as_ref()?.focused?;
        self.offered_arguments()?.1.into_iter().nth(at)
    }

    pub(crate) fn change_argument(&mut self, id: &str, value: String) {
        let offered = self.offered_arguments().is_some_and(|(_, specs)| specs.iter().any(|s| s.id == id));
        if let Some(typed) = self.arguments.as_mut().filter(|_| offered) {
            typed.values.insert(id.into(), value);
            typed.refused = false;
        }
    }

    pub(crate) fn focus_argument(&mut self, at: Option<usize>) {
        if let Some(typed) = self.arguments.as_mut() {
            typed.focused = at;
            typed.choosing = None;
        }
    }

    pub(crate) fn in_argument(&self) -> bool {
        self.arguments.as_ref().is_some_and(|a| a.focused.is_some())
    }

    pub(crate) fn argument_clicked(&mut self, at: usize) {
        self.focus_argument(Some(at));
        let Some(spec) = self.focused_argument() else { return self.focus_argument(None) };
        let Some(typed) = self.arguments.as_mut() else { return };
        let value = typed.values.get(&spec.id).cloned().unwrap_or_default();
        typed.choosing = spec.items().map(|items| ViewDropdown::opened(DropdownSpec { items, value }));
    }

    pub(crate) fn focus_previous_argument(&mut self) -> bool {
        let Some(count) = self.offered_arguments().map(|(_, specs)| specs.len()) else { return false };
        let focused = self.arguments.as_ref().and_then(|a| a.focused);
        self.focus_argument(focused.map_or(Some(count - 1), |at| at.checked_sub(1)));
        true
    }

    pub(crate) fn argument_key(&mut self, key: Key) -> bool {
        let Some((_, specs)) = self.offered_arguments() else { return false };
        let Some(typed) = self.arguments.as_ref() else { return false };
        let focused = typed.focused;
        if key == Key::Tab {
            self.focus_argument(Some(focused.map_or(0, |at| at + 1)).filter(|at| *at < specs.len()));
            return true;
        }
        let Some((at, spec)) = focused.and_then(|at| Some((at, specs.get(at)?))) else { return false };
        let value = typed.values.get(&spec.id).cloned().unwrap_or_default();
        match key {
            Key::Escape => self.focus_argument(None),
            Key::Backspace if at == 0 && value.is_empty() => self.focus_argument(None),
            Key::Up | Key::Down => {
                let Some(items) = spec.items() else { return key == Key::Up && self.selected == 0 };
                let next = match items.iter().position(|i| i.value == value) {
                    Some(now) if key == Key::Up => now.saturating_sub(1),
                    Some(now) => (now + 1).min(items.len() - 1),
                    None => 0,
                };
                self.change_argument(&spec.id, items[next].value.clone());
            }
            _ => return false,
        }
        true
    }

    pub(crate) fn jump_by_keyword(&mut self, word: &str, rest: &str) -> Option<Vec<Effect>> {
        let (plugin, command) = self.command_by_keyword(word, |c| !c.arguments.is_empty())?;
        let id = result_id(&self.manifest_of(plugin).id, &command.id);
        let values = filling_first(&command.arguments, rest);
        Some(self.open_at_argument(id, word.into(), values, 0))
    }

    fn open_at_argument(
        &mut self,
        command: String,
        query: String,
        values: BTreeMap<String, String>,
        at: usize,
    ) -> Vec<Effect> {
        if let Some(effects) = self.ask_before_losing_form() {
            return effects;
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
        effects.extend(self.set_query_at(query, command.clone()));
        self.arguments = Some(TypedArguments { command, values, focused: Some(at), ..TypedArguments::default() });
        effects
    }

    pub(crate) fn ask_for_missing_argument(&mut self, result: &mut RootResult) -> Option<Vec<Effect>> {
        let specs = self.arguments_of(&result.source);
        if specs.is_empty() {
            return None;
        }
        let typed = self.arguments.as_mut().filter(|a| a.command == result.row.id);
        if result.arguments.is_empty() {
            result.arguments = match (&result.source, &typed) {
                (Source::Fallback { .. }, _) => filling_first(&specs, self.query.trim()),
                (_, Some(typed)) => typed.values.clone(),
                _ => BTreeMap::new(),
            };
        }
        let Some(at) = first_missing(&specs, &result.arguments) else {
            result.arguments.retain(|_, value| !value.trim().is_empty());
            return None;
        };
        if let Some(typed) = typed {
            (typed.focused, typed.refused) = (Some(at), true);
            return Some(vec![]);
        }
        let (Source::Command { plugin, command_id } | Source::Fallback { plugin, command_id }) = &result.source else {
            return None;
        };
        let command = result_id(&self.manifest_of(*plugin).id, command_id);
        Some(self.open_at_argument(command, String::new(), result.arguments.clone(), at))
    }
}
