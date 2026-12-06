use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

use crate::{
    Layout,
    protocol::{
        ActionRun, ActionSpec, Answer, CommandMode, CommandSpec, FieldKind, FieldSpec, FieldValue, Manifest, Plugin,
        Request, ResultSpec, SettingKind, SettingSpec, SettingValue, SettingValues, ViewAnswer, ViewQuery, ViewSpec,
    },
    settings::{self, SettingChange, Settings, command_key},
};

pub(crate) const ID: &str = "spotlight-settings";
pub(crate) const COMMAND: &str = "settings";

/// What the Settings Views show, kept up to date by the Launcher Core.
#[derive(Debug, Clone, Default)]
pub(crate) struct Catalog {
    pub settings: Settings,
    /// The hotkey in use.
    pub hotkey: String,
    /// Every other Plugin, as its Manifest declares it.
    pub plugins: Vec<Manifest>,
    /// Each installed Theme's file name without ".json", and its name.
    pub themes: Vec<(String, String)>,
}

/// The launcher's own Settings Views. They live in the Launcher Core because they change it,
/// but speak the same protocol as any Plugin.
pub(crate) struct SettingsPlugin {
    catalog: Arc<Mutex<Catalog>>,
    pages: Vec<Page>,
}

struct Page {
    kind: PageKind,
    // A Form's field errors, by field id, from its last save.
    errors: BTreeMap<String, String>,
}

#[derive(Clone)]
enum PageKind {
    Home,
    Theme,
    Plugin(String),
    Hotkey,
    Keyword { plugin: String, command: String },
    PluginSettings(String),
}

const FORM: &str = "form";
const SAVE: &str = "save";
const OPEN: &str = "open";
const TOGGLE: &str = "toggle";
const KEYWORD: &str = "keyword";
const FOLLOW_WINDOWS: &str = "follow-windows";

impl SettingsPlugin {
    pub(crate) fn new(catalog: Arc<Mutex<Catalog>>) -> Self {
        Self { catalog, pages: vec![Page::new(PageKind::Home)] }
    }

    fn top(&self) -> PageKind {
        self.pages.last().map_or(PageKind::Home, |p| p.kind.clone())
    }

    fn push(&mut self, kind: PageKind) -> Answer {
        self.pages.push(Page::new(kind));
        Answer::Now(vec![Request::PushView])
    }

    fn show(&self, catalog: &Catalog) -> ViewSpec {
        let page = self.pages.last().expect("Settings always has a page");
        match &page.kind {
            PageKind::Home => home(catalog),
            PageKind::Theme => themes(catalog),
            PageKind::Plugin(id) => catalog.plugin(id).map(|m| plugin_page(catalog, m)).unwrap_or_default(),
            PageKind::Hotkey => form(
                "Change Hotkey",
                vec![FieldSpec {
                    placeholder: Some(settings::DEFAULT_HOTKEY.into()),
                    value: Some(FieldValue::Text(catalog.hotkey.clone())),
                    ..field("hotkey", "Hotkey", FieldKind::Text, &page.errors)
                }],
                "Save Hotkey",
            ),
            PageKind::Keyword { plugin, command } => {
                let Some((manifest, command)) = catalog.command(plugin, command) else { return ViewSpec::default() };
                let keyword = catalog.settings.keyword(&manifest.id, command).unwrap_or_default();
                form(
                    &format!("Keyword for {}", command.title),
                    vec![FieldSpec {
                        placeholder: Some("No Keyword".into()),
                        value: Some(FieldValue::Text(keyword)),
                        ..field(KEYWORD, "Keyword", FieldKind::Text, &page.errors)
                    }],
                    "Save Keyword",
                )
            }
            PageKind::PluginSettings(id) => {
                let Some(manifest) = catalog.plugin(id) else { return ViewSpec::default() };
                let (values, _) = settings::plugin_values(&manifest.settings, catalog.settings.plugins.get(id));
                let fields = manifest.settings.iter().map(|spec| setting_field(spec, &values, &page.errors)).collect();
                form(&format!("{} Settings", manifest.name), fields, "Save Settings")
            }
        }
    }

    fn act(&mut self, run: &ActionRun, catalog: &Catalog) -> Answer {
        let change = |change: SettingChange| Answer::Now(vec![Request::ChangeSetting(change)]);
        let toggled = |id: String| {
            let enabled = !catalog.settings.enabled(&id);
            change(SettingChange::Enabled { id, enabled })
        };
        let (result, action) = (run.result_id.as_str(), run.action_id.as_str());
        match (self.top(), result, action) {
            (PageKind::Home, "hotkey", _) => self.push(PageKind::Hotkey),
            (PageKind::Home, "theme", _) => self.push(PageKind::Theme),
            (PageKind::Home, _, OPEN) => match result.strip_prefix("plugin/") {
                Some(id) => self.push(PageKind::Plugin(id.into())),
                None => Answer::Now(vec![]),
            },
            (PageKind::Home, _, TOGGLE) => match result.strip_prefix("plugin/") {
                Some(id) => toggled(id.into()),
                None => Answer::Now(vec![]),
            },
            (PageKind::Theme, FOLLOW_WINDOWS, _) => change(SettingChange::Theme(None)),
            (PageKind::Theme, _, _) => match result.strip_prefix("theme/") {
                Some(file) => change(SettingChange::Theme(Some(file.into()))),
                None => Answer::Now(vec![]),
            },
            (PageKind::Plugin(id), "plugin", _) => toggled(id),
            (PageKind::Plugin(id), "settings", _) => self.push(PageKind::PluginSettings(id)),
            (PageKind::Plugin(id), _, KEYWORD) => match result.strip_prefix("command/") {
                Some(command) => self.push(PageKind::Keyword { plugin: id, command: command.into() }),
                None => Answer::Now(vec![]),
            },
            (PageKind::Plugin(id), _, TOGGLE) => match result.split_once('/') {
                Some((_, command)) => toggled(command_key(&id, command)),
                None => Answer::Now(vec![]),
            },
            (PageKind::Hotkey, FORM, SAVE) => {
                let entered = text_of(run, "hotkey");
                self.saved_or_errors(settings::normalize_hotkey(&entered).map(SettingChange::Hotkey), "hotkey")
            }
            (PageKind::Keyword { plugin, command }, FORM, SAVE) => {
                let keyword = text_of(run, KEYWORD).trim().to_string();
                let checked = keyword_problem(catalog, &plugin, &command, &keyword)
                    .map_or(Ok(SettingChange::Keyword { command: command_key(&plugin, &command), keyword }), Err);
                self.saved_or_errors(checked, KEYWORD)
            }
            (PageKind::PluginSettings(id), FORM, SAVE) => {
                let Some(manifest) = catalog.plugin(&id) else { return Answer::Now(vec![]) };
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
                self.pages.last_mut().expect("a page").errors = errors.clone();
                if !errors.is_empty() {
                    return Answer::Now(vec![]);
                }
                Answer::Now(vec![
                    Request::ChangeSetting(SettingChange::PluginSettings { plugin: id, values }),
                    Request::PopView,
                ])
            }
            _ => Answer::Now(vec![]),
        }
    }

    // A Form that saved goes back to the View beneath. One that didn't shows why.
    fn saved_or_errors(&mut self, change: Result<SettingChange, String>, field: &str) -> Answer {
        let page = self.pages.last_mut().expect("a page");
        page.errors.clear();
        match change {
            Ok(change) => Answer::Now(vec![Request::ChangeSetting(change), Request::PopView]),
            Err(error) => {
                page.errors.insert(field.into(), error);
                Answer::Now(vec![])
            }
        }
    }
}

impl Page {
    fn new(kind: PageKind) -> Self {
        Self { kind, errors: BTreeMap::new() }
    }
}

impl Catalog {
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
    }

    fn view_results(&mut self, query: &ViewQuery) -> ViewAnswer {
        self.pages.truncate(query.depth.max(1));
        let catalog = self.catalog.lock().unwrap().clone();
        ViewAnswer::Now(self.show(&catalog))
    }

    fn close_view(&mut self, still_open: usize) {
        self.pages.truncate(still_open.max(1));
    }

    fn run_action(&mut self, run: &ActionRun) -> Answer {
        let catalog = self.catalog.lock().unwrap().clone();
        self.act(run, &catalog)
    }
}

fn row(id: &str, title: &str, subtitle: &str, actions: Vec<ActionSpec>) -> ResultSpec {
    ResultSpec { subtitle: subtitle.into(), actions, ..ResultSpec::new(id, title) }
}

fn list(results: Vec<ResultSpec>, title: Option<String>) -> ViewSpec {
    ViewSpec { results, filtering: true, title, ..ViewSpec::default() }
}

fn toggle(enabled: bool, what: &str) -> ActionSpec {
    ActionSpec::new(TOGGLE, &format!("{} {what}", if enabled { "Disable" } else { "Enable" }))
}

fn home(catalog: &Catalog) -> ViewSpec {
    let mut results = vec![
        row("hotkey", "Hotkey", &catalog.hotkey, vec![ActionSpec::new(OPEN, "Change Hotkey")]),
        row("theme", "Theme", &catalog.theme_name(), vec![ActionSpec::new(OPEN, "Choose Theme")]),
    ];
    for manifest in &catalog.plugins {
        let enabled = catalog.settings.enabled(&manifest.id);
        let subtitle = if enabled { "Plugin" } else { "Plugin · Disabled" };
        let actions = vec![ActionSpec::new(OPEN, "Show Commands"), toggle(enabled, "Plugin")];
        results.push(row(&format!("plugin/{}", manifest.id), &manifest.name, subtitle, actions));
    }
    list(results, Some("Settings".into()))
}

fn themes(catalog: &Catalog) -> ViewSpec {
    let current = |file: Option<&str>| if catalog.settings.theme.as_deref() == file { "Current" } else { "" };
    let mut results =
        vec![row(FOLLOW_WINDOWS, "Follow Windows", current(None), vec![ActionSpec::new(SAVE, "Use Theme")])];
    for (file, name) in &catalog.themes {
        let actions = vec![ActionSpec::new(SAVE, "Use Theme")];
        results.push(row(&format!("theme/{file}"), name, current(Some(file)), actions));
    }
    list(results, Some("Theme".into()))
}

fn plugin_page(catalog: &Catalog, manifest: &Manifest) -> ViewSpec {
    let settings = &catalog.settings;
    let enabled = settings.enabled(&manifest.id);
    let mut results = vec![row(
        "plugin",
        &manifest.name,
        if enabled { "Enabled" } else { "Disabled" },
        vec![toggle(enabled, "Plugin")],
    )];
    if !manifest.settings.is_empty() {
        let title = format!("{} Settings", manifest.name);
        results.push(row("settings", &title, "", vec![ActionSpec::new(OPEN, "Edit Settings")]));
    }
    for command in &manifest.commands {
        let on = settings.enabled(&command_key(&manifest.id, &command.id));
        let mut about = vec![];
        let mut actions = vec![toggle(on, "Command")];
        if command.mode == CommandMode::View {
            about.push(match settings.keyword(&manifest.id, command) {
                Some(keyword) => format!("Keyword: {keyword}"),
                None => "No Keyword".into(),
            });
            actions.push(ActionSpec::new(KEYWORD, "Change Keyword"));
        }
        if !on {
            about.push("Disabled".into());
        }
        results.push(row(&format!("command/{}", command.id), &command.title, &about.join(" · "), actions));
    }
    for fallback in &manifest.fallbacks {
        let on = settings.enabled(&command_key(&manifest.id, &fallback.id));
        let subtitle = if on { "Fallback Command" } else { "Fallback Command · Disabled" };
        let title = fallback.title.replace("{query}", "…");
        results.push(row(&format!("fallback/{}", fallback.id), &title, subtitle, vec![toggle(on, "Command")]));
    }
    list(results, Some(manifest.name.clone()))
}

fn form(title: &str, fields: Vec<FieldSpec>, save: &str) -> ViewSpec {
    ViewSpec {
        results: vec![ResultSpec { actions: vec![ActionSpec::new(SAVE, save)], ..ResultSpec::new(FORM, title) }],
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

// A number is typed as text, and read back when the Form is saved.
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

fn keyword_problem(catalog: &Catalog, plugin: &str, command: &str, keyword: &str) -> Option<String> {
    if keyword.chars().any(char::is_whitespace) {
        return Some("A Keyword is one word".into());
    }
    if keyword.starts_with('!') {
        return Some("A Keyword can't start with !, which starts a Bang".into());
    }
    if keyword.is_empty() {
        return None;
    }
    let others = catalog.plugins.iter().flat_map(|m| m.commands.iter().map(move |c| (m, c)));
    let taken = others
        .filter(|(m, c)| !(m.id == plugin && c.id == command))
        .find(|(m, c)| catalog.settings.keyword(&m.id, c).is_some_and(|k| k.eq_ignore_ascii_case(keyword)));
    taken.map(|(_, c)| format!("Already the Keyword for {}", c.title))
}
