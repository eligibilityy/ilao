use crate::{Effect, Launcher, PRIMARY, Target};

impl Launcher {
    pub(crate) fn double_clicked(&mut self, target: Target) -> Vec<Effect> {
        if self.in_settings() && self.query.is_empty() {
            return vec![];
        }
        match target {
            Target::Action(place) => self.run_shown_action(place),
            Target::Result(_) if self.action_panel.is_some() => self.close_panel_from_behind(),
            Target::Result(place) if place < self.results.len() => {
                self.selected = place;
                self.run_acted_on(PRIMARY)
            }
            _ => vec![],
        }
    }

    pub(crate) fn clicked(&mut self, target: Target) -> Vec<Effect> {
        if self.action_panel.is_some() {
            return match target {
                Target::Action(place) => {
                    self.select_shown_action(place);
                    vec![]
                }
                Target::ActionsButton => self.toggle_action_panel(),
                Target::PrimaryAction => self.run_acted_on(PRIMARY),
                Target::Result(_)
                | Target::Elsewhere
                | Target::Confirm
                | Target::Cancel
                | Target::Field(_)
                | Target::Dropdown
                | Target::DropdownOption(_)
                | Target::Sidebar(_)
                | Target::Control(_)
                | Target::Back => self.close_panel_from_behind(),
            };
        }
        if self.dropdown_open() {
            match target {
                Target::DropdownOption(place) => self.choose_option(place),
                _ => self.close_dropdown(),
            }
            self.panel_closed_by_click = true;
            return vec![];
        }
        if let Some(effects) = self.settings_clicked(target) {
            return effects;
        }
        match target {
            Target::Result(place) if place < self.results.len() => {
                self.selected = place;
                vec![]
            }
            Target::PrimaryAction => self.run_acted_on(PRIMARY),
            Target::ActionsButton => self.toggle_action_panel(),
            Target::Dropdown => {
                self.toggle_dropdown();
                vec![]
            }
            Target::Field(index) => self.field_clicked(index),
            Target::Back => self.go_back(),
            _ => vec![],
        }
    }

    pub(crate) fn right_clicked(&mut self, target: Target) -> Vec<Effect> {
        if let Target::Action(place) = target {
            self.select_shown_action(place);
            return vec![];
        }
        self.action_panel = None;
        self.close_dropdown();
        match target {
            Target::Result(place) if place < self.results.len() => {
                self.selected = place;
                self.toggle_action_panel()
            }
            _ => vec![],
        }
    }

    fn close_panel_from_behind(&mut self) -> Vec<Effect> {
        self.action_panel = None;
        self.panel_closed_by_click = true;
        vec![]
    }
}
