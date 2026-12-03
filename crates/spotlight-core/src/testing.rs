//! A test harness that drives the launcher the way a person would and records the
//! Effects it asks the Shell for. Enabled with the `testing` feature.

use std::time::Duration;

use crate::{
    Appearance, Effect, Frecency, Input, Key, Launcher, ScreenModel, Shortcut, Target, Timer, Timestamp,
    protocol::{Plugin, QueryId, ResultSpec},
};

/// When pretend time starts: 1 January 2026.
const START: Timestamp = Timestamp(1_767_225_600_000);

pub struct Harness {
    launcher: Launcher,
    effects: Vec<Effect>,
    /// Pretend time since the harness started (at [`START`]).
    now: Duration,
    /// Timers the launcher asked for that haven't run out, with when they do.
    timers: Vec<(Duration, Timer)>,
}

impl Harness {
    pub fn new(plugins: Vec<Box<dyn Plugin>>) -> Self {
        Self::started_with(plugins, Frecency::default(), Duration::ZERO)
    }

    fn started_with(plugins: Vec<Box<dyn Plugin>>, frecency: Frecency, now: Duration) -> Self {
        Self { launcher: Launcher::new(plugins, frecency), effects: vec![], now, timers: vec![] }
    }

    /// Quit and start again with these Plugins, given back whatever the launcher last
    /// asked the Shell to save. Pretend time carries on.
    pub fn restart(self, plugins: Vec<Box<dyn Plugin>>) -> Self {
        let saved = self.effects.iter().rev().find_map(|e| match e {
            Effect::SaveFrecency(frecency) => Some(frecency.clone()),
            _ => None,
        });
        Self::started_with(plugins, saved.unwrap_or_default(), self.now)
    }

    /// Let pretend time pass, firing every timer that runs out meanwhile, in order.
    pub fn advance(&mut self, by: Duration) {
        let until = self.now + by;
        while let Some(next) = self.next_timer_due_by(until) {
            let (at, timer) = self.timers.remove(next);
            self.now = at;
            self.send(Input::TimerFired(timer));
        }
        self.now = until;
    }

    /// Index of the earliest timer that runs out by `until`.
    fn next_timer_due_by(&self, until: Duration) -> Option<usize> {
        let due = self.timers.iter().enumerate().filter(|(_, (at, _))| *at <= until);
        due.min_by_key(|(_, (at, _))| *at).map(|(i, _)| i)
    }

    /// A Plugin that said it would answer `query` later answers it now.
    pub fn deliver(&mut self, plugin: &str, query: QueryId, results: Vec<ResultSpec>) {
        self.send(Input::RootSearchResults { plugin: plugin.into(), query, results });
    }

    pub fn hotkey(&mut self) {
        self.send(Input::Hotkey);
    }

    /// Type after whatever is already in the search box, or in the Action Panel's
    /// search box when it's open (it has focus then).
    pub fn type_text(&mut self, text: &str) {
        let screen = self.screen();
        match screen.action_panel {
            Some(panel) => self.send(Input::ActionFilterChanged(format!("{}{text}", panel.filter))),
            None => self.send(Input::QueryChanged(format!("{}{text}", screen.root_search().query))),
        }
    }

    /// Click the main search box and type after what's there, even while the Action
    /// Panel is open.
    pub fn type_in_search_box(&mut self, text: &str) {
        let query = format!("{}{text}", self.screen().root_search().query);
        self.send(Input::QueryChanged(query));
    }

    /// Select everything in the search box and type `text` over it.
    pub fn type_over(&mut self, text: &str) {
        self.send(Input::QueryChanged(text.into()));
    }

    pub fn press(&mut self, key: Key) {
        self.send(Input::Key(key));
    }

    /// Press a key with Ctrl or Alt, such as Ctrl+Enter.
    pub fn press_shortcut(&mut self, shortcut: Shortcut) {
        self.send(Input::Shortcut(shortcut));
    }

    /// Move the mouse onto `target`.
    pub fn point_at(&mut self, target: Target) {
        self.send(Input::PointedAt(target));
    }

    pub fn click(&mut self, target: Target) {
        self.send(Input::Clicked(target));
    }

    pub fn right_click(&mut self, target: Target) {
        self.send(Input::RightClicked(target));
    }

    /// Click or switch to another app.
    pub fn lose_focus(&mut self) {
        self.send(Input::FocusLost);
    }

    /// Start Spotlight again while it is already running.
    pub fn launch_again(&mut self) {
        self.send(Input::LaunchedAgain);
    }

    /// The Shell couldn't register `hotkey` at startup (another app has it).
    pub fn hotkey_unavailable(&mut self, hotkey: &str) {
        self.send(Input::HotkeyUnavailable(hotkey.into()));
    }

    /// Left-click Spotlight's icon in the notification area.
    pub fn click_tray_icon(&mut self) {
        self.send(Input::TrayClicked);
    }

    /// Windows' app mode is now light or dark (as the Shell reports at startup, too).
    pub fn windows_appearance(&mut self, appearance: Appearance) {
        self.send(Input::WindowsAppearance(appearance));
    }

    /// The themes folder now holds these files (name and contents), and only these.
    pub fn themes_folder(&mut self, files: &[(&str, &str)]) {
        let files = files.iter().map(|(name, text)| (name.to_string(), text.to_string())).collect();
        self.send(Input::ThemesFolder(files));
    }

    pub fn quit_from_tray(&mut self) {
        self.send(Input::TrayQuit);
    }

    /// Titles of the Results in the current Root Search, in order.
    pub fn titles(&self) -> Vec<String> {
        self.screen().root_search().results.iter().map(|r| r.title.clone()).collect()
    }

    pub fn screen(&self) -> ScreenModel {
        self.launcher.screen()
    }

    /// Every Effect the launcher has asked for so far, oldest first.
    pub fn effects(&self) -> &[Effect] {
        &self.effects
    }

    fn send(&mut self, input: Input) {
        let effects = self.launcher.handle(input, START.plus(self.now));
        for effect in &effects {
            if let Effect::StartTimer { timer, after } = effect {
                self.timers.push((self.now + *after, *timer));
            }
        }
        self.effects.extend(effects);
    }
}
