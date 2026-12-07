use crate::{Effect, Launcher, PRIMARY, Target};

impl Launcher {
    pub(crate) fn double_clicked(&mut self, target: Target) -> Vec<Effect> {
        match target {
            Target::Action(place) => self.run_shown_action(place),
            Target::Result(_) if self.action_panel.is_some() => {
                self.action_panel = None;
                vec![]
            }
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
                Target::Result(_) | Target::Elsewhere | Target::Confirm | Target::Cancel | Target::Field(_) => {
                    self.action_panel = None;
                    vec![]
                }
            };
        }
        match target {
            Target::Result(place) if place < self.results.len() => {
                self.selected = place;
                vec![]
            }
            Target::PrimaryAction => self.run_acted_on(PRIMARY),
            Target::ActionsButton => self.toggle_action_panel(),
            Target::Field(index) => self.field_clicked(index),
            _ => vec![],
        }
    }

    pub(crate) fn right_clicked(&mut self, target: Target) -> Vec<Effect> {
        self.action_panel = None;
        match target {
            Target::Result(place) if place < self.results.len() => {
                self.selected = place;
                self.toggle_action_panel()
            }
            _ => vec![],
        }
    }
}
