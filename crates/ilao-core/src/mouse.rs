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
                | Target::SearchBox
                | Target::Argument(_)
                | Target::Confirm
                | Target::Cancel
                | Target::Field(_)
                | Target::Dropdown
                | Target::DropdownOption(_)
                | Target::Sidebar(_)
                | Target::Control(_)
                | Target::Back => self.close_panel_from_behind(),
                Target::TakeHotkey => vec![],
            };
        }
        if self.dropdown_open() {
            self.click_spent = true;
            if let Target::DropdownOption(place) = target {
                return self.choose_option(place);
            }
            self.close_dropdown();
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
            Target::SearchBox => {
                self.focus_argument(None);
                vec![]
            }
            Target::Argument(at) => {
                self.argument_clicked(at);
                vec![]
            }
            Target::Back => self.leave_view(),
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

    pub(crate) fn link_clicked(&mut self, address: String) -> Vec<Effect> {
        if self.action_panel.is_some() || self.dropdown_open() {
            return self.clicked(Target::Elsewhere);
        }
        if !self.visible || !is_web_address(&address) {
            return vec![];
        }
        let mut effects = vec![Effect::Open { target: address }];
        effects.extend(self.hide(false));
        effects
    }

    fn close_panel_from_behind(&mut self) -> Vec<Effect> {
        self.action_panel = None;
        self.click_spent = true;
        vec![]
    }
}

fn is_web_address(address: &str) -> bool {
    let scheme = address.split_once("://").map(|(scheme, _)| scheme.to_ascii_lowercase());
    matches!(scheme.as_deref(), Some("http" | "https"))
        && !address.contains(|c: char| c.is_whitespace() || c.is_control())
}
