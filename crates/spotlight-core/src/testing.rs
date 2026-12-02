//! A test harness that drives the launcher the way a person would and records the
//! Effects it asks the Shell for. Enabled with the `testing` feature.

use crate::{Effect, Input, Key, Launcher, ScreenModel, protocol::Plugin};

pub struct Harness {
    launcher: Launcher,
    effects: Vec<Effect>,
}

impl Harness {
    pub fn new(plugins: Vec<Box<dyn Plugin>>) -> Self {
        Self { launcher: Launcher::new(plugins), effects: vec![] }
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
        self.effects.extend(effects);
    }
}
