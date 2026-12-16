use serde::{Deserialize, Serialize};

use crate::{
    Effect, Launcher, RootResult, Shortcut, Source, Symbol, Toast,
    frecency::Seen,
    protocol::{ActionSpec, Ranking},
    settings::SettingChange,
};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Favorites(Vec<Favorite>);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Favorite {
    id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    saved: Option<Seen>,
}

impl Favorites {
    pub(crate) fn contains(&self, id: &str) -> bool {
        self.0.iter().any(|f| f.id == id)
    }

    pub(crate) fn ids(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(|f| f.id.as_str())
    }

    pub(crate) fn saved(&self, id: &str) -> Option<&Seen> {
        self.0.iter().find(|f| f.id == id)?.saved.as_ref()
    }

    pub(crate) fn add(&mut self, id: &str, saved: Option<Seen>) {
        if !self.contains(id) {
            self.0.push(Favorite { id: id.into(), saved });
        }
    }

    pub(crate) fn remove(&mut self, id: &str) {
        self.0.retain(|f| f.id != id);
    }

    fn swap(&mut self, a: &str, b: &str) {
        let at = |id: &str| self.0.iter().position(|f| f.id == id);
        if let (Some(a), Some(b)) = (at(a), at(b)) {
            self.0.swap(a, b);
        }
    }

    pub(crate) fn refresh(&mut self, id: &str, saved: Seen) {
        if let Some(favorite) = self.0.iter_mut().find(|f| f.id == id) {
            favorite.saved = Some(saved);
        }
    }
}

const ADD: &str = "launcher:add-favorite";
const REMOVE: &str = "launcher:remove-favorite";
const MOVE_UP: &str = "launcher:move-favorite-up";
const MOVE_DOWN: &str = "launcher:move-favorite-down";
const SETTINGS: &str = "launcher:settings";
const SET_HOTKEY: &str = "launcher:set-hotkey";
const REMOVE_HOTKEY: &str = "launcher:remove-hotkey";
pub(crate) const FAVORITES: &str = "Favorites";

pub(crate) fn is_launchers_own(action: &ActionSpec) -> bool {
    action.launchers_own
}

fn launchers(action: ActionSpec) -> ActionSpec {
    ActionSpec { launchers_own: true, ..action }
}

impl Launcher {
    pub(crate) fn with_launchers_actions(&self, result: RootResult) -> RootResult {
        let mut result = self.with_favorite_actions(result);
        if matches!(result.source, Source::Command { .. }) {
            let set = ActionSpec::new(SET_HOTKEY, "Set Hotkey").with_icon(Symbol::Keyboard);
            result.actions.push(launchers(set));
            if self.hotkey_of(&result.row.id).is_some() {
                let remove = ActionSpec::new(REMOVE_HOTKEY, "Remove Hotkey").with_icon(Symbol::CircleX);
                result.actions.push(launchers(remove));
            }
        }
        if !self.in_settings() {
            let settings = ActionSpec::new(SETTINGS, "Settings").with_icon(Symbol::Settings);
            result.actions.push(launchers(settings.with_shortcut(crate::actions::settings_shortcut())));
        }
        result
    }

    fn with_favorite_actions(&self, mut result: RootResult) -> RootResult {
        if !self.may_be_favorite(&result) {
            return result;
        }
        let toggle = if self.frecency.favorites().contains(&result.row.id) {
            ActionSpec::new(REMOVE, "Remove from Favorites").with_icon(Symbol::CircleX)
        } else {
            ActionSpec::new(ADD, "Add to Favorites").with_icon(Symbol::Plus)
        };
        result.actions.push(launchers(toggle.with_shortcut(Shortcut::ctrl_shift("F"))));
        let shown = self.shown_favorites();
        if let Some(at) = shown.iter().position(|id| *id == result.row.id) {
            if at > 0 {
                result.actions.push(launchers(
                    ActionSpec::new(MOVE_UP, "Move Up").with_shortcut(Shortcut::ctrl_shift("ArrowUp")),
                ));
            }
            if at + 1 < shown.len() {
                result.actions.push(launchers(
                    ActionSpec::new(MOVE_DOWN, "Move Down").with_shortcut(Shortcut::ctrl_shift("ArrowDown")),
                ));
            }
        }
        result
    }

    fn shown_favorites(&self) -> Vec<String> {
        if !self.query.is_empty() || self.in_command_view() {
            return vec![];
        }
        let Some(at) = self.empty_sections.iter().position(|s| s.title == FAVORITES) else { return vec![] };
        let start = self.empty_sections[at].start;
        let end = self.empty_sections.get(at + 1).map_or(self.results.len(), |s| s.start);
        self.results[start..end.min(self.results.len())].iter().map(|r| r.row.id.clone()).collect()
    }

    fn may_be_favorite(&self, result: &RootResult) -> bool {
        let source = matches!(result.source, Source::Command { .. } | Source::PluginResult { .. });
        source && !self.in_command_view() && result.ranking != Ranking::FromQuery && !result.row.answer
    }

    pub(crate) fn refresh_favorites(&mut self, arrived: &[RootResult]) -> Vec<Effect> {
        let mut changed = false;
        for result in arrived {
            let Some(seen) = self.saved_copy_of(result).filter(|_| self.frecency.favorites().contains(&result.row.id))
            else {
                continue;
            };
            if self.frecency.favorites().saved(&result.row.id) != Some(&seen) {
                self.frecency.favorites_mut().refresh(&result.row.id, seen);
                changed = true;
            }
        }
        if changed { vec![Effect::SaveFrecency(self.frecency.clone())] } else { vec![] }
    }

    pub(crate) fn run_launchers_action(&mut self, result: &RootResult, action: &str) -> Vec<Effect> {
        let id = result.row.id.clone();
        let mut told = None;
        match action {
            SETTINGS => {
                let category = self.settings_category_of(result.source.plugin());
                return self.open_settings_at(category);
            }
            SET_HOTKEY => {
                self.start_recording(result.clone(), action);
                return vec![];
            }
            REMOVE_HOTKEY => {
                let mut effects = self.change_setting(SettingChange::CommandHotkey { command: id, hotkey: None });
                effects.extend(self.show_command_hotkeys());
                self.toast = Some(Toast::done("Hotkey removed", &result.row.title));
                return effects;
            }
            ADD => {
                let saved = self.saved_copy_of(result);
                self.frecency.favorites_mut().add(&id, saved);
                told = Some("Added to Favorites");
            }
            REMOVE => {
                self.frecency.favorites_mut().remove(&id);
                told = Some("Removed from Favorites");
            }
            MOVE_UP | MOVE_DOWN => {
                let shown = self.shown_favorites();
                let Some(at) = shown.iter().position(|s| *s == id) else { return vec![] };
                let neighbour = if action == MOVE_UP { at.checked_sub(1) } else { Some(at + 1) };
                let Some(neighbour) = neighbour.and_then(|n| shown.get(n)) else { return vec![] };
                self.frecency.favorites_mut().swap(&id, neighbour);
            }
            _ => return vec![],
        }
        self.reselect = Some(id);
        let mut effects = self.search();
        if let Some(title) = told {
            self.toast = Some(Toast::done(title, &result.row.title));
        }
        effects.push(Effect::SaveFrecency(self.frecency.clone()));
        effects
    }
}
