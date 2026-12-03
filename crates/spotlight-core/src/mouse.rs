//! The mouse: pointing at a row selects it, clicking runs it, right-clicking opens its
//! Action Panel. While the panel is open, the list behind it is out of reach: a click
//! there only closes the panel, as a click outside any popover would.
//!
//! Unlike keys, clicks act on exactly what's on screen, so they never stop waiting for
//! slow Plugins first (that could change what's under the pointer).

use crate::{Effect, Launcher, PRIMARY, Target};

impl Launcher {
    pub(crate) fn pointed_at(&mut self, target: Target) {
        match target {
            Target::Action(place) => self.select_shown_action(place),
            Target::Result(place) if self.action_panel.is_none() && place < self.results.len() => {
                self.selected = place;
            }
            _ => {}
        }
    }

    pub(crate) fn clicked(&mut self, target: Target) -> Vec<Effect> {
        if self.action_panel.is_some() {
            return match target {
                Target::Action(place) => self.run_shown_action(place),
                Target::ActionsButton => self.toggle_action_panel(),
                Target::PrimaryAction => self.run_acted_on(PRIMARY),
                Target::Result(_) | Target::Elsewhere => {
                    self.action_panel = None;
                    vec![]
                }
            };
        }
        match target {
            Target::Result(place) if place < self.results.len() => {
                self.selected = place;
                self.run_acted_on(PRIMARY)
            }
            Target::PrimaryAction => self.run_acted_on(PRIMARY),
            Target::ActionsButton => self.toggle_action_panel(),
            _ => vec![],
        }
    }

    /// Right-clicking a Result opens its Action Panel (closing any other first).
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
