use std::{sync::mpsc::Receiver, time::Duration};

use crate::{
    Appearance, Color, Copied, CopiedFrom, Effect, Frecency, Input, Key, Launcher, Password, Passwords, Reload,
    ScreenModel, Settings, Shortcut, Target, Timer, Timestamp,
    protocol::{FieldValue, Manifest, Plugin, QueryId, Request, ResultSpec, RunId},
};

pub const START: Timestamp = Timestamp(1_767_225_600_000);

const QUIET: Duration = Duration::from_millis(150);
const QUIET_WHILE_AWAITING: Duration = Duration::from_secs(2);

pub struct Harness {
    launcher: Launcher,
    effects: Vec<Effect>,
    now: Duration,
    timers: Vec<(Duration, Timer)>,
    inbox: Option<Receiver<Input>>,
}

impl Harness {
    pub fn new(plugins: Vec<Box<dyn Plugin>>) -> Self {
        Self::started_with(plugins, Frecency::default(), Duration::ZERO)
    }

    pub fn with_installed(plugins: Vec<Box<dyn Plugin>>, installed: Vec<Box<dyn Plugin>>) -> Self {
        let launcher = Launcher::with_installed(plugins, installed, Frecency::default());
        Self { launcher, ..Self::new(vec![]) }
    }

    pub fn approve_installed(&mut self) {
        let mut settings = self.launcher.settings.clone();
        for waiting in self.launcher.waiting_plugins() {
            settings.approved.insert(waiting.manifest.id, waiting.manifest.permissions.into_iter().collect());
        }
        self.settings_file(&settings.to_file());
        self.effects.clear();
    }

    pub fn may_run(&self, manifest: &Manifest) -> bool {
        self.launcher.may_run(manifest)
    }

    pub fn reload_approved(&mut self, plugin: Box<dyn Plugin>) {
        let Manifest { id, permissions, .. } = plugin.manifest();
        self.launcher.settings.approved.insert(id, permissions.into_iter().collect());
        self.reload(Reload::Loaded(plugin));
    }

    fn started_with(plugins: Vec<Box<dyn Plugin>>, frecency: Frecency, now: Duration) -> Self {
        Self { launcher: Launcher::new(plugins, frecency), effects: vec![], now, timers: vec![], inbox: None }
    }

    pub fn receiving_from(self, inbox: Receiver<Input>) -> Self {
        Self { inbox: Some(inbox), ..self }
    }

    pub fn wait_for_answer(&mut self) {
        self.take_in_until(|launcher, input| match input {
            Input::RootSearchResults { query, .. } | Input::RootSearchFailed { query, .. } => {
                launcher.awaits_root_search(*query)
            }
            _ => true,
        });
    }

    pub fn wait_for_every_answer(&mut self) {
        while self.launcher.pending.is_some() {
            self.take_in_until(|_, _| true);
        }
    }

    pub fn wait_for_run_answer(&mut self) {
        self.take_in_until(|_, input| {
            !matches!(input, Input::RootSearchResults { .. } | Input::RootSearchFailed { .. })
        });
    }

    pub fn settle(&mut self) {
        loop {
            let quiet = if self.launcher.awaits_a_plugin() { QUIET_WHILE_AWAITING } else { QUIET };
            let inbox = self.inbox.as_ref().expect("a Harness receiving from Plugins");
            let Ok(input) = inbox.recv_timeout(quiet) else { return };
            self.send(input);
        }
    }

    fn take_in_until(&mut self, awaited: impl Fn(&Launcher, &Input) -> bool) {
        loop {
            let inbox = self.inbox.as_ref().expect("a Harness receiving from Plugins");
            let input = inbox.recv_timeout(Duration::from_secs(5)).expect("a Plugin answered within 5 seconds");
            let done = awaited(&self.launcher, &input);
            self.send(input);
            if done {
                return;
            }
        }
    }

    pub fn restart(self, plugins: Vec<Box<dyn Plugin>>) -> Self {
        let saved = self.effects.iter().rev().find_map(|e| match e {
            Effect::SaveFrecency(frecency) => Some(frecency.clone()),
            _ => None,
        });
        Self::started_with(plugins, saved.unwrap_or_default(), self.now)
    }

    pub fn advance(&mut self, by: Duration) {
        let until = self.now + by;
        while let Some(next) = self.next_timer_due_by(until) {
            let (at, timer) = self.timers.remove(next);
            self.now = at;
            self.send(Input::TimerFired(timer));
        }
        self.now = until;
    }

    fn next_timer_due_by(&self, until: Duration) -> Option<usize> {
        let due = self.timers.iter().enumerate().filter(|(_, (at, _))| *at <= until);
        due.min_by_key(|(_, (at, _))| *at).map(|(i, _)| i)
    }

    pub fn deliver(&mut self, plugin: &str, query: QueryId, results: Vec<ResultSpec>) {
        self.send(Input::RootSearchResults { plugin: plugin.into(), query, results });
    }

    pub fn answer(&mut self, plugin: &str, run: RunId, requests: Vec<Request>) {
        self.send(Input::Answered { plugin: plugin.into(), run, requests });
    }

    pub fn copied(&mut self, copied: Copied) {
        self.send(Input::ClipboardChanged { copied, from: None, excluded: false });
    }

    pub fn copied_excluded(&mut self, copied: Copied) {
        self.send(Input::ClipboardChanged { copied, from: None, excluded: true });
    }

    pub fn copied_from(&mut self, app: &str, copied: Copied) {
        let from = CopiedFrom { app: app.into(), exe: format!(r"C:\Apps\{app}.exe") };
        self.send(Input::ClipboardChanged { copied, from: Some(from), excluded: false });
    }

    pub fn reading(&self) -> Option<u32> {
        self.effects.iter().rev().find_map(|e| match e {
            Effect::ReadSelectedText { id } => Some(*id),
            _ => None,
        })
    }

    pub fn selected_text(&mut self, text: Option<&str>) {
        let id = self.reading().expect("the launcher asked for the Selected Text");
        self.selected_text_read(id, text);
    }

    pub fn selected_text_read(&mut self, id: u32, text: Option<&str>) {
        self.send(Input::SelectedTextRead { id, text: text.map(String::from) });
    }

    pub fn color_picked(&mut self, color: Option<Color>) {
        self.send(Input::ColorPicked(color));
    }

    pub fn hotkey(&mut self) {
        self.send(Input::Hotkey);
    }

    pub fn type_text(&mut self, text: &str) {
        let screen = self.screen();
        let in_view = screen.list().dropdown.as_ref().and_then(|d| d.list.as_ref());
        let in_form = screen.list().form.as_ref().and_then(|f| f.choosing.as_ref());
        if let Some(list) = in_view.or(in_form) {
            return self.send(Input::DropdownFilterChanged(format!("{}{text}", list.filter)));
        }
        match screen.action_panel {
            Some(panel) => self.send(Input::ActionFilterChanged(format!("{}{text}", panel.filter))),
            None => self.send(Input::QueryChanged(format!("{}{text}", screen.list().query))),
        }
    }

    pub fn type_in_search_box(&mut self, text: &str) {
        let query = format!("{}{text}", self.screen().root_search().query);
        self.send(Input::QueryChanged(query));
    }

    pub fn type_over(&mut self, text: &str) {
        self.send(Input::QueryChanged(text.into()));
    }

    pub fn fill(&mut self, field: &str, value: FieldValue) {
        self.send(Input::FieldChanged { field: field.into(), value });
    }

    pub fn choose_files(&mut self, field: &str, paths: &[&str]) {
        let paths = paths.iter().map(|p| p.to_string()).collect();
        self.send(Input::FilesChosen { field: field.into(), paths });
    }

    pub fn press(&mut self, key: Key) {
        self.send(Input::Key(key));
    }

    pub fn hold(&mut self, key: Key) {
        self.send(Input::KeyRepeated(key));
    }

    pub fn page_down(&mut self, rows: usize) {
        self.send(Input::Page { down: true, rows });
    }

    pub fn page_up(&mut self, rows: usize) {
        self.send(Input::Page { down: false, rows });
    }

    pub fn press_shortcut(&mut self, shortcut: Shortcut) {
        self.send(Input::Shortcut(shortcut));
    }

    pub fn click(&mut self, target: Target) {
        self.send(Input::Clicked(target));
    }

    pub fn double_click(&mut self, target: Target) {
        self.send(Input::DoubleClicked(target));
    }

    pub fn right_click(&mut self, target: Target) {
        self.send(Input::RightClicked(target));
    }

    pub fn click_link(&mut self, address: &str) {
        self.send(Input::LinkClicked(address.into()));
    }

    pub fn open_failed(&mut self, target: &str) {
        self.send(Input::OpenFailed { target: target.into() });
    }

    pub fn lose_focus(&mut self) {
        self.send(Input::FocusLost);
    }

    pub fn launch_again(&mut self) {
        self.send(Input::LaunchedAgain);
    }

    pub fn hotkey_unavailable(&mut self, hotkey: &str) {
        self.send(Input::HotkeyUnavailable(hotkey.into()));
    }

    pub fn click_tray_icon(&mut self) {
        self.send(Input::TrayClicked);
    }

    pub fn windows_appearance(&mut self, appearance: Appearance) {
        self.send(Input::WindowsAppearance(appearance));
    }

    pub fn themes_folder(&mut self, files: &[(&str, &str)]) {
        let files = files.iter().map(|(name, text)| (name.to_string(), text.to_string())).collect();
        self.send(Input::ThemesFolder(files));
    }

    pub fn settings_file(&mut self, text: &str) {
        self.send(Input::SettingsFile(Some(text.into())));
    }

    pub fn passwords(&mut self, saved: &[(&str, &str, &str)]) {
        let mut passwords = Passwords::new();
        for (plugin, setting, password) in saved {
            passwords.entry(plugin.to_string()).or_default().insert(setting.to_string(), Password::new(*password));
        }
        self.send(Input::Passwords(passwords));
    }

    pub fn no_settings_file(&mut self) {
        self.send(Input::SettingsFile(None));
    }

    pub fn settings_unreadable(&mut self, problem: &str) {
        self.send(Input::SettingsUnreadable(problem.into()));
    }

    pub fn hotkey_registered(&mut self, hotkey: &str) {
        self.send(Input::HotkeyRegistered(hotkey.into()));
    }

    pub fn command_hotkey_registered(&mut self, hotkey: &str) {
        self.send(Input::CommandHotkeyRegistered(hotkey.into()));
    }

    pub fn command_hotkey_unavailable(&mut self, hotkey: &str) {
        self.send(Input::CommandHotkeyUnavailable(hotkey.into()));
    }

    pub fn press_command_hotkey(&mut self, hotkey: &str) {
        self.send(Input::CommandHotkeyPressed(hotkey.into()));
    }

    pub fn start_at_login(&mut self, state: crate::StartAtLogin) {
        self.send(Input::StartAtLogin(state));
    }

    pub fn update_state(&mut self, state: crate::UpdateState) {
        self.send(Input::UpdateState(state));
    }

    pub fn update_check_due(&mut self) {
        self.send(Input::UpdateCheckDue);
    }

    pub fn store_files(&mut self, installed: Option<&str>, catalogue: Option<&str>) {
        self.send(Input::StoreFiles { installed: installed.map(String::from), catalogue: catalogue.map(String::from) });
    }

    pub fn catalogue_fetched(&mut self, text: Option<&str>) {
        self.send(Input::CatalogueFetched(text.map(String::from)));
    }

    /// As if this Catalogue had arrived with a genuine signature.
    pub fn unsigned_catalogue(&mut self, text: &str) {
        let effects = self.launcher.unsigned_catalogue(text);
        self.record(effects);
    }

    pub fn theme_not_saved(&mut self, file: &str, on_disk: Option<&str>) {
        self.send(Input::ThemeNotSaved { file: file.into(), on_disk: on_disk.map(String::from) });
    }

    pub fn plugin_downloaded(&mut self, id: &str, arrived: bool) {
        self.send(Input::PluginDownloaded { id: id.into(), arrived });
    }

    pub fn plugin_not_placed(&mut self, id: &str, why: crate::NotPlaced) {
        self.send(Input::PluginNotPlaced { id: id.into(), why });
    }

    pub fn not_deleted(&mut self, path: &str) {
        self.send(Input::NotDeleted { path: path.into() });
    }

    pub fn store_icon(&mut self, sha256: &str, path: &str) {
        self.send(Input::StoreIcons([(sha256.to_string(), path.to_string())].into()));
    }

    pub fn open_settings_from_tray(&mut self) {
        self.send(Input::TraySettings);
    }

    pub fn first_start(&mut self) {
        self.send(Input::FirstStart);
    }

    pub fn saved_settings(&self) -> Option<Settings> {
        self.effects.iter().rev().find_map(|e| match e {
            Effect::SaveSettings { text } => Some(Settings::parse(text).expect("saved settings read back")),
            _ => None,
        })
    }

    pub fn quit_from_tray(&mut self) {
        self.send(Input::TrayQuit);
    }

    pub fn titles(&self) -> Vec<String> {
        self.screen().list().results.iter().map(|r| r.title.clone()).collect()
    }

    pub fn recent(&self) -> Vec<String> {
        let list = self.screen().root_search().clone();
        let Some(at) = list.sections.iter().position(|s| s.title == "Recent") else { return vec![] };
        let end = list.sections.get(at + 1).map_or(list.results.len(), |s| s.start);
        list.results[list.sections[at].start..end].iter().map(|r| r.title.clone()).collect()
    }

    pub fn screen(&self) -> ScreenModel {
        self.launcher.screen()
    }

    pub fn effects(&self) -> &[Effect] {
        &self.effects
    }

    pub fn reload(&mut self, reload: Reload) {
        let effects = self.launcher.reload(reload, START.plus(self.now));
        self.record(effects);
    }

    fn send(&mut self, input: Input) {
        let effects = self.launcher.handle(input, START.plus(self.now));
        self.record(effects);
    }

    fn record(&mut self, effects: Vec<Effect>) {
        for effect in effects {
            match effect {
                Effect::StartTimer { timer, after } => self.timers.push((self.now + after, timer)),
                effect => self.effects.push(effect),
            }
        }
    }
}
