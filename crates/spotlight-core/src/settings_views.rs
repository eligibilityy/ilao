use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

use crate::{
    Accessory, Detail, Icon, Layout, MetadataEntry, StartAtLogin, Symbol, icons,
    protocol::{
        ActionRun, ActionSpec, Answer, AppFolder, CommandMode, CommandSpec, FallbackSpec, FieldKind, FieldSpec,
        FieldValue, Manifest, Permission, Plugin, Request, ResultSpec, SettingKind, SettingSpec, SettingValue,
        SettingValues, ViewAnswer, ViewQuery, ViewSpec,
    },
    ranking,
    settings::{self, SettingChange, Settings, command_key},
};

pub(crate) const ID: &str = "spotlight-settings";
pub(crate) const COMMAND: &str = "settings";

#[derive(Debug, Clone, Default)]
pub(crate) struct SettingsSnapshot {
    pub settings: Settings,
    pub hotkey: String,
    pub plugins: Vec<Manifest>,
    pub themes: Vec<(String, String)>,
    pub start_at_login: StartAtLogin,
    pub lost_hotkeys: BTreeMap<String, Option<String>>,
}

pub(crate) struct SettingsPlugin {
    snapshot: Arc<Mutex<SettingsSnapshot>>,
    views: Vec<OpenView>,
}

struct OpenView {
    kind: ViewKind,
    errors: BTreeMap<String, String>,
}

#[derive(Clone)]
enum ViewKind {
    Overview,
    Theme,
    Plugin(String),
    Hotkey,
    Keyword { plugin: String, command: String },
    CommandHotkey { plugin: String, command: String },
    PluginSettings(String),
}

const FORM: &str = "form";
const SAVE: &str = "save";
const OPEN: &str = "open";
const TOGGLE: &str = "toggle";
const KEYWORD: &str = "keyword";
const USE_THEME: &str = "use-theme";
const SET_HOTKEY: &str = "set-hotkey";
const REMOVE_HOTKEY: &str = "remove-hotkey";
const FOLLOW_WINDOWS: &str = "follow-windows";
const HOTKEY: &str = "hotkey";
const THEME: &str = "theme";
const START_AT_LOGIN: &str = "start-at-login";
const SETTINGS_FILE: &str = "settings-file";
const PLUGINS_FOLDER: &str = "plugins-folder";
const THEMES_FOLDER: &str = "themes-folder";

impl SettingsPlugin {
    pub(crate) fn new(snapshot: Arc<Mutex<SettingsSnapshot>>) -> Self {
        Self { snapshot, views: vec![OpenView::new(ViewKind::Overview)] }
    }

    fn top(&self) -> ViewKind {
        self.views.last().map_or(ViewKind::Overview, |p| p.kind.clone())
    }

    fn push(&mut self, kind: ViewKind) -> Answer {
        self.views.push(OpenView::new(kind));
        Answer::Now(vec![Request::PushView])
    }

    fn show(&self, snapshot: &SettingsSnapshot, query: &str) -> ViewSpec {
        let view = self.views.last().expect("Settings always has a View open");
        match &view.kind {
            ViewKind::Overview => overview(snapshot, query),
            ViewKind::Theme => themes(snapshot),
            ViewKind::Plugin(id) => snapshot.plugin(id).map(|m| plugin_view(snapshot, m)).unwrap_or_default(),
            ViewKind::Hotkey => form(
                "Change Hotkey",
                vec![FieldSpec {
                    placeholder: Some(settings::DEFAULT_HOTKEY.into()),
                    value: Some(FieldValue::Text(snapshot.hotkey.clone())),
                    ..field("hotkey", "Hotkey", FieldKind::Hotkey, &view.errors)
                }],
                "Save Hotkey",
            ),
            ViewKind::Keyword { plugin, command } => {
                let Some((manifest, command)) = snapshot.command(plugin, command) else { return ViewSpec::default() };
                let keyword = snapshot.settings.keyword(&manifest.id, command).unwrap_or_default();
                form(
                    &format!("Keyword for {}", command.title),
                    vec![FieldSpec {
                        placeholder: Some("No Keyword".into()),
                        value: Some(FieldValue::Text(keyword)),
                        ..field(KEYWORD, "Keyword", FieldKind::Text, &view.errors)
                    }],
                    "Save Keyword",
                )
            }
            ViewKind::CommandHotkey { plugin, command } => {
                let Some((manifest, command)) = snapshot.command(plugin, command) else { return ViewSpec::default() };
                let hotkey = snapshot.settings.hotkeys.get(&command_key(&manifest.id, &command.id));
                form(
                    &format!("Hotkey for {}", command.title),
                    vec![FieldSpec {
                        value: Some(FieldValue::Text(hotkey.cloned().unwrap_or_default())),
                        ..field("hotkey", "Hotkey", FieldKind::Hotkey, &view.errors)
                    }],
                    "Save Hotkey",
                )
            }
            ViewKind::PluginSettings(id) => {
                let Some(manifest) = snapshot.plugin(id) else { return ViewSpec::default() };
                let (values, _) = settings::plugin_values(&manifest.settings, snapshot.settings.plugins.get(id));
                let fields = manifest.settings.iter().map(|spec| setting_field(spec, &values, &view.errors)).collect();
                form(&format!("{} Settings", manifest.name), fields, "Save Settings")
            }
        }
    }

    fn act(&mut self, run: &ActionRun, snapshot: &SettingsSnapshot) -> Answer {
        let change = |change: SettingChange| Answer::Now(vec![Request::ChangeSetting(change)]);
        let toggled = |id: String| {
            let enabled = !snapshot.settings.enabled(&id);
            change(SettingChange::Enabled { id, enabled })
        };
        let result = run.result_id.as_str();
        match (run.action_id.as_str(), RowId::parse(result)) {
            (SAVE, _) if result == FORM => self.save_form(run, snapshot),
            (USE_THEME, _) if result == FOLLOW_WINDOWS => change(SettingChange::Theme(None)),
            (USE_THEME, Some(RowId::Theme(file))) => change(SettingChange::Theme(Some(file.into()))),
            (OPEN, _) if result == HOTKEY => self.push(ViewKind::Hotkey),
            (OPEN, _) if result == THEME => self.push(ViewKind::Theme),
            (TOGGLE, _) if result == START_AT_LOGIN => match snapshot.start_at_login {
                StartAtLogin::NotInstalled => Answer::Now(vec![]),
                state => change(SettingChange::StartAtLogin(state != StartAtLogin::On)),
            },
            (OPEN, _) if result == SETTINGS_FILE => Answer::Now(vec![Request::OpenSettingsFile]),
            (OPEN, _) if result == PLUGINS_FOLDER => {
                Answer::Now(vec![Request::OpenFolder { folder: AppFolder::Plugins }])
            }
            (OPEN, _) if result == THEMES_FOLDER => {
                Answer::Now(vec![Request::OpenFolder { folder: AppFolder::Themes }])
            }
            (OPEN, Some(RowId::Plugin(id))) => self.push(ViewKind::Plugin(id.into())),
            (OPEN, Some(RowId::PluginSettings(id))) => self.push(ViewKind::PluginSettings(id.into())),
            (TOGGLE, Some(RowId::Plugin(id))) => toggled(id.into()),
            (TOGGLE, Some(RowId::Command(plugin, command) | RowId::Fallback(plugin, command))) => {
                toggled(command_key(plugin, command))
            }
            (KEYWORD, Some(RowId::Command(plugin, command))) => {
                self.push(ViewKind::Keyword { plugin: plugin.into(), command: command.into() })
            }
            (SET_HOTKEY, Some(RowId::Command(plugin, command))) => {
                self.push(ViewKind::CommandHotkey { plugin: plugin.into(), command: command.into() })
            }
            (REMOVE_HOTKEY, Some(RowId::Command(plugin, command))) => {
                change(SettingChange::CommandHotkey { command: command_key(plugin, command), hotkey: None })
            }
            _ => Answer::Now(vec![]),
        }
    }

    fn save_form(&mut self, run: &ActionRun, snapshot: &SettingsSnapshot) -> Answer {
        match self.top() {
            ViewKind::Hotkey => {
                let checked = checked_hotkey(snapshot, None, &text_of(run, "hotkey"));
                self.saved_or_errors(checked.map(SettingChange::Hotkey), "hotkey")
            }
            ViewKind::Keyword { plugin, command } => {
                let keyword = text_of(run, KEYWORD).trim().to_string();
                let checked = keyword_problem(snapshot, &plugin, &command, &keyword)
                    .map_or(Ok(SettingChange::Keyword { command: command_key(&plugin, &command), keyword }), Err);
                self.saved_or_errors(checked, KEYWORD)
            }
            ViewKind::CommandHotkey { plugin, command } => {
                let entered = text_of(run, "hotkey");
                let key = command_key(&plugin, &command);
                let checked = match entered.trim() {
                    "" => Ok(None),
                    entered => checked_hotkey(snapshot, Some(&key), entered).map(Some),
                };
                let change = checked.map(|hotkey| SettingChange::CommandHotkey { command: key, hotkey });
                self.saved_or_errors(change, "hotkey")
            }
            ViewKind::PluginSettings(id) => {
                let Some(manifest) = snapshot.plugin(&id) else { return Answer::Now(vec![]) };
                let form = run.form.clone().unwrap_or_default();
                let mut values = SettingValues::new();
                let mut errors = BTreeMap::new();
                for spec in &manifest.settings {
                    match entered_value(spec, form.get(&spec.id)) {
                        Ok(value) => {
                            values.insert(spec.id.clone(), value);
                        }
                        Err(error) => {
                            errors.insert(spec.id.clone(), error);
                        }
                    }
                }
                self.views.last_mut().expect("a View").errors = errors.clone();
                if !errors.is_empty() {
                    return Answer::Now(vec![]);
                }
                Answer::Now(vec![
                    Request::ChangeSetting(SettingChange::PluginSettings { plugin: id, values }),
                    Request::PopView,
                ])
            }
            ViewKind::Overview | ViewKind::Theme | ViewKind::Plugin(_) => Answer::Now(vec![]),
        }
    }

    fn saved_or_errors(&mut self, change: Result<SettingChange, String>, field: &str) -> Answer {
        let view = self.views.last_mut().expect("a View");
        view.errors.clear();
        match change {
            Ok(change) => Answer::Now(vec![Request::ChangeSetting(change), Request::PopView]),
            Err(error) => {
                view.errors.insert(field.into(), error);
                Answer::Now(vec![])
            }
        }
    }
}

impl OpenView {
    fn new(kind: ViewKind) -> Self {
        Self { kind, errors: BTreeMap::new() }
    }
}

impl SettingsSnapshot {
    fn plugin(&self, id: &str) -> Option<&Manifest> {
        self.plugins.iter().find(|m| m.id == id)
    }

    fn command(&self, plugin: &str, command: &str) -> Option<(&Manifest, &CommandSpec)> {
        let manifest = self.plugin(plugin)?;
        Some((manifest, manifest.commands.iter().find(|c| c.id == command)?))
    }

    fn theme_name(&self) -> String {
        match &self.settings.theme {
            None => "Follow Windows".into(),
            Some(file) => self.themes.iter().find(|(f, _)| f == file).map_or(file.clone(), |(_, name)| name.clone()),
        }
    }
}

impl Plugin for SettingsPlugin {
    fn manifest(&self) -> Manifest {
        Manifest {
            id: ID.into(),
            name: "Spotlight".into(),
            commands: vec![CommandSpec { mode: CommandMode::View, ..CommandSpec::new(COMMAND, "Open Settings") }],
            ..Manifest::default()
        }
        .with_icon_and_color(Symbol::Settings, "#5b8def")
    }

    fn view_results(&mut self, query: &ViewQuery) -> ViewAnswer {
        self.views.truncate(query.depth.max(1));
        let snapshot = self.snapshot.lock().unwrap().clone();
        ViewAnswer::Now(self.show(&snapshot, &query.text))
    }

    fn close_view(&mut self, still_open: usize) {
        self.views.truncate(still_open.max(1));
    }

    fn run_action(&mut self, run: &ActionRun) -> Answer {
        let snapshot = self.snapshot.lock().unwrap().clone();
        self.act(run, &snapshot)
    }
}

enum RowId<'a> {
    Plugin(&'a str),
    PluginSettings(&'a str),
    Command(&'a str, &'a str),
    Fallback(&'a str, &'a str),
    Theme(&'a str),
}

impl<'a> RowId<'a> {
    fn parse(id: &'a str) -> Option<Self> {
        let (kind, rest) = id.split_once('/')?;
        let pair = || rest.split_once('/');
        Some(match kind {
            "plugin" => Self::Plugin(rest),
            "settings" => Self::PluginSettings(rest),
            "command" => pair().map(|(p, c)| Self::Command(p, c))?,
            "fallback" => pair().map(|(p, f)| Self::Fallback(p, f))?,
            "theme" => Self::Theme(rest),
            _ => return None,
        })
    }
}

struct Row {
    spec: ResultSpec,
}

impl Row {
    fn new(id: &str, title: &str, actions: Vec<ActionSpec>) -> Self {
        Self { spec: ResultSpec { actions, ..ResultSpec::new(id, title) } }
    }

    fn icon(mut self, icon: Icon) -> Self {
        self.spec.icon = Some(icon);
        self
    }

    fn subtitle(mut self, subtitle: &str) -> Self {
        self.spec.subtitle = subtitle.into();
        self
    }

    fn accessories(mut self, accessories: Vec<Accessory>) -> Self {
        self.spec.accessories = accessories;
        self
    }

    fn detail(mut self, markdown: &str, metadata: Vec<(&str, String)>) -> Self {
        let metadata = metadata.into_iter().map(|(label, text)| MetadataEntry { label: label.into(), text }).collect();
        self.spec.detail = Some(Detail { markdown: markdown.into(), metadata });
        self
    }

    fn section(mut self, section: &str) -> ResultSpec {
        self.spec.section = Some(section.into());
        self.spec
    }
}

fn list(results: Vec<ResultSpec>, title: &str, filtering: bool) -> ViewSpec {
    ViewSpec {
        results,
        filtering,
        layout: Layout::List { detail_pane: true },
        title: Some(title.into()),
        ..ViewSpec::default()
    }
}

fn toggle(enabled: bool, what: &str) -> ActionSpec {
    let (verb, symbol) = if enabled { ("Disable", Symbol::ToggleLeft) } else { ("Enable", Symbol::ToggleRight) };
    ActionSpec::new(TOGGLE, &format!("{verb} {what}")).with_icon(symbol)
}

fn on_or_off(on: bool) -> String {
    if on { "On" } else { "Off" }.into()
}

fn general_rows(snapshot: &SettingsSnapshot) -> Vec<Row> {
    let hotkey_keys = snapshot.hotkey.split('+').map(String::from).collect();
    vec![
        Row::new(HOTKEY, "Hotkey", vec![ActionSpec::new(OPEN, "Change Hotkey").with_icon(Symbol::Keyboard)])
            .icon(Icon::symbol(Symbol::Keyboard))
            .accessories(vec![Accessory::Keys { keys: hotkey_keys }])
            .detail("Opens Spotlight from anywhere in Windows.", vec![]),
        Row::new(THEME, "Theme", vec![ActionSpec::new(OPEN, "Choose Theme").with_icon(Symbol::Palette)])
            .icon(Icon::symbol(Symbol::Palette))
            .accessories(vec![Accessory::Text { text: snapshot.theme_name() }])
            .detail("How Spotlight looks. Follow Windows to switch between light and dark with it.", vec![]),
        start_at_login_row(snapshot.start_at_login),
    ]
}

fn start_at_login_row(state: StartAtLogin) -> Row {
    let on = state == StartAtLogin::On;
    let action = match on {
        true => ActionSpec::new(TOGGLE, "Turn Off Start at Login").with_icon(Symbol::ToggleLeft),
        false => ActionSpec::new(TOGGLE, "Turn On Start at Login").with_icon(Symbol::ToggleRight),
    };
    let row = Row::new(START_AT_LOGIN, "Start at Login", vec![action])
        .icon(Icon::symbol(Symbol::Power))
        .accessories(vec![Accessory::State { on }])
        .detail(
            "Starts Spotlight when you sign in to Windows. Windows' Startup apps page switches the same thing.",
            vec![],
        );
    match state {
        StartAtLogin::NotInstalled => row.subtitle("Only in installed builds"),
        _ => row,
    }
}

fn advanced_rows() -> Vec<Row> {
    let open = |title: &str, symbol| vec![ActionSpec::new(OPEN, title).with_icon(symbol)];
    vec![
        Row::new(SETTINGS_FILE, "Open Settings File", open("Open Settings File", Symbol::File))
            .icon(Icon::symbol(Symbol::File))
            .detail("Opens the file these settings are kept in, to change them by hand.", vec![]),
        Row::new(PLUGINS_FOLDER, "Open Plugins Folder", open("Open Plugins Folder", Symbol::Folder))
            .icon(Icon::symbol(Symbol::Folder))
            .detail("Opens the folder installed Plugins live in.", vec![]),
        Row::new(THEMES_FOLDER, "Open Themes Folder", open("Open Themes Folder", Symbol::Folder))
            .icon(Icon::symbol(Symbol::Folder))
            .detail("Opens the folder Theme files live in.", vec![]),
    ]
}

fn plugin_row(snapshot: &SettingsSnapshot, manifest: &Manifest) -> Row {
    let enabled = snapshot.settings.enabled(&manifest.id);
    let mut accessories = vec![];
    match manifest.commands.len() {
        0 => {}
        1 => accessories.push(Accessory::Text { text: "1 Command".into() }),
        n => accessories.push(Accessory::Text { text: format!("{n} Commands") }),
    }
    accessories.push(Accessory::State { on: enabled });
    let titles = |titles: Vec<String>| titles.join(", ");
    let mut metadata = vec![];
    if !manifest.commands.is_empty() {
        metadata.push(("Commands", titles(manifest.commands.iter().map(|c| c.title.clone()).collect())));
    }
    if !manifest.fallbacks.is_empty() {
        metadata.push(("Fallback Commands", titles(manifest.fallbacks.iter().map(fallback_title).collect())));
    }
    if !manifest.permissions.is_empty() {
        metadata
            .push(("Permissions", titles(manifest.permissions.iter().map(|p| permission_title(*p).into()).collect())));
    }
    if manifest.root_search {
        metadata.push(("Root Search", "Adds Results".into()));
    }
    let actions = vec![ActionSpec::new(OPEN, "Show Commands").with_icon(Symbol::List), toggle(enabled, "Plugin")];
    Row::new(&format!("plugin/{}", manifest.id), &manifest.name, actions)
        .icon(icons::icon_for(manifest, None))
        .accessories(accessories)
        .detail(manifest.description.as_deref().unwrap_or_default(), metadata)
}

fn command_row(snapshot: &SettingsSnapshot, manifest: &Manifest, command: &CommandSpec) -> Row {
    let settings = &snapshot.settings;
    let key = command_key(&manifest.id, &command.id);
    let on = settings.enabled(&key) && settings.enabled(&manifest.id);
    let hotkey = settings.hotkeys.get(&key);
    let lost_to = snapshot.lost_hotkeys.get(&key);
    let mut accessories = vec![];
    let mut metadata = vec![("Plugin", manifest.name.clone())];
    let mut actions = vec![
        toggle(settings.enabled(&key), "Command"),
        ActionSpec::new(SET_HOTKEY, "Set Hotkey").with_icon(Symbol::Keyboard),
    ];
    if command.mode == CommandMode::View {
        let keyword = settings.keyword(&manifest.id, command);
        if let Some(keyword) = &keyword {
            accessories.push(Accessory::Keys { keys: vec![keyword.clone()] });
        }
        metadata.push(("Keyword", keyword.unwrap_or_else(|| "None".into())));
        actions.push(ActionSpec::new(KEYWORD, "Change Keyword").with_icon(Symbol::Type));
    }
    if let Some(hotkey) = hotkey {
        accessories.push(match on && lost_to.is_none() {
            true => Accessory::Keys { keys: hotkey.split('+').map(String::from).collect() },
            false => Accessory::Text { text: hotkey.clone() },
        });
        actions.push(ActionSpec::new(REMOVE_HOTKEY, "Remove Hotkey").with_icon(Symbol::CircleX));
    }
    let held_by = |holder: &Option<String>| match holder {
        None => "Spotlight's Hotkey".to_string(),
        Some(other) => {
            let title = other.split_once('/').and_then(|(p, c)| snapshot.command(p, c)).map(|(_, c)| c.title.clone());
            format!("the Hotkey for {}", title.unwrap_or_else(|| other.clone()))
        }
    };
    let shown = match (hotkey, lost_to) {
        (Some(hotkey), Some(holder)) => format!("{hotkey}, already {}", held_by(holder)),
        (Some(hotkey), None) => hotkey.clone(),
        (None, _) => "None".into(),
    };
    metadata.push(("Hotkey", shown));
    accessories.push(Accessory::State { on: settings.enabled(&key) });
    metadata.push(("Status", on_or_off(on)));
    Row::new(&format!("command/{}/{}", manifest.id, command.id), &command.title, actions)
        .icon(icons::icon_for(manifest, command.icon.clone()))
        .accessories(accessories)
        .detail(command.description.as_deref().unwrap_or_default(), metadata)
}

fn fallback_row(snapshot: &SettingsSnapshot, manifest: &Manifest, fallback: &FallbackSpec) -> Row {
    let on = snapshot.settings.enabled(&command_key(&manifest.id, &fallback.id));
    Row::new(
        &format!("fallback/{}/{}", manifest.id, fallback.id),
        &fallback_title(fallback),
        vec![toggle(on, "Command")],
    )
    .icon(icons::icon_for(manifest, fallback.icon.clone()))
    .accessories(vec![Accessory::State { on }])
    .detail(
        "Offered at the bottom of Root Search for whatever you typed.",
        vec![("Plugin", manifest.name.clone()), ("Status", on_or_off(on))],
    )
}

fn fallback_title(fallback: &FallbackSpec) -> String {
    fallback.title.replace("{query}", "…")
}

fn permission_title(permission: Permission) -> &'static str {
    match permission {
        Permission::Network => "Use the internet",
        Permission::ClipboardRead => "Read the clipboard",
        Permission::ClipboardWrite => "Copy to the clipboard",
        Permission::Paste => "Paste into apps",
        Permission::Open => "Open files and links",
        Permission::RunProcess => "Run programs",
        Permission::System => "Lock, sleep, restart and shut down",
    }
}

fn overview(snapshot: &SettingsSnapshot, query: &str) -> ViewSpec {
    if query.trim().is_empty() {
        let general = general_rows(snapshot).into_iter().map(|r| r.section("General"));
        let plugins = snapshot.plugins.iter().map(|m| plugin_row(snapshot, m).section("Plugins"));
        let advanced = advanced_rows().into_iter().map(|r| r.section("Advanced"));
        return list(general.chain(plugins).chain(advanced).collect(), "Settings", false);
    }
    let mut rows: Vec<Row> = general_rows(snapshot);
    rows.extend(advanced_rows());
    rows.extend(snapshot.plugins.iter().map(|m| plugin_row(snapshot, m)));
    for manifest in &snapshot.plugins {
        let commands = manifest.commands.iter().map(|c| command_row(snapshot, manifest, c));
        let fallbacks = manifest.fallbacks.iter().map(|f| fallback_row(snapshot, manifest, f));
        rows.extend(commands.chain(fallbacks).map(|r| r.subtitle(&manifest.name)));
    }
    let specs: Vec<ResultSpec> = rows.into_iter().map(|r| r.spec).collect();
    let found = ranking::ranked(query, specs.iter().map(|r| (r.title.as_str(), r.search_terms.as_slice())));
    list(found.into_iter().map(|i| specs[i].clone()).collect(), "Settings", false)
}

fn themes(snapshot: &SettingsSnapshot) -> ViewSpec {
    let current = |file: Option<&str>| {
        let current = snapshot.settings.theme.as_deref() == file;
        if current { vec![Accessory::Tag { text: "Current".into(), color: None }] } else { vec![] }
    };
    let mut results = vec![
        Row::new(FOLLOW_WINDOWS, "Follow Windows", vec![use_theme()])
            .accessories(current(None))
            .detail("Uses the Light or Dark Theme to match Windows.", vec![])
            .spec,
    ];
    for (file, name) in &snapshot.themes {
        let row = Row::new(&format!("theme/{file}"), name, vec![use_theme()])
            .accessories(current(Some(file)))
            .detail("", vec![("File", format!("{file}.json"))]);
        results.push(row.spec);
    }
    list(results, "Theme", true)
}

fn plugin_view(snapshot: &SettingsSnapshot, manifest: &Manifest) -> ViewSpec {
    let enabled = snapshot.settings.enabled(&manifest.id);
    let own = Row::new(&format!("plugin/{}", manifest.id), &manifest.name, vec![toggle(enabled, "Plugin")])
        .icon(icons::icon_for(manifest, None))
        .accessories(vec![Accessory::State { on: enabled }])
        .detail(manifest.description.as_deref().unwrap_or_default(), vec![("Status", on_or_off(enabled))]);
    let mut results = vec![own.spec];
    if !manifest.settings.is_empty() {
        let title = format!("{} Settings", manifest.name);
        let row = Row::new(
            &format!("settings/{}", manifest.id),
            &title,
            vec![ActionSpec::new(OPEN, "Edit Settings").with_icon(Symbol::Settings)],
        )
        .icon(Icon::symbol(Symbol::Settings))
        .detail(&format!("Change how {} works.", manifest.name), vec![]);
        results.push(row.spec);
    }
    results.extend(manifest.commands.iter().map(|c| command_row(snapshot, manifest, c).spec));
    results.extend(
        manifest.fallbacks.iter().map(|f| fallback_row(snapshot, manifest, f).subtitle("Fallback Command").spec),
    );
    list(results, &manifest.name, true)
}

fn form(title: &str, fields: Vec<FieldSpec>, save: &str) -> ViewSpec {
    ViewSpec {
        results: vec![ResultSpec {
            actions: vec![ActionSpec::new(SAVE, save).with_icon(Symbol::Check)],
            ..ResultSpec::new(FORM, title)
        }],
        layout: Layout::Form,
        title: Some(title.into()),
        form: Some(fields),
        ..ViewSpec::default()
    }
}

fn field(id: &str, title: &str, kind: FieldKind, errors: &BTreeMap<String, String>) -> FieldSpec {
    FieldSpec {
        id: id.into(),
        title: title.into(),
        kind,
        placeholder: None,
        value: None,
        error: errors.get(id).cloned(),
    }
}

fn setting_field(spec: &SettingSpec, values: &SettingValues, errors: &BTreeMap<String, String>) -> FieldSpec {
    let value = values.get(&spec.id).cloned().unwrap_or_else(|| settings::default_of(spec));
    let (kind, placeholder) = match &spec.kind {
        SettingKind::Text { placeholder } => (FieldKind::Text, placeholder.clone()),
        SettingKind::Number { .. } => (FieldKind::Text, None),
        SettingKind::Checkbox { label } => (FieldKind::Checkbox { label: label.clone() }, None),
        SettingKind::Dropdown { options } => (FieldKind::Dropdown { options: options.clone() }, None),
    };
    let value = match value {
        SettingValue::Checked(checked) => FieldValue::Checked(checked),
        SettingValue::Text(text) => FieldValue::Text(text),
        number @ SettingValue::Number(_) => FieldValue::Text(settings::shown(&number)),
    };
    FieldSpec { placeholder, value: Some(value), ..field(&spec.id, &spec.title, kind, errors) }
}

fn entered_value(spec: &SettingSpec, entered: Option<&FieldValue>) -> Result<SettingValue, String> {
    let value = match (&spec.kind, entered) {
        (_, None) => settings::default_of(spec),
        (SettingKind::Number { .. }, Some(FieldValue::Text(text))) => match text.trim().parse::<f64>() {
            Ok(n) if n.is_finite() => SettingValue::Number(n),
            _ => return Err("Enter a number".into()),
        },
        (_, Some(FieldValue::Checked(checked))) => SettingValue::Checked(*checked),
        (_, Some(FieldValue::Text(text))) => SettingValue::Text(text.clone()),
        (_, Some(FieldValue::Files(_))) => return Err("Can't be a file".into()),
    };
    settings::fits(&spec.kind, &value).map_err(|why| {
        let mut chars = why.chars();
        chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or(why)
    })
}

fn text_of(run: &ActionRun, field: &str) -> String {
    match run.form.as_ref().and_then(|f| f.get(field)) {
        Some(FieldValue::Text(text)) => text.clone(),
        _ => String::new(),
    }
}

fn keyword_problem(snapshot: &SettingsSnapshot, plugin: &str, command: &str, keyword: &str) -> Option<String> {
    if keyword.chars().any(char::is_whitespace) {
        return Some("A Keyword is one word".into());
    }
    if keyword.starts_with('!') {
        return Some("A Keyword can't start with !, which starts a Bang".into());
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

fn checked_hotkey(snapshot: &SettingsSnapshot, command: Option<&str>, entered: &str) -> Result<String, String> {
    let hotkey = settings::normalize_hotkey(entered)?;
    hotkey_problem(snapshot, command, &hotkey).map_or(Ok(hotkey), Err)
}

fn hotkey_problem(snapshot: &SettingsSnapshot, command: Option<&str>, hotkey: &str) -> Option<String> {
    if command.is_some() && snapshot.hotkey == hotkey {
        return Some("Already Spotlight's Hotkey".into());
    }
    let (other, _) = snapshot.settings.hotkeys.iter().find(|(key, theirs)| {
        Some(key.as_str()) != command && settings::normalize_hotkey(theirs).is_ok_and(|theirs| theirs == hotkey)
    })?;
    let (plugin, id) = other.split_once('/')?;
    let title = snapshot.command(plugin, id).map_or(other.clone(), |(_, c)| c.title.clone());
    Some(format!("Already the Hotkey for {title}"))
}

fn use_theme() -> ActionSpec {
    ActionSpec::new(USE_THEME, "Use Theme").with_icon(Symbol::Check)
}
