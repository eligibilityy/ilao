use serde::Serialize;

use crate::{
    Appearance, Effect, Input, Key, Launcher, RootResult, Source, StartAtLogin, Target, actions::action_panel_shortcut,
    dropdown::dropdown_shortcut, navigation::root_search_shortcut, protocol::FieldValue, settings::SettingChange,
    settings_views::checked_hotkey, theme::Colors,
};

#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SetupStep {
    Welcome,
    Hotkey,
    Preferences,
    Find,
    Open,
    Actions,
    Done,
}

const STEPS: [SetupStep; 7] = [
    SetupStep::Welcome,
    SetupStep::Hotkey,
    SetupStep::Preferences,
    SetupStep::Find,
    SetupStep::Open,
    SetupStep::Actions,
    SetupStep::Done,
];

/// The setup shown at the first start. Until `find` it covers the launcher. From then on the user practises on the
/// launcher itself, where nothing is opened.
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupScreen {
    pub step: SetupStep,
    pub at: usize,
    pub steps: usize,
    /// The hotkey Windows gave ilao. None when another app has it.
    pub hotkey: Option<String>,
    pub wanted_hotkey: String,
    /// How many times the user pressed the hotkey to try it.
    pub presses: u32,
    pub recording: bool,
    pub error: Option<String>,
    pub themes: Vec<SetupTheme>,
    /// Whether ilao will start when the user signs in. None in a development build.
    pub start_at_login: Option<bool>,
    /// The title of the Result the user practises on.
    pub result: Option<String>,
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SetupTheme {
    pub title: String,
    pub chosen: bool,
    pub preview: Vec<Colors>,
}

#[derive(Debug)]
pub(crate) struct Setup {
    at: usize,
    presses: u32,
    recording: bool,
    error: Option<String>,
    start_at_login: bool,
    result: Option<String>,
}

const HOTKEY: &str = "hotkey";
const THEMES: [(&str, Option<&str>); 3] = [("Follow Windows", None), ("Light", Some("light")), ("Dark", Some("dark"))];
const ENOUGH_TYPED: usize = 2;

impl Setup {
    fn step(&self) -> SetupStep {
        STEPS[self.at]
    }
}

impl Launcher {
    pub(crate) fn set_up(&mut self) -> Vec<Effect> {
        let start_at_login = true;
        self.setup = Some(Setup { at: 0, presses: 0, recording: false, error: None, start_at_login, result: None });
        self.action_panel = None;
        self.leave_command_views();
        let mut effects = self.set_query(String::new());
        if !self.visible {
            effects.extend(self.show());
        }
        effects
    }

    fn finish_setup(&mut self) -> Vec<Effect> {
        self.setup = None;
        self.action_panel = None;
        self.leave_command_views();
        let mut effects = self.set_query(String::new());
        effects.push(Effect::SetupFinished);
        effects
    }

    pub(crate) fn setup_screen(&self) -> Option<SetupScreen> {
        let setup = self.setup.as_ref()?;
        let chosen = self.settings.theme.as_deref().map(str::to_lowercase);
        let colors = |appearance| self.windows_theme(appearance).0.colors;
        let themes = THEMES.map(|(title, file)| SetupTheme {
            title: title.into(),
            chosen: chosen.as_deref() == file,
            preview: match file {
                None => vec![colors(Appearance::Light), colors(Appearance::Dark)],
                Some("light") => vec![colors(Appearance::Light)],
                Some(_) => vec![colors(Appearance::Dark)],
            },
        });
        Some(SetupScreen {
            step: setup.step(),
            at: setup.at,
            steps: STEPS.len(),
            hotkey: self.launcher_hotkey().map(String::from),
            wanted_hotkey: self.settings.hotkey(),
            presses: setup.presses,
            recording: setup.recording,
            error: setup.error.clone(),
            themes: themes.into(),
            start_at_login: (self.start_at_login != StartAtLogin::NotInstalled).then_some(setup.start_at_login),
            result: setup.result.clone(),
        })
    }

    pub(crate) fn setup_input(&mut self, input: &Input) -> Option<Vec<Effect>> {
        let escape = Input::Key(Key::Escape);
        let input = if *input == Input::Shortcut(root_search_shortcut()) { &escape } else { input };
        let setup = self.setup.as_mut()?;
        match input {
            Input::FocusLost | Input::CommandHotkeyPressed(_) => return Some(vec![]),
            Input::TraySettings => {
                let mut effects = self.finish_setup();
                effects.extend(self.open_settings());
                return Some(effects);
            }
            Input::Hotkey if setup.recording => {
                setup.recording = false;
                return Some(vec![]);
            }
            Input::Hotkey if self.visible => {
                if setup.step() == SetupStep::Hotkey {
                    setup.presses += 1;
                }
                return Some(vec![Effect::Show]);
            }
            _ => {}
        }
        match setup.step() {
            SetupStep::Welcome | SetupStep::Hotkey | SetupStep::Preferences => self.setup_page_input(input),
            _ => self.practice_input(input),
        }
    }

    fn setup_page_input(&mut self, input: &Input) -> Option<Vec<Effect>> {
        let setup = self.setup.as_mut()?;
        let step = setup.step();
        Some(match input {
            Input::FieldChanged { field, value: FieldValue::Text(hotkey) } if setup.recording && field == HOTKEY => {
                self.record_setup_hotkey(hotkey)
            }
            Input::Key(Key::Escape) if setup.recording => {
                (setup.recording, setup.error) = (false, None);
                vec![]
            }
            Input::Key(_) if setup.recording => vec![],
            Input::Key(Key::Escape) if setup.at == 0 => self.finish_setup(),
            Input::Key(Key::Escape) => {
                setup.at -= 1;
                vec![]
            }
            Input::Key(Key::Enter) => {
                setup.at += 1;
                let on = setup.start_at_login;
                if step == SetupStep::Preferences { self.keep_start_at_login(on) } else { vec![] }
            }
            Input::Key(Key::Tab) if step == SetupStep::Hotkey => {
                setup.recording = true;
                vec![]
            }
            Input::Key(Key::Space) if step == SetupStep::Preferences => {
                setup.start_at_login = !setup.start_at_login;
                vec![]
            }
            Input::Key(key @ (Key::Left | Key::Right)) if step == SetupStep::Preferences => {
                let now = self.settings.theme.as_deref();
                let at = THEMES.iter().position(|(_, file)| *file == now).unwrap_or(0);
                self.choose_setup_theme(if *key == Key::Left { at.saturating_sub(1) } else { at + 1 })
            }
            Input::Clicked(Target::Result(at)) if step == SetupStep::Preferences => self.choose_setup_theme(*at),
            input if input.is_typing() || matches!(input, Input::FieldChanged { .. }) => vec![],
            input if input.is_key() || input.is_click() => vec![],
            _ => return None,
        })
    }

    fn record_setup_hotkey(&mut self, entered: &str) -> Vec<Effect> {
        if entered.is_empty() {
            return vec![];
        }
        let checked = checked_hotkey(&self.settings_snapshot.lock().unwrap(), None, entered);
        let Some(setup) = self.setup.as_mut() else { return vec![] };
        match checked {
            Ok(hotkey) => {
                (setup.recording, setup.presses, setup.error) = (false, 0, None);
                self.change_setting(SettingChange::Hotkey(hotkey))
            }
            Err(problem) => {
                setup.error = Some(problem);
                vec![]
            }
        }
    }

    fn choose_setup_theme(&mut self, at: usize) -> Vec<Effect> {
        let Some((_, file)) = THEMES.get(at) else { return vec![] };
        if self.settings.theme.as_deref() == *file {
            return vec![];
        }
        self.change_setting(SettingChange::Theme(file.map(String::from)))
    }

    fn keep_start_at_login(&mut self, on: bool) -> Vec<Effect> {
        let now = self.start_at_login;
        if now == StartAtLogin::NotInstalled || (now == StartAtLogin::On) == on {
            return vec![];
        }
        self.change_setting(SettingChange::StartAtLogin(on))
    }

    fn practice_input(&mut self, input: &Input) -> Option<Vec<Effect>> {
        let panel_open = self.action_panel.is_some();
        let dropdown_open = self.dropdown_open();
        let in_view = self.in_command_view();
        let setup = self.setup.as_mut()?;
        let step = setup.step();
        let may_open_panel = matches!(step, SetupStep::Actions | SetupStep::Done);
        Some(match input {
            Input::Key(_) if dropdown_open => return None,
            Input::Shortcut(shortcut) if *shortcut == dropdown_shortcut() => return None,
            Input::Key(Key::Enter) | Input::DoubleClicked(_) | Input::Clicked(Target::PrimaryAction) => match step {
                SetupStep::Open => {
                    setup.at += 1;
                    vec![]
                }
                SetupStep::Done => self.finish_setup(),
                _ => vec![],
            },
            Input::Key(Key::Escape) if panel_open || in_view => return None,
            Input::Key(Key::Escape) => self.finish_setup(),
            Input::Shortcut(shortcut) if *shortcut == action_panel_shortcut() && may_open_panel => return None,
            Input::Clicked(Target::ActionsButton) | Input::RightClicked(_) if may_open_panel => return None,
            Input::Shortcut(_) | Input::Clicked(Target::ActionsButton) | Input::RightClicked(_) => vec![],
            _ => return None,
        })
    }

    pub(crate) fn follow_practice(&mut self) {
        let Some(step) = self.setup.as_ref().map(Setup::step) else { return };
        let practises_on = |r: &&RootResult| !matches!(r.source, Source::Fallback { .. }) && !r.actions.is_empty();
        let found = self.results.get(self.selected).filter(practises_on).map(|r| r.row.title.clone());
        let enough = self.query.trim().chars().count() >= ENOUGH_TYPED && !self.in_command_view();
        let panel_open = self.action_panel.is_some();
        let Some(setup) = self.setup.as_mut() else { return };
        let (next, result) = match step {
            SetupStep::Find | SetupStep::Open => match found.filter(|_| enough) {
                Some(title) => (SetupStep::Open, Some(title)),
                None => (SetupStep::Find, None),
            },
            SetupStep::Actions if panel_open => (SetupStep::Done, found.or(setup.result.take())),
            _ => return,
        };
        setup.result = result;
        setup.at = STEPS.iter().position(|s| *s == next).expect("one of the steps");
    }
}
