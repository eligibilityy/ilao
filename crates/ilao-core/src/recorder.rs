use std::time::Duration;

use crate::{
    Effect, HotkeyRecording, Input, Key, Launcher, RecordingVerdict, Target, Timer, Toast,
    navigation::root_search_shortcut,
    protocol::FieldValue,
    settings::SettingChange,
    settings_views::{Judged, judged_hotkey},
};

const WARNING_SHOWN_FOR: Duration = Duration::from_millis(2500);

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Owner {
    Launcher,
    Command(String),
}

#[derive(Debug)]
pub(crate) struct Recorder {
    owner: Owner,
    verdict: Option<RecordingVerdict>,
    clash: Option<(String, String)>,
    waits_for: Option<String>,
    warning: Option<String>,
    taken_from: Option<String>,
    id: u32,
}

impl Recorder {
    pub(crate) fn new(owner: Owner, id: u32) -> Self {
        Self { owner, verdict: None, clash: None, waits_for: None, warning: None, taken_from: None, id }
    }

    pub(crate) fn screen(&self, hotkey: Option<String>) -> HotkeyRecording {
        HotkeyRecording { hotkey, verdict: self.verdict.clone() }
    }
}

impl Launcher {
    pub(crate) fn new_recorder(&mut self, owner: Owner) -> Recorder {
        self.next_recorder = self.next_recorder.wrapping_add(1);
        Recorder::new(owner, self.next_recorder)
    }

    fn recorder(&self) -> Option<&Recorder> {
        if let Some(recorder) = self.setup.as_ref().and_then(|s| s.recorder.as_ref()) {
            return Some(recorder);
        }
        if let Some(recorder) = self.action_panel.as_ref().and_then(|p| p.recorder.as_ref()) {
            return Some(recorder);
        }
        self.settings_state().and_then(|s| s.recorder.as_ref())
    }

    fn recorder_mut(&mut self) -> Option<&mut Recorder> {
        if self.setup.as_ref().is_some_and(|s| s.recorder.is_some()) {
            return self.setup.as_mut().and_then(|s| s.recorder.as_mut());
        }
        if self.action_panel.as_ref().is_some_and(|p| p.recorder.is_some()) {
            return self.action_panel.as_mut().and_then(|p| p.recorder.as_mut());
        }
        self.settings_state_mut().and_then(|s| s.recorder.as_mut())
    }

    pub(crate) fn recorder_input(&mut self, input: &Input) -> Option<Vec<Effect>> {
        if let Input::TimerFired(Timer::Recorded(id)) = input {
            if self.recorder().is_some_and(|r| r.id == *id && r.verdict.is_some() && r.waits_for.is_none()) {
                self.close_recorder(true);
            }
            return Some(vec![]);
        }
        let recorder = self.recorder()?;
        if *input == Input::Shortcut(root_search_shortcut()) {
            self.close_recorder(false);
            return None;
        }
        let pressed = match input {
            Input::Hotkey if self.visible || self.setup.is_some() => self.launcher_hotkey().map(String::from),
            Input::CommandHotkeyPressed(hotkey) if self.visible => Some(hotkey.clone()),
            Input::FieldChanged { value: FieldValue::Text(entered), .. } => Some(entered.clone()),
            _ => None,
        };
        if let Some(entered) = pressed {
            return Some(if recorder.waits_for.is_some() { vec![] } else { self.record(&entered) });
        }
        let saved = recorder.verdict.as_ref().is_some_and(|v| matches!(v, RecordingVerdict::Saved { .. }));
        match input {
            Input::Key(Key::Escape) | Input::Clicked(Target::Elsewhere) => {
                self.close_recorder(saved);
                Some(vec![])
            }
            Input::Key(Key::Enter) | Input::Clicked(Target::TakeHotkey) if recorder.clash.is_some() => {
                Some(self.take_hotkey())
            }
            input if input.is_key() => Some(vec![]),
            _ => None,
        }
    }

    fn record(&mut self, entered: &str) -> Vec<Effect> {
        let Some(owner) = self.recorder().map(|r| r.owner.clone()) else { return vec![] };
        if entered.is_empty() {
            return self.remove_recorded(owner);
        }
        let judged = judged_hotkey(&self.settings_snapshot.lock().unwrap(), &owner, entered);
        let recorder = self.recorder_mut().expect("recording");
        (recorder.verdict, recorder.clash, recorder.warning, recorder.taken_from) = (None, None, None, None);
        match judged {
            Judged::Refused(problem) => {
                recorder.verdict = Some(RecordingVerdict::Refused { problem });
                vec![]
            }
            Judged::Clash { hotkey, command, title, plugin } => {
                recorder.verdict = Some(RecordingVerdict::Clash { hotkey: hotkey.clone(), command: title, plugin });
                recorder.clash = Some((hotkey, command));
                vec![]
            }
            Judged::Free(hotkey) => self.save_recorded(owner, hotkey),
            Judged::Risky { hotkey, warning } => {
                recorder.warning = Some(warning);
                self.save_recorded(owner, hotkey)
            }
        }
    }

    fn take_hotkey(&mut self) -> Vec<Effect> {
        let Some(recorder) = self.recorder_mut() else { return vec![] };
        let Some((hotkey, other)) = recorder.clash.take() else { return vec![] };
        let owner = recorder.owner.clone();
        let title = self.command_spec(&other).map_or(other.clone(), |c| c.title);
        self.recorder_mut().expect("recording").taken_from = Some(title);
        let mut settings = self.settings.clone();
        settings.hotkeys.remove(&other);
        if let Owner::Command(command) = &owner {
            settings.hotkeys.insert(command.clone(), hotkey.clone());
        }
        let mut effects = self.save_changed_settings(settings);
        effects.extend(self.show_command_hotkeys());
        if owner == Owner::Launcher {
            effects.extend(self.save_recorded(owner, hotkey));
            return effects;
        }
        if let Some(recorder) = self.recorder_mut() {
            recorder.waits_for = Some(hotkey.clone());
        }
        effects.extend(self.recorder_heard(&hotkey, true).unwrap_or_default());
        effects
    }

    fn save_recorded(&mut self, owner: Owner, hotkey: String) -> Vec<Effect> {
        let mut effects = match &owner {
            Owner::Launcher => self.change_setting(SettingChange::Hotkey(hotkey.clone())),
            Owner::Command(command) => self.change_setting(SettingChange::CommandHotkey {
                command: command.clone(),
                hotkey: Some(hotkey.clone()),
            }),
        };
        let waits = match &owner {
            Owner::Launcher => self.asks_for_hotkey(&hotkey),
            Owner::Command(_) => self.asks_for_command_hotkey(&hotkey),
        };
        if let Some(recorder) = self.recorder_mut() {
            recorder.waits_for = Some(hotkey.clone());
        }
        if !waits {
            effects.extend(self.recorder_heard(&hotkey, true).unwrap_or_default());
        }
        effects
    }

    fn remove_recorded(&mut self, owner: Owner) -> Vec<Effect> {
        match owner {
            Owner::Launcher => {
                let problem = "ilao needs a Hotkey to open. Press a new one to replace it".to_string();
                if let Some(recorder) = self.recorder_mut() {
                    recorder.verdict = Some(RecordingVerdict::Refused { problem });
                }
                vec![]
            }
            Owner::Command(command) => {
                let had = self.settings.hotkeys.contains_key(&command);
                let mut effects =
                    self.change_setting(SettingChange::CommandHotkey { command: command.clone(), hotkey: None });
                effects.extend(self.show_command_hotkeys());
                self.close_recorder(true);
                let title = self.command_spec(&command).map_or(command, |c| c.title);
                self.toast = had.then(|| Toast::done("Hotkey removed", &title));
                effects
            }
        }
    }

    pub(crate) fn recorder_heard(&mut self, hotkey: &str, granted: bool) -> Option<Vec<Effect>> {
        let recorder = self.recorder_mut().filter(|r| r.waits_for.as_deref() == Some(hotkey))?;
        recorder.waits_for = None;
        if !granted {
            let problem = format!("Another app uses {hotkey}. Try another Hotkey");
            recorder.verdict = Some(RecordingVerdict::Refused { problem });
            return Some(vec![]);
        }
        let warning = recorder.warning.take();
        let taken_from = recorder.taken_from.take();
        if warning.is_none() && taken_from.is_none() {
            self.close_recorder(true);
            return Some(vec![]);
        }
        recorder.verdict = Some(RecordingVerdict::Saved { hotkey: hotkey.into(), warning, taken_from });
        Some(vec![Effect::StartTimer { timer: Timer::Recorded(recorder.id), after: WARNING_SHOWN_FOR }])
    }

    fn close_recorder(&mut self, saved: bool) {
        if let Some(setup) = self.setup.as_mut().filter(|s| s.recorder.is_some()) {
            setup.recorder = None;
            if saved {
                setup.hotkey_recorded();
            }
            return;
        }
        if self.action_panel.as_ref().is_some_and(|p| p.recorder.is_some()) {
            if saved {
                let title = self.action_panel.take().map(|p| p.title().to_string()).unwrap_or_default();
                self.toast = Some(Toast::done("Hotkey set", &title));
            } else if let Some(panel) = self.action_panel.as_mut() {
                panel.recorder = None;
            }
            return;
        }
        if let Some(state) = self.settings_state_mut() {
            state.recorder = None;
            state.stop_editing();
        }
    }
}
