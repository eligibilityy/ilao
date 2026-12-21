use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, Mutex},
};

use crate::{
    Accessory, Appearance, Icon, MetadataEntry, Password, StartAtLogin, Symbol, ThemeSwatch, UpdateState,
    approval::WaitingPlugin,
    icons,
    protocol::{
        ActionRun, ActionSpec, Answer, AppFolder, CommandMode, CommandSpec, FallbackSpec, FieldValue, Manifest,
        Permission, Plugin, Request, ResultSpec, SettingKind, SettingSpec, SettingValue, SettingValues, ViewAnswer,
        ViewQuery, ViewSpec,
    },
    recorder::Owner,
    settings::{self, Recorded, SettingChange, Settings, command_key},
    settings_pages::{
        CHOOSE, COMMANDS, Category, Control, ControlKind, OPEN, SAVE, SETTINGS, SettingsPages, SettingsRow, TOGGLE,
    },
    store::{Kind, StoreChange, StoreSnapshot},
    store_view,
    theme::Colors,
    updates,
};

pub const ID: &str = "ilao-settings";
pub(crate) const COMMAND: &str = "settings";
const SWITCH_THEME: &str = "switch-theme";
const STORE: &str = "store";
const USE_FOR_WINDOWS: &str = "use-for-windows";

#[derive(Debug, Clone, Default)]
pub(crate) struct SettingsSnapshot {
    pub settings: Settings,
    pub hotkey: String,
    pub plugins: Vec<Manifest>,
    pub waiting: Vec<WaitingPlugin>,
    pub themes: Vec<ThemeChoice>,
    pub windows_themes: Vec<Colors>,
    pub start_at_login: StartAtLogin,
    pub update: UpdateState,
    pub lost_hotkeys: BTreeMap<String, Option<String>>,
    pub passwords_set: BTreeSet<(String, String)>,
    pub store: StoreSnapshot,
}

#[derive(Debug, Clone)]
pub(crate) struct ThemeChoice {
    pub file: String,
    pub name: String,
    pub appearance: Appearance,
    pub colors: Colors,
}

pub(crate) struct SettingsPlugin {
    snapshot: Arc<Mutex<SettingsSnapshot>>,
    errors: BTreeMap<String, String>,
    switching_theme: bool,
    store_filter: store_view::Filter,
}

const THEME_COLUMNS: usize = 3;
const HOTKEY: &str = "hotkey";
const START_AT_LOGIN: &str = "start-at-login";
const UPDATE: &str = "update";
const CHECK_FOR_UPDATES: &str = "check-for-updates";
const UPDATE_FROM_STORE: &str = "update-from-store";
const FOLLOW_WINDOWS: &str = "follow-windows";
const SETTINGS_FILE: &str = "settings-file";
const PLUGINS_FOLDER: &str = "plugins-folder";
const THEMES_FOLDER: &str = "themes-folder";
const RESET: &str = "reset";
const REMOVE_HOTKEY: &str = "remove-hotkey";
const CLEAR_PASSWORD: &str = "clear-password";
const CREDITS: &[(&str, &str, &str)] = &[
    ("fend", "Calculator", "https://github.com/printfn/fend"),
    ("Frankfurter", "Exchange rates", "https://frankfurter.dev"),
    ("Catppuccin", "Theme colors", "https://catppuccin.com"),
    ("Gruvbox", "Theme colors, by Pavel Pertsev", "https://github.com/morhetz/gruvbox"),
    ("Nord", "Theme colors", "https://www.nordtheme.com"),
    ("Rosé Pine", "Theme colors", "https://rosepinetheme.com"),
    ("Tokyo Night", "Theme colors, by Folke Lemaitre", "https://github.com/folke/tokyonight.nvim"),
    ("Commit Mono", "Monospaced text, by Eigil Nikolajsen", "https://commitmono.com"),
    ("coolicons", "Icons, by Kryston Schwarze", "https://coolicons.cool"),
];

impl SettingsPlugin {
    pub(crate) fn new(snapshot: Arc<Mutex<SettingsSnapshot>>) -> Self {
        Self { snapshot, errors: BTreeMap::new(), switching_theme: false, store_filter: Default::default() }
    }

    fn act(&mut self, run: &ActionRun, snapshot: &SettingsSnapshot) -> Answer {
        self.errors.clear();
        let id = run.result_id.as_str();
        let entered = run.form.as_ref().and_then(|f| f.get(id)).cloned();
        if run.action_id == TOGGLE
            && let Some(waiting) = snapshot.waiting.iter().find(|w| waiting_category(w) == id)
        {
            let change = SettingChange::TurnOnInstalled(waiting.manifest.id.clone());
            return Answer::Now(vec![Request::ChangeSetting(change)]);
        }
        if run.action_id == store_view::UNINSTALL {
            let (kind, id) = match RowId::parse(id) {
                Some(RowId::Plugin(plugin)) => (Kind::Plugin, plugin),
                Some(RowId::Theme(file)) => (Kind::Theme, file),
                _ => return Answer::Now(vec![]),
            };
            return Answer::Now(vec![Request::ChangeStore(StoreChange::Uninstall(kind, id.into()))]);
        }
        let change = match (run.action_id.as_str(), RowId::parse(id)) {
            (TOGGLE, _) if id == START_AT_LOGIN => match snapshot.start_at_login {
                StartAtLogin::NotInstalled => return Answer::Now(vec![]),
                state => Ok(SettingChange::StartAtLogin(state != StartAtLogin::On)),
            },
            (TOGGLE, _) if id == CHECK_FOR_UPDATES => {
                Ok(SettingChange::CheckForUpdates(!snapshot.settings.checks_for_updates()))
            }
            (TOGGLE, _) if id == UPDATE_FROM_STORE => {
                Ok(SettingChange::UpdateFromStore(!snapshot.settings.updates_from_store()))
            }
            (TOGGLE, Some(RowId::Plugin(plugin))) => Ok(toggled(snapshot, plugin.into())),
            (TOGGLE, Some(RowId::Command(plugin, command) | RowId::Fallback(plugin, command))) => {
                Ok(toggled(snapshot, command_key(plugin, command)))
            }
            (TOGGLE, Some(RowId::Setting(plugin, setting))) => {
                let checked = plugin_value(snapshot, plugin, setting) == Some(SettingValue::Checked(true));
                Ok(with_plugin_value(snapshot, plugin, setting, SettingValue::Checked(!checked)))
            }
            (SAVE, _) if id == HOTKEY => checked_hotkey(snapshot, None, &text(entered)).map(SettingChange::Hotkey),
            (SAVE, Some(RowId::Keyword(plugin, command))) => {
                let keyword = text(entered).trim().to_string();
                match keyword_problem(snapshot, plugin, command, &keyword) {
                    Some(problem) => Err(problem),
                    None => Ok(SettingChange::Keyword { command: command_key(plugin, command), keyword }),
                }
            }
            (SAVE, Some(RowId::Hotkey(plugin, command))) => {
                let key = command_key(plugin, command);
                let hotkey = match text(entered).trim() {
                    "" => Ok(None),
                    entered => checked_hotkey(snapshot, Some(&key), entered).map(Some),
                };
                hotkey.map(|hotkey| SettingChange::CommandHotkey { command: key, hotkey })
            }
            (SAVE, Some(RowId::Setting(plugin, setting))) => {
                let Some(spec) = snapshot.setting(plugin, setting) else { return Answer::Now(vec![]) };
                match text(entered.clone()) {
                    _ if !spec.kind.is_password() => entered_value(spec, entered.as_ref())
                        .map(|value| with_plugin_value(snapshot, plugin, setting, value)),
                    typed if typed.is_empty() => return Answer::Now(vec![]),
                    typed => Ok(password_change(plugin, setting, Some(Password::new(typed)))),
                }
            }
            (CHOOSE, _) if id == FOLLOW_WINDOWS => Ok(SettingChange::Theme(None)),
            (CHOOSE, Some(RowId::Theme(file))) => Ok(SettingChange::Theme(Some(file.into()))),
            (USE_FOR_WINDOWS, Some(RowId::Theme(file))) => {
                let Some(theme) = snapshot.themes.iter().find(|t| t.file == file) else { return Answer::Now(vec![]) };
                Ok(SettingChange::WindowsTheme { appearance: theme.appearance, file: file.into() })
            }
            (OPEN, _) if id == UPDATE => {
                return Answer::Now(vec![match snapshot.update {
                    UpdateState::Available(_) | UpdateState::InstallFailed(_) => Request::InstallUpdate,
                    _ => Request::CheckForUpdates,
                }]);
            }
            (OPEN, _) if id == SETTINGS_FILE => return Answer::Now(vec![Request::OpenSettingsFile]),
            (OPEN, _) if id == PLUGINS_FOLDER => {
                return Answer::Now(vec![Request::OpenFolder { folder: AppFolder::Plugins }]);
            }
            (OPEN, _) if id == THEMES_FOLDER => {
                return Answer::Now(vec![Request::OpenFolder { folder: AppFolder::Themes }]);
            }
            (OPEN, Some(RowId::Credit(name))) => {
                let Some((_, _, site)) = CREDITS.iter().find(|(n, _, _)| *n == name) else {
                    return Answer::Now(vec![]);
                };
                return Answer::Now(vec![Request::Open { target: (*site).into() }]);
            }
            (RESET, _) if id == HOTKEY => Ok(SettingChange::Hotkey(settings::DEFAULT_HOTKEY.into())),
            (RESET, Some(RowId::Command(plugin, command))) => {
                let own = snapshot.command(plugin, command).and_then(|(_, c)| c.keyword.clone()).unwrap_or_default();
                Ok(SettingChange::Keyword { command: command_key(plugin, command), keyword: own })
            }
            (REMOVE_HOTKEY, Some(RowId::Command(plugin, command))) => {
                Ok(SettingChange::CommandHotkey { command: command_key(plugin, command), hotkey: None })
            }
            (CLEAR_PASSWORD, Some(RowId::Setting(plugin, setting))) => Ok(password_change(plugin, setting, None)),
            (RESET, Some(RowId::Setting(plugin, setting))) => {
                let mut values = given_values(snapshot, plugin);
                values.remove(setting);
                Ok(SettingChange::PluginSettings { plugin: plugin.into(), values })
            }
            _ => return Answer::Now(vec![]),
        };
        match change {
            Ok(change) => Answer::Now(vec![Request::ChangeSetting(change)]),
            Err(problem) => {
                self.errors.insert(id.into(), problem);
                Answer::Now(vec![])
            }
        }
    }

    fn pages(&self, snapshot: &SettingsSnapshot) -> SettingsPages {
        let mut plugins: Vec<Category> = snapshot.plugins.iter().map(|m| plugin_page(snapshot, m)).collect();
        plugins.extend(snapshot.waiting.iter().map(|w| waiting_page(snapshot, w)));
        plugins.sort_by_key(|page| page.title.to_lowercase());
        let mut categories = vec![general(snapshot), appearance(snapshot)];
        categories.extend(plugins);
        categories.push(advanced());
        categories.push(about(snapshot));
        for category in &mut categories {
            for control in category.rows.iter_mut().flat_map(|r| r.controls.iter_mut()) {
                control.error = control.error.take().or_else(|| self.errors.get(&control.id).cloned());
            }
        }
        SettingsPages { categories }
    }
}

impl SettingsSnapshot {
    fn uninstall(&self, kind: Kind, id: &str) -> Option<ActionSpec> {
        store_view::uninstall(self.store.entries.iter().find(|e| e.kind == kind && e.id == id)?)
    }

    fn plugin(&self, id: &str) -> Option<&Manifest> {
        self.plugins.iter().find(|m| m.id == id)
    }

    fn command(&self, plugin: &str, command: &str) -> Option<(&Manifest, &CommandSpec)> {
        let manifest = self.plugin(plugin)?;
        Some((manifest, manifest.commands.iter().find(|c| c.id == command)?))
    }

    fn setting(&self, plugin: &str, setting: &str) -> Option<&SettingSpec> {
        self.plugin(plugin)?.settings.iter().find(|s| s.id == setting)
    }
}

impl Plugin for SettingsPlugin {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: ID.into(),
            name: "ilao".into(),
            commands: vec![
                CommandSpec { mode: CommandMode::View, ..CommandSpec::new(COMMAND, "Open Settings") },
                CommandSpec { mode: CommandMode::View, ..CommandSpec::new(SWITCH_THEME, "Switch Theme") }
                    .with_icon(Symbol::Palette),
                CommandSpec {
                    mode: CommandMode::View,
                    icon: Some(store_view::icon()),
                    ..CommandSpec::new(STORE, "Store")
                },
            ],
            ..Manifest::default()
        }
        .with_icon_and_color(Symbol::Settings, "#5b8def")
    }

    fn view_results(&mut self, query: &ViewQuery) -> ViewAnswer {
        let snapshot = self.snapshot.lock().unwrap().clone();
        self.switching_theme = query.command_id == SWITCH_THEME;
        if query.command_id == STORE {
            return ViewAnswer::Now(store_view::view(&snapshot.store, self.store_filter, &query.text));
        }
        if self.switching_theme {
            return ViewAnswer::Now(ViewSpec {
                filtering: true,
                placeholder: Some("Search themes…".into()),
                ..ViewSpec::searched(themes_to_switch(&snapshot))
            });
        }
        ViewAnswer::Now(ViewSpec {
            title: Some("Settings".into()),
            filtering: true,
            settings: Some(self.pages(&snapshot)),
            ..ViewSpec::default()
        })
    }

    fn dropdown_changed(&mut self, value: &str) {
        self.store_filter = store_view::Filter::chosen(value);
    }

    fn close_view(&mut self, _still_open: usize) {
        self.store_filter = Default::default();
    }

    fn run_action(&mut self, run: &ActionRun) -> Answer {
        let snapshot = self.snapshot.lock().unwrap().clone();
        if let Some(answer) = store_view::act(run, &snapshot.store) {
            return answer;
        }
        let answer = self.act(run, &snapshot);
        match answer {
            Answer::Now(requests) if self.switching_theme && !requests.is_empty() => {
                Answer::Now(requests.into_iter().chain([Request::PopView]).collect())
            }
            answer => answer,
        }
    }
}

enum RowId<'a> {
    Plugin(&'a str),
    Command(&'a str, &'a str),
    Keyword(&'a str, &'a str),
    Hotkey(&'a str, &'a str),
    Fallback(&'a str, &'a str),
    Setting(&'a str, &'a str),
    Theme(&'a str),
    Credit(&'a str),
}

impl<'a> RowId<'a> {
    fn parse(id: &'a str) -> Option<Self> {
        let (kind, rest) = id.split_once('/')?;
        let pair = || rest.split_once('/');
        Some(match kind {
            "plugin" => Self::Plugin(rest),
            "command" => match rest.splitn(3, '/').collect::<Vec<_>>()[..] {
                [plugin, command] => Self::Command(plugin, command),
                [plugin, command, "keyword"] => Self::Keyword(plugin, command),
                [plugin, command, "hotkey"] => Self::Hotkey(plugin, command),
                _ => return None,
            },
            "fallback" => pair().map(|(p, f)| Self::Fallback(p, f))?,
            "setting" => pair().map(|(p, s)| Self::Setting(p, s))?,
            "theme" => Self::Theme(rest),
            "credit" => Self::Credit(rest),
            _ => return None,
        })
    }
}

pub(crate) fn plugin_category(plugin: &str) -> String {
    format!("plugin/{plugin}")
}

fn toggled(snapshot: &SettingsSnapshot, id: String) -> SettingChange {
    let enabled = !snapshot.settings.enabled(&id);
    SettingChange::Enabled { id, enabled }
}

fn text(entered: Option<FieldValue>) -> String {
    match entered {
        Some(FieldValue::Text(text)) => text,
        _ => String::new(),
    }
}

fn plugin_values(snapshot: &SettingsSnapshot, plugin: &str) -> SettingValues {
    let specs = snapshot.plugin(plugin).map(|m| m.settings.clone()).unwrap_or_default();
    settings::plugin_values(&specs, snapshot.settings.plugins.get(plugin)).0
}

fn given_values(snapshot: &SettingsSnapshot, plugin: &str) -> SettingValues {
    let mut values = snapshot.settings.plugins.get(plugin).cloned().unwrap_or_default();
    values.retain(|id, value| {
        let spec = snapshot.setting(plugin, id).filter(|s| !s.kind.is_password());
        spec.is_some_and(|s| settings::fits(&s.kind, value).is_ok())
    });
    values
}

fn plugin_value(snapshot: &SettingsSnapshot, plugin: &str, setting: &str) -> Option<SettingValue> {
    plugin_values(snapshot, plugin).get(setting).cloned()
}

fn with_plugin_value(snapshot: &SettingsSnapshot, plugin: &str, setting: &str, value: SettingValue) -> SettingChange {
    let mut values = given_values(snapshot, plugin);
    values.insert(setting.into(), value);
    SettingChange::PluginSettings { plugin: plugin.into(), values }
}

fn password_change(plugin: &str, setting: &str, password: Option<Password>) -> SettingChange {
    SettingChange::Password { plugin: plugin.into(), setting: setting.into(), password }
}

fn written(value: &SettingValue) -> String {
    match value {
        SettingValue::Text(text) => text.clone(),
        other => settings::shown(other),
    }
}

fn row(id: &str, title: &str, subtitle: &str, icon: Option<Icon>, controls: Vec<Control>) -> SettingsRow {
    let result = ResultSpec { subtitle: subtitle.into(), icon, ..ResultSpec::new(id, title) };
    SettingsRow { result, controls }
}

fn under(section: &str, mut row: SettingsRow) -> SettingsRow {
    row.result.section = Some(section.into());
    row
}

fn with_actions(mut row: SettingsRow, actions: Vec<ActionSpec>) -> SettingsRow {
    row.result.actions = actions;
    row
}

fn category(id: &str, title: &str, icon: Icon, rows: Vec<SettingsRow>) -> Category {
    Category {
        id: id.into(),
        title: title.into(),
        icon: Some(icon),
        group: None,
        dimmed: false,
        columns: 1,
        rows,
        notes: vec![],
    }
}

fn switch(id: &str, on: bool) -> Control {
    Control::new(id, ControlKind::Switch { on, disabled: false })
}

fn general(snapshot: &SettingsSnapshot) -> Category {
    let hotkey = Control::new(HOTKEY, ControlKind::Hotkey { value: Some(snapshot.hotkey.clone()), dimmed: false });
    let mut reset = vec![];
    if snapshot.hotkey != settings::DEFAULT_HOTKEY {
        reset.push(ActionSpec::new(RESET, "Reset Hotkey").with_icon(Symbol::Restart));
    }
    let hotkey = with_actions(
        row(
            HOTKEY,
            "Hotkey",
            "Opens ilao from anywhere in Windows",
            Some(Icon::symbol(Symbol::Keyboard)),
            vec![hotkey],
        ),
        reset,
    );
    let installed = snapshot.start_at_login != StartAtLogin::NotInstalled;
    let login = Control::new(
        START_AT_LOGIN,
        ControlKind::Switch { on: snapshot.start_at_login == StartAtLogin::On, disabled: !installed },
    );
    let subtitle = if installed { "Starts ilao when you sign in to Windows" } else { "Only in installed builds" };
    let login = row(START_AT_LOGIN, "Start at Login", subtitle, Some(Icon::symbol(Symbol::Power)), vec![login]);
    let updates = row(
        UPDATE_FROM_STORE,
        "Update Plugins and Themes Automatically",
        "Keeps what you install from the Store up to date",
        Some(Icon::symbol(Symbol::ArrowDown)),
        vec![switch(UPDATE_FROM_STORE, snapshot.settings.updates_from_store())],
    );
    category("general", "General", Icon::symbol(Symbol::Settings), vec![hotkey, login, updates])
}

pub(crate) fn theme_in_row(id: &str) -> Option<Option<String>> {
    match RowId::parse(id) {
        Some(RowId::Theme(file)) => Some(Some(file.into())),
        _ => (id == FOLLOW_WINDOWS).then_some(None),
    }
}

fn follow_windows_subtitle(snapshot: &SettingsSnapshot) -> String {
    let name = |appearance, own: &str| {
        let file = snapshot.settings.windows_theme(appearance);
        snapshot.themes.iter().find(|t| t.file == file).map_or(own.to_string(), |t| t.name.clone())
    };
    format!("{} or {}, to match Windows", name(Appearance::Light, "Light"), name(Appearance::Dark, "Dark"))
}

fn use_for_windows(snapshot: &SettingsSnapshot, theme: &ThemeChoice) -> Option<ActionSpec> {
    let settings = &snapshot.settings;
    if settings.theme.is_none() && settings.windows_theme(theme.appearance) == theme.file {
        return None;
    }
    let title = match theme.appearance {
        Appearance::Light => "Use as Light Theme",
        Appearance::Dark => "Use as Dark Theme",
    };
    Some(ActionSpec::new(USE_FOR_WINDOWS, title).with_icon(Symbol::Palette))
}

fn theme_icon(themes: &[Colors]) -> Icon {
    let swatch = |c: &Colors| ThemeSwatch {
        backdrop: c.backdrop.clone(),
        background: c.background.clone(),
        accent: c.accent.clone(),
    };
    Icon::Theme { themes: themes.iter().map(swatch).collect() }
}

fn themes_to_switch(snapshot: &SettingsSnapshot) -> Vec<ResultSpec> {
    let chosen = snapshot.settings.theme.as_deref();
    let use_theme = || ActionSpec::new(CHOOSE, "Use Theme").with_icon(Symbol::Palette);
    let result = |id: &str, title: &str, subtitle: &str, file: Option<&str>, icon: Icon, more: Option<ActionSpec>| {
        let current = Accessory::Tag { text: "Current".into(), color: None };
        ResultSpec {
            subtitle: subtitle.into(),
            icon: Some(icon),
            actions: [use_theme()].into_iter().chain(more).collect(),
            accessories: (chosen == file).then_some(current).into_iter().collect(),
            ..ResultSpec::new(id, title)
        }
    };
    let windows = theme_icon(&snapshot.windows_themes);
    let follow = result(FOLLOW_WINDOWS, "Follow Windows", &follow_windows_subtitle(snapshot), None, windows, None);
    let themes = snapshot.themes.iter().map(|theme| {
        let subtitle = match theme.appearance {
            Appearance::Light => "Light",
            Appearance::Dark => "Dark",
        };
        let id = format!("theme/{}", theme.file);
        let icon = theme_icon(std::slice::from_ref(&theme.colors));
        result(&id, &theme.name, subtitle, Some(&theme.file), icon, use_for_windows(snapshot, theme))
    });
    let mut results: Vec<ResultSpec> = [follow].into_iter().chain(themes).collect();
    results.sort_by_key(|r| r.accessories.is_empty());
    results
}

fn appearance(snapshot: &SettingsSnapshot) -> Category {
    let chosen = snapshot.settings.theme.as_deref().map(str::to_lowercase);
    let theme = |id: &str, title: &str, subtitle: &str, file: Option<&str>, preview: Vec<Colors>| {
        let current = chosen.as_deref() == file;
        let control = Control::new(id, ControlKind::Theme { file: file.map(String::from), current, preview });
        row(id, title, subtitle, Some(Icon::symbol(Symbol::Palette)), vec![control])
    };
    let windows = snapshot.windows_themes.clone();
    let mut rows = vec![theme(FOLLOW_WINDOWS, "Follow Windows", &follow_windows_subtitle(snapshot), None, windows)];
    for choice in &snapshot.themes {
        let ThemeChoice { file, name, colors, .. } = choice;
        let subtitle = format!("{file}.json");
        let row = theme(&format!("theme/{file}"), name, &subtitle, Some(file), vec![colors.clone()]);
        rows.push(with_actions(
            row,
            use_for_windows(snapshot, choice).into_iter().chain(snapshot.uninstall(Kind::Theme, file)).collect(),
        ));
    }
    Category { columns: THEME_COLUMNS, ..category("appearance", "Themes", Icon::symbol(Symbol::Palette), rows) }
}

fn plugin_page(snapshot: &SettingsSnapshot, manifest: &Manifest) -> Category {
    let settings = &snapshot.settings;
    let enabled = settings.enabled(&manifest.id);
    let id = &manifest.id;
    let category_id = plugin_category(id);
    let own = row(
        &category_id,
        &manifest.name,
        manifest.description.as_deref().unwrap_or_default(),
        Some(icons::icon_for(manifest, None)),
        vec![switch(&category_id, enabled)],
    );
    let mut rows = vec![with_actions(own, snapshot.uninstall(Kind::Plugin, id).into_iter().collect())];
    for command in &manifest.commands {
        rows.push(under(COMMANDS, command_row(snapshot, manifest, command)));
    }
    for fallback in &manifest.fallbacks {
        let row_id = format!("fallback/{id}/{}", fallback.id);
        let on = settings.enabled(&command_key(id, &fallback.id));
        let icon = Some(icons::icon_for(manifest, fallback.icon.clone()));
        let fallback = row(&row_id, &fallback_title(fallback), "Fallback Command", icon, vec![switch(&row_id, on)]);
        rows.push(under(COMMANDS, fallback));
    }
    let values = plugin_values(snapshot, id);
    for spec in &manifest.settings {
        let row_id = format!("setting/{id}/{}", spec.id);
        let value = values.get(&spec.id).cloned().unwrap_or_else(|| settings::default_of(spec));
        let password_set = spec.kind.is_password() && snapshot.passwords_set.contains(&(id.clone(), spec.id.clone()));
        let control = match &spec.kind {
            SettingKind::Checkbox { .. } => switch(&row_id, value == SettingValue::Checked(true)),
            SettingKind::Dropdown { options } => Control::new(
                &row_id,
                ControlKind::Dropdown { title: spec.title.clone(), options: options.clone(), value: written(&value) },
            ),
            SettingKind::Text { placeholder } => Control::new(
                &row_id,
                ControlKind::Text {
                    title: spec.title.clone(),
                    value: written(&value),
                    placeholder: placeholder.clone(),
                },
            ),
            SettingKind::Password { placeholder } => Control::new(
                &row_id,
                ControlKind::Password {
                    title: spec.title.clone(),
                    set: password_set,
                    placeholder: placeholder.clone(),
                },
            ),
            SettingKind::Number { .. } => Control::new(
                &row_id,
                ControlKind::Text { title: spec.title.clone(), value: written(&value), placeholder: None },
            ),
        };
        let label = match &spec.kind {
            SettingKind::Checkbox { label: Some(label) } => label.clone(),
            _ => spec.description.clone().unwrap_or_default(),
        };
        let mut actions = vec![];
        if value != settings::default_of(spec) {
            actions.push(ActionSpec::new(RESET, "Reset to Default").with_icon(Symbol::Restart));
        }
        if password_set {
            actions.push(ActionSpec::new(CLEAR_PASSWORD, &format!("Clear {}", spec.title)).with_icon(Symbol::CircleX));
        }
        let setting = row(&row_id, &spec.title, &label, Some(Icon::symbol(Symbol::Settings)), vec![control]);
        rows.push(under(SETTINGS, with_actions(setting, actions)));
    }
    let mut notes: Vec<MetadataEntry> = permissions_note(manifest).into_iter().collect();
    if manifest.root_search {
        notes.push(MetadataEntry::new("Root Search", "Adds Results"));
    }
    Category {
        id: category_id,
        title: manifest.name.clone(),
        icon: Some(icons::icon_for(manifest, None)),
        group: Some("Plugins".into()),
        dimmed: !enabled,
        columns: 1,
        rows,
        notes,
    }
}

fn permissions_note(manifest: &Manifest) -> Option<MetadataEntry> {
    let permissions: Vec<&str> = manifest.permissions.iter().map(|p| permission_title(*p)).collect();
    (!permissions.is_empty()).then(|| MetadataEntry::new("Permissions", &permissions.join(", ")))
}

fn waiting_category(waiting: &WaitingPlugin) -> String {
    match waiting.replaces {
        Some(_) => format!("waiting/{}", waiting.manifest.id),
        None => plugin_category(&waiting.manifest.id),
    }
}

fn waiting_page(snapshot: &SettingsSnapshot, waiting: &WaitingPlugin) -> Category {
    let WaitingPlugin { manifest, replaces } = waiting;
    let id = waiting_category(waiting);
    let icon = icons::icon_for(manifest, None);
    let description = manifest.description.as_deref().unwrap_or_default();
    let own = row(&id, &manifest.name, description, Some(icon.clone()), vec![switch(&id, false)]);
    let own = with_actions(own, snapshot.uninstall(Kind::Plugin, &manifest.id).into_iter().collect());
    let replaces = replaces.as_ref().map(|name| MetadataEntry::new("Replaces", name));
    Category {
        group: Some("Plugins".into()),
        dimmed: true,
        notes: permissions_note(manifest).into_iter().chain(replaces).collect(),
        ..category(&id, &manifest.name, icon, vec![own])
    }
}

fn command_row(snapshot: &SettingsSnapshot, manifest: &Manifest, command: &CommandSpec) -> SettingsRow {
    let settings = &snapshot.settings;
    let key = command_key(&manifest.id, &command.id);
    let row_id = format!("command/{key}");
    let on = settings.enabled(&key) && settings.enabled(&manifest.id);
    let mut controls = vec![];
    let mut actions = vec![];
    if command.mode == CommandMode::View {
        let keyword = settings.keyword(&manifest.id, command).unwrap_or_default();
        let title = "Keyword".to_string();
        controls.push(Control::new(
            &format!("{row_id}/keyword"),
            ControlKind::Text { title, value: keyword.clone(), placeholder: Some("Add Keyword".into()) },
        ));
        if keyword != command.keyword.clone().unwrap_or_default() {
            actions.push(ActionSpec::new(RESET, "Reset Keyword").with_icon(Symbol::Restart));
        }
    }
    let hotkey = settings.hotkeys.get(&key).cloned();
    let lost_to = snapshot.lost_hotkeys.get(&key);
    let mut hotkey_control = Control::new(
        &format!("{row_id}/hotkey"),
        ControlKind::Hotkey { value: hotkey.clone(), dimmed: !on || lost_to.is_some() },
    );
    if let Some(holder) = lost_to {
        hotkey_control.error = Some(match holder {
            None => "Already ilao's Hotkey".to_string(),
            Some(other) => {
                let title =
                    other.split_once('/').and_then(|(p, c)| snapshot.command(p, c)).map(|(_, c)| c.title.clone());
                format!("Already the Hotkey for {}", title.unwrap_or_else(|| other.clone()))
            }
        });
    }
    controls.push(hotkey_control);
    if hotkey.is_some() {
        actions.push(ActionSpec::new(REMOVE_HOTKEY, "Remove Hotkey").with_icon(Symbol::CircleX));
    }
    controls.push(switch(&row_id, settings.enabled(&key)));
    let icon = Some(icons::icon_for(manifest, command.icon.clone()));
    with_actions(
        row(&row_id, &command.title, command.description.as_deref().unwrap_or_default(), icon, controls),
        actions,
    )
}

fn advanced() -> Category {
    let open = |id: &str, title: &str, subtitle: &str, symbol| {
        row(
            id,
            title,
            subtitle,
            Some(Icon::symbol(symbol)),
            vec![Control::new(id, ControlKind::Button { title: "Open".into() })],
        )
    };
    category(
        "advanced",
        "Advanced",
        Icon::symbol(Symbol::Folder),
        vec![
            open(
                SETTINGS_FILE,
                "Settings File",
                "The file these settings are kept in, to change by hand",
                Symbol::File,
            ),
            open(PLUGINS_FOLDER, "Plugins Folder", "Where installed Plugins live", Symbol::Folder),
            open(THEMES_FOLDER, "Themes Folder", "Where Theme files live", Symbol::Folder),
        ],
    )
}

fn about(snapshot: &SettingsSnapshot) -> Category {
    let build = match snapshot.start_at_login {
        StartAtLogin::NotInstalled => "Development build",
        _ => "Installed",
    };
    let version = format!("Version {} · {build}", env!("CARGO_PKG_VERSION"));
    let (status, button) = match &snapshot.update {
        UpdateState::NotInstalled => (None, None),
        UpdateState::NotChecked => (None, Some("Check for Updates".into())),
        UpdateState::Checking => (Some("Checking for updates…".into()), None),
        UpdateState::UpToDate => (Some("Up to date".into()), Some("Check for Updates".into())),
        UpdateState::Available(new) => (Some(format!("{new} is available")), Some("Update and Restart".into())),
        UpdateState::Installing(new) => (Some(format!("Downloading {new}…")), None),
        UpdateState::CheckFailed => (Some("Couldn't check for updates".into()), Some("Try Again".into())),
        UpdateState::InstallFailed(new) => (Some(format!("Couldn't install {new}")), Some("Try Again".into())),
    };
    let subtitle = status.map_or(version.clone(), |status: String| format!("{version} · {status}"));
    let button = button.map(|title| Control::new(UPDATE, ControlKind::Button { title }));
    let installed = snapshot.update != UpdateState::NotInstalled;
    let checks = Control::new(
        CHECK_FOR_UPDATES,
        ControlKind::Switch { on: installed && snapshot.settings.checks_for_updates(), disabled: !installed },
    );
    let what = if installed { "Asks GitHub for a new version once a day" } else { "Only in installed builds" };
    let mut rows = vec![
        row("ilao", "ilao", &subtitle, Some(Icon::symbol(Symbol::Info)), button.into_iter().collect()),
        row(CHECK_FOR_UPDATES, "Check for Updates Daily", what, Some(Icon::symbol(Symbol::Restart)), vec![checks]),
    ];
    for (name, what, _) in CREDITS {
        let id = format!("credit/{name}");
        let button = Control::new(&id, ControlKind::Button { title: "Website".into() });
        rows.push(under("Credits", row(&id, name, what, Some(Icon::symbol(Symbol::ExternalLink)), vec![button])));
    }
    category(updates::ABOUT, "About", Icon::symbol(Symbol::Info), rows)
}

fn fallback_title(fallback: &FallbackSpec) -> String {
    fallback.title.replace("{query}", "…")
}

pub(crate) fn permission_title(permission: Permission) -> &'static str {
    match permission {
        Permission::Network => "Use the internet",
        Permission::ClipboardRead => "Read your clipboard",
        Permission::ClipboardWrite => "Copy to your clipboard",
        Permission::Paste => "Paste into other apps",
        Permission::Open => "Open files and links",
        Permission::RunProcess => "Run programs on your PC",
        Permission::System => "Control your PC's power and sound, and empty the Recycle Bin",
        Permission::SelectedText => "Read text you select in other apps",
    }
}

pub(crate) fn entered_value(spec: &SettingSpec, entered: Option<&FieldValue>) -> Result<SettingValue, String> {
    let value = match (&spec.kind, entered) {
        (_, None) => settings::default_of(spec),
        (SettingKind::Number { .. }, Some(FieldValue::Text(text))) => match text.trim().parse::<f64>() {
            Ok(n) if n.is_finite() => SettingValue::Number(n),
            _ => return Err("Enter a number".into()),
        },
        (_, Some(FieldValue::Checked(checked))) => SettingValue::Checked(*checked),
        (_, Some(FieldValue::Text(text))) => SettingValue::Text(text.clone()),
        (_, Some(FieldValue::Files(_))) => return Err("Enter text".into()),
    };
    settings::fits(&spec.kind, &value).map_err(|why| {
        let mut chars = why.chars();
        chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or(why)
    })
}

fn keyword_problem(snapshot: &SettingsSnapshot, plugin: &str, command: &str, keyword: &str) -> Option<String> {
    if keyword.chars().any(char::is_whitespace) {
        return Some("Use one word for the Keyword".into());
    }
    if keyword.starts_with('!') {
        return Some("Start the Keyword with something other than !, which starts a Bang".into());
    }
    if keyword.is_empty() {
        return None;
    }
    let others = snapshot.plugins.iter().flat_map(|m| m.commands.iter().map(move |c| (m, c)));
    let taken = others
        .filter(|(m, c)| !(m.id == plugin && c.id == command))
        .find(|(m, c)| snapshot.settings.keyword(&m.id, c).is_some_and(|k| k.eq_ignore_ascii_case(keyword)));
    taken.map(|(_, c)| format!("Already the Keyword for {}", c.title))
}

pub(crate) fn checked_hotkey(
    snapshot: &SettingsSnapshot,
    command: Option<&str>,
    entered: &str,
) -> Result<String, String> {
    let hotkey = settings::normalize_hotkey(entered)?;
    hotkey_problem(snapshot, command, &hotkey).map_or(Ok(hotkey), Err)
}

pub(crate) enum Judged {
    Free(String),
    Risky { hotkey: String, warning: String },
    Clash { hotkey: String, command: String, title: String, plugin: String },
    Refused(String),
}

pub(crate) fn judged_hotkey(snapshot: &SettingsSnapshot, owner: &Owner, entered: &str) -> Judged {
    let (hotkey, warning) = match settings::recorded_hotkey(entered) {
        Recorded::Refused(problem) => return Judged::Refused(problem),
        Recorded::Free(hotkey) => (hotkey, None),
        Recorded::Risky { hotkey, warning } => (hotkey, Some(warning)),
    };
    let own = match owner {
        Owner::Launcher => None,
        Owner::Command(command) => Some(command.as_str()),
    };
    if own.is_some() && snapshot.hotkey == hotkey {
        return Judged::Refused("Already ilao's Hotkey".into());
    }
    let holder = snapshot.settings.hotkeys.iter().find(|(key, theirs)| {
        Some(key.as_str()) != own && settings::normalize_hotkey(theirs).is_ok_and(|theirs| theirs == hotkey)
    });
    if let Some((other, _)) = holder {
        let (plugin, id) = other.split_once('/').unwrap_or((other, other));
        let found = snapshot.command(plugin, id);
        let title = found.map_or(other.clone(), |(_, c)| c.title.clone());
        let plugin = found.map_or(plugin.to_string(), |(m, _)| m.name.clone());
        return Judged::Clash { hotkey, command: other.clone(), title, plugin };
    }
    let current = match owner {
        Owner::Launcher => Some(&snapshot.hotkey),
        Owner::Command(command) => snapshot.settings.hotkeys.get(command),
    };
    match warning {
        Some(warning) if current != Some(&hotkey) => Judged::Risky { hotkey, warning },
        _ => Judged::Free(hotkey),
    }
}

fn hotkey_problem(snapshot: &SettingsSnapshot, command: Option<&str>, hotkey: &str) -> Option<String> {
    if command.is_some() && snapshot.hotkey == hotkey {
        return Some("Already ilao's Hotkey".into());
    }
    let (other, _) = snapshot.settings.hotkeys.iter().find(|(key, theirs)| {
        Some(key.as_str()) != command && settings::normalize_hotkey(theirs).is_ok_and(|theirs| theirs == hotkey)
    })?;
    let (plugin, id) = other.split_once('/')?;
    let title = snapshot.command(plugin, id).map_or(other.clone(), |(_, c)| c.title.clone());
    Some(format!("Already the Hotkey for {title}"))
}
