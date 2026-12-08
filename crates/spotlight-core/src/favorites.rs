use serde::{Deserialize, Serialize};

use crate::{
    Effect, Launcher, RootResult, Shortcut, Source, Symbol,
    frecency::Seen,
    protocol::{ActionSpec, Ranking},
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

    pub(crate) fn refresh(&mut self, id: &str, saved: Seen) {
        if let Some(favorite) = self.0.iter_mut().find(|f| f.id == id) {
            favorite.saved = Some(saved);
        }
    }
}

const ADD: &str = "launcher:add-favorite";
const REMOVE: &str = "launcher:remove-favorite";

pub(crate) fn is_launchers_own(action: &ActionSpec) -> bool {
    action.id.starts_with("launcher:")
}

impl Launcher {
    pub(crate) fn with_launchers_actions(&self, mut result: RootResult) -> RootResult {
        if !self.may_be_favorite(&result) {
            return result;
        }
        let toggle = if self.frecency.favorites().contains(&result.row.id) {
            ActionSpec::new(REMOVE, "Remove from Favorites").with_icon(Symbol::CircleX)
        } else {
            ActionSpec::new(ADD, "Add to Favorites").with_icon(Symbol::Plus)
        };
        result.actions.push(toggle.with_shortcut(Shortcut::ctrl_shift("F")));
        result
    }

    fn may_be_favorite(&self, result: &RootResult) -> bool {
        let source = matches!(result.source, Source::Command { .. } | Source::PluginResult { .. });
        source && !self.in_command_view() && result.ranking != Ranking::FromQuery && !result.row.answer
    }

    pub(crate) fn refresh_favorites(&mut self, arrived: &[RootResult]) -> Vec<Effect> {
        let mut changed = false;
        for result in arrived {
            let Some(seen) = self.seen_as(result).filter(|_| self.frecency.favorites().contains(&result.row.id)) else {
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
        match action {
            ADD => {
                let saved = self.seen_as(result);
                self.frecency.favorites_mut().add(&id, saved);
            }
            REMOVE => self.frecency.favorites_mut().remove(&id),
            _ => return vec![],
        }
        self.reselect = Some(id);
        let mut effects = self.search();
        effects.push(Effect::SaveFrecency(self.frecency.clone()));
        effects
    }
}
