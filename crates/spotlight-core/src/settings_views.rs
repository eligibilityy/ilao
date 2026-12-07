use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

use crate::{
    Icon, Layout, Symbol,
    protocol::{
        ActionRun, ActionSpec, Answer, CommandMode, CommandSpec, FieldKind, FieldSpec, FieldValue, Manifest, Plugin,
        Request, ResultSpec, SettingKind, SettingSpec, SettingValue, SettingValues, ViewAnswer, ViewQuery, ViewSpec,
    },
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
    PluginSettings(String),
}

const FORM: &str = "form";
const SAVE: &str = "save";
const OPEN: &str = "open";
const TOGGLE: &str = "toggle";
const KEYWORD: &str = "keyword";
const FOLLOW_WINDOWS: &str = "follow-windows";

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

    fn show(&self, snapshot: &SettingsSnapshot) -> ViewSpec {
        let view = self.views.last().expect("Settings always has a View open");
        match &view.kind {
            ViewKind::Overview => overview(snapshot),
            ViewKind::Theme => themes(snapshot),
            ViewKind::Plugin(id) => snapshot.plugin(id).map(|m| plugin_view(snapshot, m)).unwrap_or_default(),
            ViewKind::Hotkey => form(
                "Change Hotkey",
                vec![FieldSpec {
                    placeholder: Some(settings::DEFAULT_HOTKEY.into()),
                    value: Some(FieldValue::Text(snapshot.hotkey.clone())),
                    ..field("hotkey", "Hotkey", FieldKind::Text, &view.errors)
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
        let (result, action) = (run.result_id.as_str(), run.action_id.as_str());
        match (self.top(), result, action) {
            (ViewKind::Overview, "hotkey", _) => self.push(ViewKind::Hotkey),
            (ViewKind::Overview, "theme", _) => self.push(ViewKind::Theme),
            (ViewKind::Overview, _, OPEN) => match result.strip_prefix("plugin/") {
                Some(id) => self.push(ViewKind::Plugin(id.into())),
                None => Answer::Now(vec![]),
            },
            (ViewKind::Overview, _, TOGGLE) => match result.strip_prefix("plugin/") {
                Some(id) => toggled(id.into()),
                None => Answer::Now(vec![]),
            },
            (ViewKind::Theme, FOLLOW_WINDOWS, _) => change(SettingChange::Theme(None)),
            (ViewKind::Theme, _, _) => match result.strip_prefix("theme/") {
                Some(file) => change(SettingChange::Theme(Some(file.into()))),
                None => Answer::Now(vec![]),
            },
            (ViewKind::Plugin(id), "plugin", _) => toggled(id),
            (ViewKind::Plugin(id), "settings", _) => self.push(ViewKind::PluginSettings(id)),
            (ViewKind::Plugin(id), _, KEYWORD) => match result.strip_prefix("command/") {
                Some(command) => self.push(ViewKind::Keyword { plugin: id, command: command.into() }),
                None => Answer::Now(vec![]),
            },
            (ViewKind::Plugin(id), _, TOGGLE) => match result.split_once('/') {
                Some((_, command)) => toggled(command_key(&id, command)),
                None => Answer::Now(vec![]),
            },
            (ViewKind::Hotkey, FORM, SAVE) => {
                let entered = text_of(run, "hotkey");
                self.saved_or_errors(settings::normalize_hotkey(&entered).map(SettingChange::Hotkey), "hotkey")
            }
            (ViewKind::Keyword { plugin, command }, FORM, SAVE) => {
                let keyword = text_of(run, KEYWORD).trim().to_string();
                let checked = keyword_problem(snapshot, &plugin, &command, &keyword)
                    .map_or(Ok(SettingChange::Keyword { command: command_key(&plugin, &command), keyword }), Err);
                self.saved_or_errors(checked, KEYWORD)
            }
            (ViewKind::PluginSettings(id), FORM, SAVE) => {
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
            _ => Answer::Now(vec![]),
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
        ViewAnswer::Now(self.show(&snapshot))
    }

    fn close_view(&mut self, still_open: usize) {
        self.views.truncate(still_open.max(1));
    }

    fn run_action(&mut self, run: &ActionRun) -> Answer {
        let snapshot = self.snapshot.lock().unwrap().clone();
        self.act(run, &snapshot)
    }
}

fn row(id: &str, title: &str, subtitle: &str, actions: Vec<ActionSpec>) -> ResultSpec {
    ResultSpec { subtitle: subtitle.into(), actions, ..ResultSpec::new(id, title) }
}

fn list(results: Vec<ResultSpec>, title: Option<String>) -> ViewSpec {
    ViewSpec { results, filtering: true, title, ..ViewSpec::default() }
}

fn toggle(enabled: bool, what: &str) -> ActionSpec {
    let (verb, symbol) = if enabled { ("Disable", Symbol::ToggleLeft) } else { ("Enable", Symbol::ToggleRight) };
    ActionSpec::new(TOGGLE, &format!("{verb} {what}")).with_icon(Icon::symbol(symbol))
}

fn overview(snapshot: &SettingsSnapshot) -> ViewSpec {
    let mut results = vec![
        row(
            "hotkey",
            "Hotkey",
            &snapshot.hotkey,
            vec![ActionSpec::new(OPEN, "Change Hotkey").with_icon(Icon::symbol(Symbol::Keyboard))],
        ),
        row(
            "theme",
            "Theme",
            &snapshot.theme_name(),
            vec![ActionSpec::new(OPEN, "Choose Theme").with_icon(Icon::symbol(Symbol::Palette))],
        ),
    ];
    for manifest in &snapshot.plugins {
        let enabled = snapshot.settings.enabled(&manifest.id);
        let subtitle = if enabled { "Plugin" } else { "Plugin · Disabled" };
        let actions = vec![
            ActionSpec::new(OPEN, "Show Commands").with_icon(Icon::symbol(Symbol::List)),
            toggle(enabled, "Plugin"),
        ];
        results.push(row(&format!("plugin/{}", manifest.id), &manifest.name, subtitle, actions));
    }
    list(results, Some("Settings".into()))
}

fn themes(snapshot: &SettingsSnapshot) -> ViewSpec {
    let current = |file: Option<&str>| if snapshot.settings.theme.as_deref() == file { "Current" } else { "" };
    let mut results = vec![row(FOLLOW_WINDOWS, "Follow Windows", current(None), vec![use_theme()])];
    for (file, name) in &snapshot.themes {
        let actions = vec![use_theme()];
        results.push(row(&format!("theme/{file}"), name, current(Some(file)), actions));
    }
    list(results, Some("Theme".into()))
}

fn plugin_view(snapshot: &SettingsSnapshot, manifest: &Manifest) -> ViewSpec {
    let settings = &snapshot.settings;
    let enabled = settings.enabled(&manifest.id);
    let mut results = vec![row(
        "plugin",
        &manifest.name,
        if enabled { "Enabled" } else { "Disabled" },
        vec![toggle(enabled, "Plugin")],
    )];
    if !manifest.settings.is_empty() {
        let title = format!("{} Settings", manifest.name);
        results.push(row(
            "settings",
            &title,
            "",
            vec![ActionSpec::new(OPEN, "Edit Settings").with_icon(Icon::symbol(Symbol::Settings))],
        ));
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
            actions.push(ActionSpec::new(KEYWORD, "Change Keyword").with_icon(Icon::symbol(Symbol::Type)));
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
        results: vec![ResultSpec {
            actions: vec![ActionSpec::new(SAVE, save).with_icon(Icon::symbol(Symbol::Check))],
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

fn use_theme() -> ActionSpec {
    ActionSpec::new(SAVE, "Use Theme").with_icon(Icon::symbol(Symbol::Check))
}
