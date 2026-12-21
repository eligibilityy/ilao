use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    Appearance, Effect, Launcher, Password, Toast,
    protocol::{CommandSpec, Manifest, Permission, SettingKind, SettingSpec, SettingValue, SettingValues},
    settings_views::{self, SettingsSnapshot, ThemeChoice},
    theme,
};

pub const SCHEMA: &str = include_str!("../settings/settings.schema.json");
pub const SCHEMA_FILE_NAME: &str = "settings.schema.json";

pub const DEFAULT_HOTKEY: &str = "Alt+Space";

const MOST_UNREAD_SAVES: usize = 16;

/// The settings file: everything the user can change in Settings.
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Settings {
    #[serde(rename = "$schema", default, skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,
    /// The hotkey that shows and hides the launcher, such as "Alt+Space" or "Ctrl+Shift+K".
    /// Left out, it is Alt+Space.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hotkey: Option<String>,
    /// A Theme in the themes folder: its file name without ".json". Left out, the launcher
    /// follows Windows' light or dark mode.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    /// The Theme used while following Windows in light mode: its file name without ".json". Left out,
    /// it is ilao's own Light.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub light_theme: Option<String>,
    /// The Theme used while following Windows in dark mode: its file name without ".json". Left out,
    /// it is ilao's own Dark.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dark_theme: Option<String>,
    /// Whether ilao looks for a new version of itself once a day. Left out, it does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check_for_updates: Option<bool>,
    /// Whether Plugins and Themes from the Store are kept up to date. Left out, they are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub update_from_store: Option<bool>,
    /// Plugins and Commands turned off: a Plugin's id, or "<plugin id>/<command id>".
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub disabled: BTreeSet<String>,
    /// Keywords used in place of a Command's own, by "<plugin id>/<command id>". An empty
    /// Keyword takes the Command's away.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub keywords: BTreeMap<String, String>,
    /// Hotkeys that run a Command from anywhere in Windows, by "<plugin id>/<command id>".
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub hotkeys: BTreeMap<String, String>,
    /// The Permissions approved for each installed Plugin, by the Plugin's id. A Plugin that wants
    /// one that isn't listed doesn't run until the user approves it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub approved: BTreeMap<String, BTreeSet<Permission>>,
    /// Installed Plugins the user kept off, by the Plugin's id, with the Permissions each wanted then.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub kept_off: BTreeMap<String, BTreeSet<Permission>>,
    /// Each Plugin's own settings, by the Plugin's id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub plugins: BTreeMap<String, SettingValues>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SettingChange {
    Hotkey(String),
    Theme(Option<String>),
    WindowsTheme { appearance: Appearance, file: String },
    Enabled { id: String, enabled: bool },
    TurnOnInstalled(String),
    Keyword { command: String, keyword: String },
    CommandHotkey { command: String, hotkey: Option<String> },
    StartAtLogin(bool),
    CheckForUpdates(bool),
    UpdateFromStore(bool),
    PluginSettings { plugin: String, values: SettingValues },
    Password { plugin: String, setting: String, password: Option<Password> },
}

impl Settings {
    pub fn parse(text: &str) -> Result<Settings, String> {
        let value: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if !value.is_object() {
            return Err("it should hold a JSON object, in { }".into());
        }
        check_plugins(&value)?;
        let mut settings: Settings = serde_json::from_str(text).map_err(|e| e.to_string())?;
        for theme in [&mut settings.theme, &mut settings.light_theme, &mut settings.dark_theme].into_iter().flatten() {
            *theme = theme.to_lowercase();
        }
        for hotkey in settings.hotkey.iter().chain(settings.hotkeys.values()) {
            normalize_hotkey(hotkey)?;
        }
        Ok(settings)
    }

    pub fn to_file(&self) -> String {
        let with_schema = Settings { schema: Some(format!("./{SCHEMA_FILE_NAME}")), ..self.clone() };
        serde_json::to_string_pretty(&with_schema).expect("settings are JSON") + "\n"
    }

    pub fn hotkey(&self) -> String {
        self.hotkey.as_deref().and_then(|h| normalize_hotkey(h).ok()).unwrap_or_else(|| DEFAULT_HOTKEY.into())
    }

    pub fn windows_theme(&self, appearance: Appearance) -> &str {
        let chosen = match appearance {
            Appearance::Light => &self.light_theme,
            Appearance::Dark => &self.dark_theme,
        };
        chosen.as_deref().unwrap_or(theme::default_file(appearance))
    }

    pub fn checks_for_updates(&self) -> bool {
        self.check_for_updates.unwrap_or(true)
    }

    pub fn updates_from_store(&self) -> bool {
        self.update_from_store.unwrap_or(true)
    }

    pub fn enabled(&self, id: &str) -> bool {
        !self.disabled.contains(id)
    }

    pub fn keyword(&self, plugin_id: &str, command: &CommandSpec) -> Option<String> {
        match self.keywords.get(&command_key(plugin_id, &command.id)) {
            Some(keyword) if keyword.is_empty() => None,
            Some(keyword) => Some(keyword.clone()),
            None => command.keyword.clone(),
        }
    }
}

fn check_plugins(file: &serde_json::Value) -> Result<(), String> {
    let Some(plugins) = file.get("plugins") else { return Ok(()) };
    let plugins = plugins.as_object().ok_or("\"plugins\" should hold each Plugin's settings by its id, in { }")?;
    for (id, values) in plugins {
        let values = values
            .as_object()
            .ok_or_else(|| format!("\"{id}\" in \"plugins\" should hold that Plugin's settings, in {{ }}"))?;
        if let Some((setting, _)) = values.iter().find(|(_, v)| !(v.is_string() || v.is_number() || v.is_boolean())) {
            return Err(format!("\"{setting}\" of \"{id}\" in \"plugins\" should be text, a number, true or false"));
        }
    }
    Ok(())
}

pub fn command_key(plugin_id: &str, command_id: &str) -> String {
    format!("{plugin_id}/{command_id}")
}

const MODIFIERS: [&str; 4] = ["Ctrl", "Alt", "Shift", "Win"];

const NAMED_KEYS: &[&str] = &[
    "Space",
    "Enter",
    "Tab",
    "Escape",
    "Backspace",
    "Delete",
    "Insert",
    "Home",
    "End",
    "PageUp",
    "PageDown",
    "Up",
    "Down",
    "Left",
    "Right",
];

pub fn normalize_hotkey(text: &str) -> Result<String, String> {
    let wrong = || format!("\"{text}\" isn't a Hotkey. Use modifiers and a key, such as Alt+Space or Ctrl+Shift+K");
    let mut modifiers = [false; 4];
    let mut key = None;
    for part in text.split('+').map(str::trim) {
        let modifier = match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => Some(0),
            "alt" => Some(1),
            "shift" => Some(2),
            "win" | "super" => Some(3),
            _ => None,
        };
        match modifier {
            Some(m) if key.is_none() => modifiers[m] = true,
            None if key.is_none() => key = Some(key_name(part).ok_or_else(wrong)?),
            _ => return Err(wrong()),
        }
    }
    let key = key.ok_or_else(wrong)?;
    let [ctrl, alt, _, win] = modifiers;
    let past_f12 = key.strip_prefix('F').and_then(|n| n.parse::<u8>().ok()).is_some_and(|n| n > 12);
    if !(ctrl || alt || win || past_f12) {
        return Err(format!("\"{text}\" needs Ctrl, Alt or Win, such as Alt+{key}, so typing {key} still works"));
    }
    let mut parts: Vec<String> =
        MODIFIERS.iter().zip(modifiers).filter(|(_, on)| *on).map(|(m, _)| m.to_string()).collect();
    parts.push(key);
    let hotkey = parts.join("+");
    if WINDOWS_OWN.contains(&hotkey.as_str()) {
        return Err(format!("Windows uses {hotkey}. Try another Hotkey"));
    }
    Ok(hotkey)
}

const WINDOWS_OWN: &[&str] = &["Win+L", "Ctrl+Alt+Delete"];

#[derive(Debug, Clone, PartialEq)]
pub enum Recorded {
    Free(String),
    Risky { hotkey: String, warning: String },
    Refused(String),
}

const WINDOWS_KEEPS: &[&str] = &["Alt+Tab", "Alt+Shift+Tab", "Ctrl+Escape", "Ctrl+Shift+Escape", "Alt+Escape"];

const EVERY_APPS: &[(&str, &str)] = &[
    ("C", "Copy"),
    ("V", "Paste"),
    ("X", "Cut"),
    ("Z", "Undo"),
    ("Y", "Redo"),
    ("A", "Select All"),
    ("S", "Save"),
    ("F", "Find"),
    ("P", "Print"),
    ("N", "New"),
    ("O", "Open"),
    ("W", "Close"),
    ("T", "New Tab"),
    ("R", "Reload"),
];

pub fn recorded_hotkey(text: &str) -> Recorded {
    let hotkey = match normalize_hotkey(text) {
        Ok(hotkey) => hotkey,
        Err(why) => return Recorded::Refused(why),
    };
    let parts: Vec<&str> = hotkey.split('+').collect();
    let (key, modifiers) = parts.split_last().expect("a key");
    let held = |m: &str| modifiers.contains(&m);
    let letter = key.len() == 1 && key.chars().all(|c| c.is_ascii_alphabetic());
    let character = key.chars().count() == 1;
    let windows_keeps = WINDOWS_KEEPS.contains(&hotkey.as_str()) || (held("Win") && !held("Ctrl") && !held("Alt"));
    let refusal = match modifiers {
        _ if windows_keeps => Some(format!("Windows uses {hotkey}. Try another Hotkey")),
        ["Alt"] if *key == "F4" => Some("Alt+F4 closes windows. Try another Hotkey".into()),
        ["Ctrl"] => EVERY_APPS
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, what)| format!("{hotkey} is {what} in most apps. Try another Hotkey")),
        _ => None,
    };
    if let Some(refusal) = refusal {
        return Recorded::Refused(refusal);
    }
    let warning = match modifiers {
        ["Ctrl", "Alt"] if character => Some("On some keyboards, Ctrl+Alt types characters like é".into()),
        ["Ctrl", "Shift"] if letter => Some(format!("Some apps use {hotkey}, and it will stop working there")),
        ["Alt"] if letter => Some(format!("Many apps open menus with {hotkey}, and that will stop working")),
        ["Ctrl"] if letter => Some(format!("Many apps use {hotkey}, and it will stop working there")),
        ["Ctrl"] if *key == "Space" => Some("Ctrl+Space switches the input language on some PCs".into()),
        _ if held("Win") => Some(format!("Windows may start using {hotkey} in an update")),
        _ => None,
    };
    match warning {
        Some(warning) => Recorded::Risky { hotkey, warning },
        None => Recorded::Free(hotkey),
    }
}

fn key_name(part: &str) -> Option<String> {
    let upper = part.to_ascii_uppercase();
    let single = (part.chars().count() == 1).then(|| part.chars().next()).flatten();
    if let Some(c) = single.filter(|c| c.is_ascii_alphanumeric() || "`-=[]\\;',./".contains(*c)) {
        return Some(c.to_ascii_uppercase().to_string());
    }
    if let Some(n) = upper.strip_prefix('F').and_then(|n| n.parse::<u8>().ok()).filter(|n| (1..=24).contains(n)) {
        return Some(format!("F{n}"));
    }
    let named = |k: &&&str| k.eq_ignore_ascii_case(part) || (**k == "Escape" && upper == "ESC");
    NAMED_KEYS.iter().find(named).map(|k| k.to_string())
}

pub fn plugin_values(specs: &[SettingSpec], given: Option<&SettingValues>) -> (SettingValues, Vec<String>) {
    let mut values = BTreeMap::new();
    let mut problems = vec![];
    for spec in specs {
        let default = default_of(spec);
        let value = match given.and_then(|g| g.get(&spec.id)) {
            Some(_) if spec.kind.is_password() => {
                problems.push(format!(
                    "{} is a password, so it's ignored here. Set it in ilao's Settings instead, \
                     and delete it from the settings file",
                    spec.id
                ));
                default
            }
            Some(value) => fits(&spec.kind, value).unwrap_or_else(|why| {
                problems.push(format!("{} {why}, so {} is used", spec.id, shown(&default)));
                default
            }),
            None => default,
        };
        values.insert(spec.id.clone(), value);
    }
    (values, problems)
}

pub fn default_of(spec: &SettingSpec) -> SettingValue {
    let empty = match &spec.kind {
        SettingKind::Text { .. } => SettingValue::Text(String::new()),
        SettingKind::Password { .. } => return SettingValue::Text(String::new()),
        SettingKind::Number { min, .. } => SettingValue::Number(min.unwrap_or(0.0)),
        SettingKind::Checkbox { .. } => SettingValue::Checked(false),
        SettingKind::Dropdown { options } => {
            SettingValue::Text(options.first().map(|o| o.value.clone()).unwrap_or_default())
        }
    };
    spec.default.as_ref().and_then(|d| fits(&spec.kind, d).ok()).unwrap_or(empty)
}

pub fn fits(kind: &SettingKind, value: &SettingValue) -> Result<SettingValue, String> {
    match (kind, value) {
        (SettingKind::Text { .. } | SettingKind::Password { .. }, SettingValue::Text(_))
        | (SettingKind::Checkbox { .. }, SettingValue::Checked(_)) => Ok(value.clone()),
        (SettingKind::Number { min, max }, SettingValue::Number(n)) => match (min, max) {
            (Some(min), _) if n < min => Err(format!("should be at least {}", shown(&SettingValue::Number(*min)))),
            (_, Some(max)) if n > max => Err(format!("should be at most {}", shown(&SettingValue::Number(*max)))),
            _ => Ok(value.clone()),
        },
        (SettingKind::Dropdown { options }, SettingValue::Text(text)) if options.iter().any(|o| o.value == *text) => {
            Ok(value.clone())
        }
        (SettingKind::Dropdown { options }, _) => {
            let choices: Vec<String> = options.iter().map(|o| format!("\"{}\"", o.value)).collect();
            Err(format!("should be one of {}", choices.join(", ")))
        }
        (SettingKind::Text { .. } | SettingKind::Password { .. }, _) => Err("should be text".into()),
        (SettingKind::Number { .. }, _) => Err("should be a number".into()),
        (SettingKind::Checkbox { .. }, _) => Err("should be true or false".into()),
    }
}

pub fn shown(value: &SettingValue) -> String {
    serde_json::to_string(value).expect("a setting value is JSON")
}

#[derive(Debug, Default)]
pub(crate) struct HotkeyState {
    registered: Option<String>,
    asked: Option<Asked>,
    refused: Option<String>,
}

#[derive(Debug)]
struct Asked {
    hotkey: String,
    in_settings_view: bool,
}

impl Launcher {
    pub(crate) fn settings_file_read(&mut self, text: Option<String>) -> Vec<Effect> {
        if let Some(at) = self.unread_saves.iter().position(|saved| Some(saved) == text.as_ref()) {
            self.unread_saves.drain(..=at);
            return vec![];
        }
        let parsed = text.as_deref().map_or(Ok(Settings::default()), Settings::parse);
        match parsed {
            Ok(settings) => {
                self.settings_problem = None;
                self.adopt(settings)
            }
            Err(problem) => self.settings_have_a_problem("ilao's settings file has a mistake", problem),
        }
    }

    pub(crate) fn settings_unreadable(&mut self, problem: String) -> Vec<Effect> {
        self.settings_have_a_problem("ilao couldn't read its settings file", problem)
    }

    fn settings_have_a_problem(&mut self, title: &str, problem: String) -> Vec<Effect> {
        let mut effects = self.follow_hotkey_setting();
        effects.extend(self.bring_plugins_up_to_date());
        if self.settings_problem.as_ref() != Some(&problem) {
            let message = format!("{problem}. ilao keeps its current settings until it's fixed.");
            effects.push(Effect::Notify { title: title.into(), message });
            self.settings_problem = Some(problem);
        }
        effects
    }

    pub(crate) fn adopt(&mut self, settings: Settings) -> Vec<Effect> {
        self.settings = settings;
        let changed = self.settle_installed();
        let mut effects = self.retheme();
        effects.extend(self.follow_hotkey_setting());
        effects.extend(self.follow_command_hotkeys());
        effects.extend(self.bring_plugins_up_to_date());
        self.settings_changed();
        effects.extend(self.leave_swapped(&changed));
        effects.extend(self.follow_asking());
        effects
    }

    pub(crate) fn settings_changed(&mut self) {
        self.drop_toasts_of_plugins_turned_off();
        let plugins = (0..self.plugins.len()).filter(|&p| p != self.settings_plugin);
        let themes = self.theme_files.iter().filter_map(|(file, text)| {
            let file = file.strip_suffix(".json")?.to_string();
            let name = serde_json::from_str::<serde_json::Value>(text).ok();
            let name = name.as_ref().and_then(|v| v.get("name")?.as_str().map(String::from));
            let name = name.filter(|n| !n.is_empty()).unwrap_or_else(|| file.clone());
            let theme = self.resolved_theme(Some(&file)).0;
            Some(ThemeChoice { appearance: theme.appearance, colors: theme.colors, file, name })
        });
        let mut themes: Vec<_> = themes.collect();
        themes.sort_by_key(|t| t.name.to_lowercase());
        let windows_themes = [Appearance::Light, Appearance::Dark].map(|a| self.windows_theme(a).0.colors).into();
        *self.settings_snapshot.lock().unwrap() = SettingsSnapshot {
            settings: self.settings.clone(),
            hotkey: self.hotkey.registered.clone().unwrap_or_else(|| self.settings.hotkey()),
            plugins: plugins
                .map(|p| self.plugins[p].manifest())
                .filter(|m| !m.id.is_empty() && !self.is_placeholder(&m.id))
                .collect(),
            waiting: self.waiting_plugins(),
            themes,
            windows_themes,
            start_at_login: self.start_at_login,
            update: self.updates.state.clone(),
            lost_hotkeys: self.command_hotkeys.lost(),
            passwords_set: self.passwords_set(),
            store: self.store_snapshot(),
        };
        if self.views.last().is_some_and(|v| v.plugin() == self.settings_plugin) {
            self.show_view_again();
        }
    }

    pub(crate) fn change_setting(&mut self, change: SettingChange) -> Vec<Effect> {
        let mut settings = self.settings.clone();
        match change {
            SettingChange::Hotkey(hotkey) => {
                let Ok(hotkey) = normalize_hotkey(&hotkey) else { return vec![] };
                if self.hotkey.registered.as_ref() == Some(&hotkey) {
                    return vec![];
                }
                self.hotkey.asked = Some(Asked { hotkey: hotkey.clone(), in_settings_view: true });
                return vec![Effect::RegisterHotkey { hotkey }];
            }
            SettingChange::Theme(theme) => settings.theme = theme.map(|t| t.to_lowercase()),
            SettingChange::TurnOnInstalled(id) => return self.turn_on_installed(&id),
            SettingChange::WindowsTheme { appearance, file } => {
                let file = file.to_lowercase();
                let chosen = (file != theme::default_file(appearance)).then_some(file);
                match appearance {
                    Appearance::Light => settings.light_theme = chosen,
                    Appearance::Dark => settings.dark_theme = chosen,
                }
                settings.theme = None;
            }
            SettingChange::Enabled { id, enabled: true } => {
                settings.disabled.remove(&id);
            }
            SettingChange::Enabled { id, enabled: false } => {
                settings.disabled.insert(id);
            }
            SettingChange::Keyword { command, keyword } => {
                let own = self.command_spec(&command).and_then(|c| c.keyword).unwrap_or_default();
                if keyword == own {
                    settings.keywords.remove(&command);
                } else {
                    settings.keywords.insert(command, keyword);
                }
            }
            SettingChange::CommandHotkey { command, hotkey: Some(hotkey) } => {
                return self.set_command_hotkey(command, hotkey);
            }
            SettingChange::StartAtLogin(on) => {
                return match self.start_at_login {
                    crate::StartAtLogin::NotInstalled => vec![],
                    _ => vec![Effect::SetStartAtLogin { on }],
                };
            }
            SettingChange::CheckForUpdates(on) => settings.check_for_updates = (!on).then_some(false),
            SettingChange::UpdateFromStore(on) => {
                settings.update_from_store = (!on).then_some(false);
                let mut effects = self.save_changed_settings(settings);
                if on {
                    effects.extend(self.update_from_store());
                }
                return effects;
            }
            SettingChange::CommandHotkey { command, hotkey: None } => {
                settings.hotkeys.remove(&command);
            }
            SettingChange::Password { plugin, setting, password } => {
                return self.set_password(plugin, setting, password);
            }
            SettingChange::PluginSettings { plugin, mut values } => {
                let specs = self.plugin_index(&plugin).map(|p| self.plugins[p].manifest().settings).unwrap_or_default();
                values.retain(|id, value| specs.iter().find(|s| s.id == *id).is_none_or(|s| !s.may_be_dropped(value)));
                if values.is_empty() {
                    settings.plugins.remove(&plugin);
                } else {
                    settings.plugins.insert(plugin, values);
                }
            }
        }
        self.save_changed_settings(settings)
    }

    pub(crate) fn save_changed_settings(&mut self, settings: Settings) -> Vec<Effect> {
        let mut effects = self.adopt(settings);
        effects.extend(self.save_settings());
        effects
    }

    fn save_settings(&mut self) -> Vec<Effect> {
        self.settings = self.settings_without_passwords();
        let mut effects = self.bring_plugins_up_to_date();
        let text = self.settings.to_file();
        self.unread_saves.push(text.clone());
        if self.unread_saves.len() > MOST_UNREAD_SAVES {
            self.unread_saves.remove(0);
        }
        effects.push(Effect::SaveSettings { text });
        effects
    }

    fn settings_without_passwords(&self) -> Settings {
        let mut settings = self.settings.clone();
        for manifest in self.plugins.iter().map(|p| p.manifest()) {
            if let Some(values) = settings.plugins.get_mut(&manifest.id) {
                values.retain(|id, _| !manifest.settings.iter().any(|s| s.id == *id && s.kind.is_password()));
            }
        }
        settings.plugins.retain(|_, values| !values.is_empty());
        settings
    }

    pub(crate) fn command_spec(&self, key: &str) -> Option<CommandSpec> {
        let (plugin, command) = key.split_once('/')?;
        let manifest = self.plugins[self.plugin_index(plugin)?].manifest();
        manifest.commands.into_iter().find(|c| c.id == command)
    }

    fn follow_hotkey_setting(&mut self) -> Vec<Effect> {
        let wanted = self.settings.hotkey();
        let hotkey = &self.hotkey;
        let asked = hotkey.asked.as_ref().map(|a| &a.hotkey);
        if [hotkey.registered.as_ref(), asked, hotkey.refused.as_ref()].contains(&Some(&wanted)) {
            return vec![];
        }
        self.hotkey.asked = Some(Asked { hotkey: wanted.clone(), in_settings_view: false });
        vec![Effect::RegisterHotkey { hotkey: wanted }]
    }

    pub(crate) fn launcher_hotkey(&self) -> Option<&str> {
        self.hotkey.registered.as_deref()
    }

    pub(crate) fn asks_for_hotkey(&self, hotkey: &str) -> bool {
        self.hotkey.asked.as_ref().is_some_and(|a| a.hotkey == hotkey)
    }

    pub(crate) fn hotkey_registered(&mut self, hotkey: String) -> Vec<Effect> {
        self.hotkey.registered = Some(hotkey.clone());
        self.hotkey.refused = None;
        let mut effects = vec![];
        if let Some(asked) = self.hotkey.asked.take_if(|a| a.hotkey == hotkey)
            && asked.in_settings_view
        {
            self.settings.hotkey = Some(hotkey.clone());
            effects.extend(self.save_settings());
        }
        self.settings_changed();
        effects.extend(self.recorder_heard(&hotkey, true).unwrap_or_default());
        effects
    }

    pub(crate) fn hotkey_unavailable(&mut self, hotkey: String) -> Vec<Effect> {
        let asked = self.hotkey.asked.take_if(|a| a.hotkey == hotkey);
        self.hotkey.refused = Some(hotkey.clone());
        if let Some(effects) = self.recorder_heard(&hotkey, false) {
            return effects;
        }
        match (asked, &self.hotkey.registered) {
            (Some(Asked { in_settings_view: true, .. }), current) => {
                let message = match current {
                    Some(current) => format!("Another app uses it, so ilao keeps {current}."),
                    None => "Another app uses it.".into(),
                };
                self.toast = Some(Toast::problem(&format!("{hotkey} is taken"), &message));
                vec![]
            }
            (_, Some(current)) => vec![Effect::Notify {
                title: format!("ilao can't use {hotkey}"),
                message: format!("Another app is using {hotkey}, so ilao keeps using {current}."),
            }],
            (_, None) => vec![crate::hotkey_unavailable(&hotkey)],
        }
    }

    pub(crate) fn bring_plugins_up_to_date(&mut self) -> Vec<Effect> {
        let mut problems = vec![];
        for plugin in 0..self.plugins.len() {
            let manifest = self.plugins[plugin].manifest();
            let on = self.settings.enabled(&manifest.id);
            if self.told_on.insert(manifest.id.clone(), on) != Some(on) {
                self.plugins[plugin].turned_on(on);
            }
            if manifest.settings.is_empty() {
                continue;
            }
            let (mut values, wrong) = plugin_values(&manifest.settings, self.settings.plugins.get(&manifest.id));
            self.add_passwords(&manifest, &mut values);
            problems.extend(wrong.into_iter().map(|w| format!("{}: {w}", manifest.name)));
            if self.delivered_settings.get(&manifest.id) != Some(&values) {
                self.plugins[plugin].settings_changed(&values);
                self.delivered_settings.insert(manifest.id, values);
            }
        }
        let new: Vec<String> =
            problems.iter().filter(|p| !self.plugin_settings_problems.contains(p)).cloned().collect();
        self.plugin_settings_problems = problems;
        if new.is_empty() {
            return vec![];
        }
        let message = new.join(". ") + ".";
        vec![Effect::Notify { title: "Some Plugin settings can't be used".into(), message }]
    }

    pub(crate) fn manifest_of(&self, plugin: usize) -> Manifest {
        let manifest = self.plugins[plugin].manifest();
        let settings = &self.settings;
        if plugin == self.settings_plugin {
            return manifest;
        }
        if !settings.enabled(&manifest.id) {
            return Manifest { commands: vec![], fallbacks: vec![], root_search: false, bangs: false, ..manifest };
        }
        let id = manifest.id.clone();
        let commands = manifest.commands.into_iter().filter(|c| settings.enabled(&command_key(&id, &c.id)));
        let commands = commands.map(|c| CommandSpec { keyword: settings.keyword(&id, &c), ..c }).collect();
        let mut fallbacks = manifest.fallbacks;
        fallbacks.retain(|f| settings.enabled(&command_key(&id, &f.id)));
        Manifest { commands, fallbacks, ..manifest }
    }

    pub(crate) fn open_settings(&mut self) -> Vec<Effect> {
        if let Some(effects) = self.ask_before_losing_form() {
            return effects;
        }
        let mut effects = if self.visible { vec![] } else { self.show() };
        self.action_panel = None;
        self.confirming = None;
        self.abandon_run();
        self.leave_command_views();
        let plugin = self.settings_plugin;
        let command = self.view_command(plugin, settings_views::COMMAND).expect("Settings has its Command");
        effects.extend(self.open_view(plugin, command, None, String::new(), String::new(), None));
        effects
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = include_str!("../settings/example.json");

    fn schema_says(text: &str) -> Result<(), String> {
        let schema: serde_json::Value = serde_json::from_str(SCHEMA).expect("the schema is JSON");
        let validator = jsonschema::validator_for(&schema).expect("the schema is a valid JSON Schema");
        let value: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        validator.validate(&value).map_err(|e| e.to_string())
    }

    #[test]
    fn the_published_settings_schema_matches_the_settings_type() {
        let schema = serde_json::to_string_pretty(&schemars::schema_for!(Settings)).unwrap() + "\n";
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/settings/settings.schema.json");
        if schema != SCHEMA.replace("\r\n", "\n") {
            std::fs::write(path, &schema).unwrap();
            panic!("settings/settings.schema.json was out of date and has been rewritten. Run the tests again.");
        }
    }

    #[test]
    fn a_sample_settings_file_follows_the_published_schema() {
        assert_eq!(schema_says(SAMPLE), Ok(()));
        let settings = Settings::parse(SAMPLE).unwrap();
        assert_eq!(settings.hotkey(), "Ctrl+Shift+Space");
        assert_eq!(settings.theme.as_deref(), Some("midnight"));
        assert!(!settings.enabled("clipboard-history/pause-clipboard-history"));
    }

    #[test]
    fn the_launcher_accepts_the_settings_the_schema_accepts() {
        let files = [
            r#"{}"#,
            r#"{ "theme": "dark", "disabled": ["calculator"] }"#,
            r#"{ "plugins": { "clipboard-history": { "retentionDays": 7 } } }"#,
            r#"{ "keywords": { "files/search": "ff" } }"#,
            r#"{ "colour": "red" }"#,
            r#"{ "disabled": "calculator" }"#,
            r#"{ "plugins": { "clipboard-history": { "retentionDays": [7] } } }"#,
            r#"[]"#,
        ];
        for text in files {
            let schema = schema_says(text).is_ok();
            let launcher = Settings::parse(text).is_ok();
            assert_eq!(launcher, schema, "the launcher says {launcher}, the schema {schema}: {text}");
        }
    }

    #[test]
    fn a_saved_settings_file_reads_back_the_same() {
        let settings = Settings::parse(SAMPLE).unwrap();
        let saved = settings.to_file();
        assert_eq!(schema_says(&saved), Ok(()));
        let read = Settings::parse(&saved).unwrap();
        assert_eq!(Settings { schema: None, ..read }, Settings { schema: None, ..settings });
        assert!(saved.contains(r#""retentionDays": 7"#), "a whole number stays whole: {saved}");
    }

    #[test]
    fn hotkeys_are_written_one_way() {
        assert_eq!(normalize_hotkey("alt+space"), Ok("Alt+Space".into()));
        assert_eq!(normalize_hotkey("shift + control + k"), Ok("Ctrl+Shift+K".into()));
        assert_eq!(normalize_hotkey("Win+F13"), Ok("Win+F13".into()));
        assert_eq!(normalize_hotkey("Ctrl+`"), Ok("Ctrl+`".into()));
        assert_eq!(normalize_hotkey("Ctrl+Esc"), Ok("Ctrl+Escape".into()));
        assert_eq!(normalize_hotkey("f13"), Ok("F13".into()));
        for wrong in ["", "Space", "Ctrl", "Ctrl+Spice", "Ctrl+K+J", "K+Ctrl", "Ctrl++", "Shift+K", "F5", "Win+L"] {
            assert!(normalize_hotkey(wrong).is_err(), "{wrong:?}");
        }
    }

    #[test]
    fn a_recorded_chord_is_free_risky_or_refused() {
        assert_eq!(recorded_hotkey("ctrl+alt+space"), Recorded::Free("Ctrl+Alt+Space".into()));
        assert_eq!(recorded_hotkey("Ctrl+Shift+F5"), Recorded::Free("Ctrl+Shift+F5".into()));
        assert_eq!(recorded_hotkey("Shift+Alt+Ctrl+K"), Recorded::Free("Ctrl+Alt+Shift+K".into()));
        for risky in ["Ctrl+Alt+K", "Ctrl+Shift+K", "Alt+K", "Ctrl+K", "Ctrl+Space", "Ctrl+Win+K"] {
            assert!(matches!(recorded_hotkey(risky), Recorded::Risky { .. }), "{risky:?}");
        }
        let refused = [
            ("Alt+Tab", "Windows uses Alt+Tab. Try another Hotkey"),
            ("Ctrl+Shift+Esc", "Windows uses Ctrl+Shift+Escape. Try another Hotkey"),
            ("Win+E", "Windows uses Win+E. Try another Hotkey"),
            ("Win+Shift+S", "Windows uses Shift+Win+S. Try another Hotkey"),
            ("Alt+F4", "Alt+F4 closes windows. Try another Hotkey"),
            ("Ctrl+C", "Ctrl+C is Copy in most apps. Try another Hotkey"),
            ("Ctrl+V", "Ctrl+V is Paste in most apps. Try another Hotkey"),
        ];
        for (chord, why) in refused {
            assert_eq!(recorded_hotkey(chord), Recorded::Refused(why.into()), "{chord:?}");
        }
        assert!(matches!(recorded_hotkey("Shift+K"), Recorded::Refused(_)));
        assert_eq!(normalize_hotkey("Ctrl+C"), Ok("Ctrl+C".into()), "a settings file keeps loading it");
    }
}
