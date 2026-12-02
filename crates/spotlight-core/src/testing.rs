//! A test harness that drives the launcher the way a person would and records the
//! Effects it asks the Shell for. Enabled with the `testing` feature.

use std::time::Duration;

use crate::{
    Effect, Input, Key, Launcher, ScreenModel, Timer,
    protocol::{Plugin, QueryId, ResultSpec},
};

pub struct Harness {
    launcher: Launcher,
    effects: Vec<Effect>,
    /// Pretend time since the harness started.
    now: Duration,
    /// Timers the launcher asked for that haven't run out, with when they do.
    timers: Vec<(Duration, Timer)>,
}

impl Harness {
    pub fn new(plugins: Vec<Box<dyn Plugin>>) -> Self {
        Self { launcher: Launcher::new(plugins), effects: vec![], now: Duration::ZERO, timers: vec![] }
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

    /// Type into the search box, after whatever is already there.
    pub fn type_text(&mut self, text: &str) {
        let query = format!("{}{text}", self.screen().root_search().query);
        self.send(Input::QueryChanged(query));
    }

    pub fn press(&mut self, key: Key) {
        self.send(Input::Key(key));
    }

    /// Click or switch to another app.
    pub fn lose_focus(&mut self) {
        self.send(Input::FocusLost);
    }

    /// Start Spotlight again while it is already running.
    pub fn launch_again(&mut self) {
        self.send(Input::LaunchedAgain);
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
        let effects = self.launcher.handle(input);
        for effect in &effects {
            if let Effect::StartTimer { timer, after } = effect {
                self.timers.push((self.now + *after, *timer));
            }
        }
        self.effects.extend(effects);
    }
}
