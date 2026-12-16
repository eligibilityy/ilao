use std::time::Duration;

use crate::{Effect, Launcher, Timestamp};

const CHECK_EVERY: Duration = Duration::from_secs(24 * 60 * 60);

pub(crate) const ABOUT: &str = "about";

/// What the launcher knows about a newer version of itself.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum UpdateState {
    /// A development build, which can't be updated.
    #[default]
    NotInstalled,
    NotChecked,
    Checking,
    UpToDate,
    Available(String),
    Installing(String),
    CheckFailed,
    InstallFailed(String),
}

#[derive(Debug, Default)]
pub(crate) struct Updates {
    pub state: UpdateState,
    checked_at: Option<Timestamp>,
    told_of: Option<String>,
}

impl Launcher {
    pub(crate) fn update_state_changed(&mut self, state: UpdateState) -> Vec<Effect> {
        if matches!(state, UpdateState::CheckFailed) {
            self.updates.checked_at = None;
        }
        let mut effects = vec![];
        if let UpdateState::Available(version) = &state
            && self.updates.told_of.as_ref() != Some(version)
        {
            self.updates.told_of = Some(version.clone());
            if !(self.visible && self.in_settings()) {
                effects.push(Effect::Remind {
                    title: format!("ilao {version} is available"),
                    message: "To update, run Check for Updates in ilao.".into(),
                });
            }
        }
        self.updates.state = state;
        self.settings_changed();
        effects
    }

    pub(crate) fn update_check_due(&mut self) -> Vec<Effect> {
        let recent = self.updates.checked_at.is_some_and(|at| self.now.since(at) < CHECK_EVERY);
        if recent || !self.settings.checks_for_updates() { vec![] } else { self.check_for_updates() }
    }

    pub(crate) fn check_for_updates(&mut self) -> Vec<Effect> {
        if let UpdateState::NotInstalled | UpdateState::Checking | UpdateState::Installing(_) = self.updates.state {
            return vec![];
        }
        self.updates.checked_at = Some(self.now);
        self.updates.state = UpdateState::Checking;
        self.settings_changed();
        vec![Effect::CheckForUpdates]
    }

    pub(crate) fn install_update(&mut self) -> Vec<Effect> {
        let (UpdateState::Available(version) | UpdateState::InstallFailed(version)) = &self.updates.state else {
            return vec![];
        };
        self.updates.state = UpdateState::Installing(version.clone());
        self.settings_changed();
        vec![Effect::InstallUpdate]
    }
}
