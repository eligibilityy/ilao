use std::collections::BTreeMap;

use serde::Serialize;

use crate::{
    Effect, HotkeyRecording, Icon, Key, Launcher, MetadataEntry, RootResult, Shortcut, Source, Target, Theme,
    form::FormState,
    protocol::{ActionRun, ActionSpec, Answer, DropdownOption, FieldKind, FieldSpec, FieldValue, ResultSpec, RunId},
    ranking,
    recorder::{Owner, Recorder},
    settings_views::plugin_category,
    theme::Colors,
};

#[derive(Debug, Clone, PartialEq, Default)]
pub struct SettingsPages {
    pub categories: Vec<Category>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Category {
    pub id: String,
    pub title: String,
    pub icon: Option<Icon>,
    pub group: Option<String>,
    pub dimmed: bool,
    pub columns: usize,
    pub rows: Vec<SettingsRow>,
    pub notes: Vec<MetadataEntry>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SettingsRow {
    pub result: ResultSpec,
    pub controls: Vec<Control>,
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Control {
    pub id: String,
    pub kind: ControlKind,
    pub error: Option<String>,
}

impl Control {
    pub fn new(id: &str, kind: ControlKind) -> Self {
        Self { id: id.into(), kind, error: None }
    }
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ControlKind {
    Switch {
        on: bool,
        disabled: bool,
    },
    Text {
        title: String,
        value: String,
        placeholder: Option<String>,
    },
    /// Only whether one is set, never the password itself.
    Password {
        title: String,
        set: bool,
        placeholder: Option<String>,
    },
    Hotkey {
        value: Option<String>,
        dimmed: bool,
    },
    Dropdown {
        title: String,
        options: Vec<DropdownOption>,
        value: String,
    },
    Button {
        title: String,
    },
    Theme {
        file: Option<String>,
        current: bool,
        /// The colors to preview it in: the Theme's own, or Light's then Dark's for Follow Windows.
        preview: Vec<Colors>,
    },
}

/// Settings' sidebar and the selected category's page. The page's rows are the list's Results, and
/// `controls[i]` are the controls of Result `i`.
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsScreen {
    pub sidebar: Vec<SidebarItem>,
    pub category: usize,
    pub dimmed: bool,
    /// The page has the keyboard rather than the sidebar.
    pub in_page: bool,
    /// How many rows sit side by side: 1 for a list, more for a grid.
    pub columns: usize,
    pub controls: Vec<Vec<Control>>,
    /// The focused control of the selected row.
    pub control: usize,
    /// The focused control is being edited, in the list's `form`.
    pub editing: bool,
    /// The focused Hotkey control is being recorded.
    pub recording: Option<HotkeyRecording>,
    pub notes: Vec<MetadataEntry>,
}

#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SidebarItem {
    pub id: String,
    pub title: String,
    pub icon: Option<Icon>,
    pub group: Option<String>,
    pub dimmed: bool,
}

pub(crate) const TOGGLE: &str = "toggle";
pub(crate) const SAVE: &str = "save";
pub(crate) const CHOOSE: &str = "choose";
pub(crate) const OPEN: &str = "open";
pub(crate) const COMMANDS: &str = "Commands";
pub(crate) const SETTINGS: &str = "Settings";

pub(crate) struct SettingsState {
    pages: SettingsPages,
    category: usize,
    in_page: bool,
    control: usize,
    editing: Option<FormState>,
    pub(crate) recorder: Option<Recorder>,
    hits: Vec<(usize, usize)>,
}

impl SettingsState {
    pub(crate) fn new(pages: SettingsPages) -> Self {
        Self { pages, category: 0, in_page: false, control: 0, editing: None, recorder: None, hits: vec![] }
    }

    pub(crate) fn redrawn(&mut self, pages: SettingsPages) {
        let id = self.pages.categories.get(self.category).map(|c| c.id.clone());
        self.category = pages.categories.iter().position(|c| Some(&c.id) == id.as_ref()).unwrap_or(0);
        self.pages = pages;
    }

    fn page(&self) -> Option<&Category> {
        self.pages.categories.get(self.category)
    }

    fn controls(&self, row: usize) -> &[Control] {
        self.page().and_then(|c| c.rows.get(row)).map_or(&[], |r| &r.controls)
    }

    pub(crate) fn stop_editing_password(&mut self) {
        self.editing.take_if(|form| form.has_password());
    }

    pub(crate) fn stop_editing(&mut self) {
        (self.editing, self.recorder) = (None, None);
    }

    pub(crate) fn editing(&self) -> Option<&FormState> {
        self.editing.as_ref()
    }

    pub(crate) fn editing_mut(&mut self) -> Option<&mut FormState> {
        self.editing.as_mut()
    }
}

fn recorded_by(control: &Control) -> Option<Owner> {
    if !matches!(control.kind, ControlKind::Hotkey { .. }) {
        return None;
    }
    match control.id.strip_prefix("command/").and_then(|id| id.strip_suffix("/hotkey")) {
        Some(command) => Some(Owner::Command(command.into())),
        None => Some(Owner::Launcher),
    }
}

fn label(kind: &ControlKind) -> String {
    match kind {
        ControlKind::Switch { on: true, .. } => "Turn Off".into(),
        ControlKind::Switch { on: false, .. } => "Turn On".into(),
        ControlKind::Text { title, .. } => format!("Edit {title}"),
        ControlKind::Password { title, set: true, .. } => format!("Replace {title}"),
        ControlKind::Password { title, .. } => format!("Set {title}"),
        ControlKind::Hotkey { .. } => "Record Hotkey".into(),
        ControlKind::Dropdown { title, .. } => format!("Choose {title}"),
        ControlKind::Button { title } => title.clone(),
        ControlKind::Theme { .. } => "Use Theme".into(),
    }
}

fn editor(control: &Control) -> Option<FieldSpec> {
    let field = |title: &str, kind, placeholder: Option<String>, value: String| FieldSpec {
        id: control.id.clone(),
        title: title.into(),
        description: None,
        kind,
        placeholder,
        value: Some(FieldValue::Text(value)),
        error: None,
    };
    match &control.kind {
        ControlKind::Text { title, value, placeholder } => {
            let placeholder = placeholder.clone().filter(|_| !control.id.ends_with("/keyword"));
            Some(field(title, FieldKind::Text, placeholder, value.clone()))
        }
        ControlKind::Password { title, set, placeholder } => {
            let placeholder = if *set { None } else { placeholder.clone() };
            Some(field(title, FieldKind::Password, placeholder, String::new()))
        }
        ControlKind::Hotkey { value, .. } => {
            Some(field("Hotkey", FieldKind::Hotkey, None, value.clone().unwrap_or_default()))
        }
        ControlKind::Dropdown { title, options, value } => {
            Some(field(title, FieldKind::Dropdown { options: options.clone() }, None, value.clone()))
        }
        _ => None,
    }
}

impl Launcher {
    pub(crate) fn settings_state(&self) -> Option<&SettingsState> {
        self.views.last().and_then(|v| v.settings.as_ref())
    }

    pub(crate) fn settings_state_mut(&mut self) -> Option<&mut SettingsState> {
        self.views.last_mut().and_then(|v| v.settings.as_mut())
    }

    pub(crate) fn in_settings(&self) -> bool {
        self.settings_state().is_some()
    }

    fn in_settings_page(&self) -> bool {
        self.query.is_empty() && self.settings_state().is_some_and(|s| s.in_page)
    }

    pub(crate) fn settings_results(&mut self, plugin: usize) -> Vec<RootResult> {
        let Some(state) = self.settings_state() else { return vec![] };
        let categories = &state.pages.categories;
        let (specs, hits): (Vec<ResultSpec>, Vec<(usize, usize)>) = if self.query.is_empty() {
            let rows = categories.get(state.category).map_or(&[][..], |c| &c.rows);
            let page = rows.iter().map(|r| ResultSpec {
                section: Some(r.result.section.clone().unwrap_or_default()),
                ..r.result.clone()
            });
            (page.collect(), vec![])
        } else {
            let mut places: Vec<(usize, usize)> = vec![];
            let mut later: Vec<(usize, usize)> = vec![];
            for (c, category) in categories.iter().enumerate() {
                for r in 0..category.rows.len() {
                    if category.group.is_some() && r > 0 { later.push((c, r)) } else { places.push((c, r)) }
                }
            }
            places.extend(later);
            let row = |(c, r): &(usize, usize)| &categories[*c].rows[*r].result;
            let found = ranking::ranked(
                &self.query,
                places.iter().map(|p| (row(p).title.as_str(), row(p).search_terms.as_slice())),
            );
            let hits: Vec<(usize, usize)> = found.into_iter().map(|i| places[i]).collect();
            let specs = hits
                .iter()
                .map(|(c, r)| {
                    let category = &categories[*c];
                    let result = &category.rows[*r].result;
                    let subtitle = match result.section.as_deref() {
                        _ if category.group.is_none() => category.title.clone(),
                        Some(COMMANDS) => format!("Command in {}", category.title),
                        Some(SETTINGS) => format!("Setting in {}", category.title),
                        _ => "Plugin".into(),
                    };
                    ResultSpec { subtitle, accessories: vec![], section: None, ..result.clone() }
                })
                .collect();
            (specs, hits)
        };
        if let Some(state) = self.settings_state_mut() {
            state.hits = hits;
        }
        let mut results = self.plugin_results(plugin, specs);
        for result in &mut results {
            if let Source::PluginResult { plugin, result_id } = &result.source {
                result.source = Source::ViewResult { plugin: *plugin, result_id: result_id.clone() };
            }
        }
        results
    }

    pub(crate) fn settings_screen(&self) -> Option<SettingsScreen> {
        let state = self.settings_state().filter(|_| self.query.is_empty())?;
        let sidebar = state
            .pages
            .categories
            .iter()
            .map(|c| SidebarItem {
                id: c.id.clone(),
                title: c.title.clone(),
                icon: c.icon.clone(),
                group: c.group.clone(),
                dimmed: c.dimmed,
            })
            .collect();
        let page = state.page();
        Some(SettingsScreen {
            sidebar,
            category: state.category,
            dimmed: page.is_some_and(|c| c.dimmed),
            in_page: state.in_page,
            columns: page.map_or(1, |c| c.columns),
            controls: page.map(|c| c.rows.iter().map(|r| r.controls.clone()).collect()).unwrap_or_default(),
            control: state.control,
            editing: state.editing.is_some(),
            recording: state.recorder.as_ref().map(|r| {
                let hotkey = match self.focused_control().map(|c| &c.kind) {
                    Some(ControlKind::Hotkey { value, .. }) => value.clone(),
                    _ => None,
                };
                r.screen(hotkey)
            }),
            notes: page.map(|c| c.notes.clone()).unwrap_or_default(),
        })
    }

    fn focused_control(&self) -> Option<&Control> {
        let state = self.settings_state().filter(|s| s.in_page)?;
        state.controls(self.selected).get(state.control)
    }

    pub(crate) fn settings_primary_action(&self) -> Option<Option<String>> {
        let state = self.settings_state().filter(|_| self.query.is_empty())?;
        if let Some(form) = state.editing.as_ref().filter(|form| form.dropdown().is_none()) {
            return Some(form.recording().is_none().then(|| "Save".into()));
        }
        Some(self.focused_control().map(|c| label(&c.kind)))
    }

    pub(crate) fn previewed_theme(&self) -> Option<Option<String>> {
        if let Some(view) = self.views.last().filter(|_| self.visible)
            && view.plugin == self.settings_plugin
            && view.settings.is_none()
        {
            return match &self.results.get(self.selected)?.source {
                Source::ViewResult { result_id, .. } => crate::settings_views::theme_in_row(result_id),
                _ => None,
            };
        }
        if !self.in_settings_page() {
            return None;
        }
        match &self.focused_control()?.kind {
            ControlKind::Theme { file, current: false, .. } => Some(file.clone()),
            _ => None,
        }
    }

    pub(crate) fn shown_theme(&self) -> Theme {
        if let Some(theme) = self.theme_tried_on() {
            return theme;
        }
        match self.previewed_theme() {
            Some(file) => self.resolved_theme(file.as_deref()).0,
            None => self.theme.clone(),
        }
    }

    pub(crate) fn settings_key(&mut self, key: Key) -> Vec<Effect> {
        if !self.query.is_empty() {
            return match key {
                Key::Enter => self.reveal_hit(),
                Key::Escape => self.set_query(String::new()),
                Key::Up | Key::Down => {
                    self.move_selection(key);
                    vec![]
                }
                _ => vec![],
            };
        }
        let editing = self.settings_state().is_some_and(|s| s.editing.is_some());
        if editing {
            return match key {
                Key::Enter => self.commit_edit(),
                Key::Escape => {
                    self.settings_state_mut().expect("Settings").editing = None;
                    vec![]
                }
                _ => vec![],
            };
        }
        let state = self.settings_state().expect("Settings");
        let (in_page, rows, control) = (state.in_page, state.page().map_or(0, |c| c.rows.len()), state.control);
        let controls = state.controls(self.selected).len();
        let columns = state.page().map_or(1, |c| c.columns);
        match (in_page, key) {
            (false, Key::Up | Key::Down) => {
                let state = self.settings_state_mut().expect("Settings");
                let last = state.pages.categories.len().saturating_sub(1);
                state.category = match key {
                    Key::Up => state.category.saturating_sub(1),
                    _ => (state.category + 1).min(last),
                };
                self.show_category();
                vec![]
            }
            (false, Key::Tab | Key::Right | Key::Enter) if rows > 0 => {
                let state = self.settings_state_mut().expect("Settings");
                (state.in_page, state.control) = (true, 0);
                self.selected = 0;
                vec![]
            }
            (false, Key::Escape) => self.go_back(),
            (true, Key::Up | Key::Down | Key::Left | Key::Right) if columns > 1 => {
                let (at, last) = (self.selected, rows.saturating_sub(1));
                match key {
                    Key::Left if at == 0 => self.settings_state_mut().expect("Settings").in_page = false,
                    Key::Left => self.selected = at - 1,
                    Key::Right => self.selected = (at + 1).min(last),
                    Key::Up => self.selected = at.checked_sub(columns).unwrap_or(at),
                    _ if at / columns < last / columns => self.selected = (at + columns).min(last),
                    _ => {}
                }
                vec![]
            }
            (true, Key::Up | Key::Down) => {
                self.move_selection(key);
                let controls = self.settings_state().expect("Settings").controls(self.selected).len();
                let state = self.settings_state_mut().expect("Settings");
                state.control = state.control.min(controls.saturating_sub(1));
                vec![]
            }
            (true, Key::Right) => {
                self.settings_state_mut().expect("Settings").control = (control + 1).min(controls.saturating_sub(1));
                vec![]
            }
            (true, Key::Left) if control > 0 => {
                self.settings_state_mut().expect("Settings").control = control - 1;
                vec![]
            }
            (true, Key::Left | Key::Escape) => {
                self.settings_state_mut().expect("Settings").in_page = false;
                vec![]
            }
            (true, Key::Space) => {
                let switch = self
                    .settings_state()
                    .expect("Settings")
                    .controls(self.selected)
                    .iter()
                    .position(|c| matches!(c.kind, ControlKind::Switch { .. }));
                match switch {
                    Some(at) => {
                        self.settings_state_mut().expect("Settings").control = at;
                        self.activate()
                    }
                    None => vec![],
                }
            }
            (true, Key::Enter) => self.activate(),
            _ => vec![],
        }
    }

    pub(crate) fn settings_shortcut(&mut self, shortcut: &Shortcut) -> Option<Vec<Effect>> {
        if *shortcut == Shortcut::ctrl("Enter") && self.in_settings() {
            return Some(vec![]);
        }
        if *shortcut == Shortcut::shift("Tab") && self.in_settings_page() {
            let state = self.settings_state_mut()?;
            if state.editing.is_none() {
                state.in_page = false;
            }
            return Some(vec![]);
        }
        None
    }

    fn show_category(&mut self) {
        let plugin = self.views.last().expect("an open View").plugin;
        self.results = self.settings_results(plugin);
        self.selected = 0;
        if let Some(state) = self.settings_state_mut() {
            state.control = 0;
        }
    }

    fn reveal_hit(&mut self) -> Vec<Effect> {
        let Some(&(category, row)) = self.settings_state().and_then(|s| s.hits.get(self.selected)) else {
            return vec![];
        };
        self.query.clear();
        self.query_revision = self.query_revision.wrapping_add(1);
        let state = self.settings_state_mut().expect("Settings");
        state.category = category;
        state.in_page = true;
        self.show_category();
        self.selected = row;
        vec![]
    }

    fn activate(&mut self) -> Vec<Effect> {
        let Some(control) = self.focused_control().cloned() else { return vec![] };
        let action = match &control.kind {
            ControlKind::Switch { disabled: true, .. } => return vec![],
            ControlKind::Switch { .. } => TOGGLE,
            ControlKind::Button { .. } => OPEN,
            ControlKind::Theme { .. } => CHOOSE,
            _ => {
                let mut form = FormState::default();
                form.drawn(editor(&control).into_iter().collect());
                form.open_options();
                let recorder = recorded_by(&control).map(|owner| self.new_recorder(owner));
                let state = self.settings_state_mut().expect("Settings");
                (state.editing, state.recorder) = (Some(form), recorder);
                return vec![];
            }
        };
        self.run_control(&control.id, action, None)
    }

    pub(crate) fn settings_field_changed(&mut self, field: &str, value: FieldValue) -> Option<Vec<Effect>> {
        let form = self.settings_state_mut()?.editing.as_mut()?;
        form.change(field, value);
        if form.recording().is_some() && !form.refuses() {
            return Some(self.commit_edit());
        }
        Some(vec![])
    }

    pub(crate) fn stop_choosing_setting(&mut self) -> bool {
        let Some(state) = self.settings_state_mut() else { return false };
        state.editing.take_if(|form| form.dropdown().is_some()).is_some()
    }

    pub(crate) fn choose_setting(&mut self, value: String) -> Vec<Effect> {
        let Some(state) = self.settings_state_mut() else { return vec![] };
        if let Some(form) = &mut state.editing {
            form.choose(value);
        }
        if state.editing.take_if(|form| !form.has_unsaved()).is_some() {
            return vec![];
        }
        self.commit_edit()
    }

    fn commit_edit(&mut self) -> Vec<Effect> {
        let Some(state) = self.settings_state_mut() else { return vec![] };
        if state.recorder.is_some() {
            state.stop_editing();
            return vec![];
        }
        let Some(form) = state.editing.take() else { return vec![] };
        if form.refuses() {
            state.editing = Some(form);
            return vec![];
        }
        let Some(id) = form.field(0).map(|f| f.id.clone()) else { return vec![] };
        self.run_control(&id, SAVE, Some(form.values()))
    }

    pub(crate) fn settings_clicked(&mut self, target: Target) -> Option<Vec<Effect>> {
        if !self.in_settings() || !self.query.is_empty() {
            return None;
        }
        let mut effects = match target {
            Target::Control(_) | Target::Field(_) | Target::PrimaryAction => vec![],
            _ => self.commit_edit(),
        };
        if let Target::PrimaryAction = target
            && self.settings_state()?.editing.is_some()
        {
            return Some(self.commit_edit());
        }
        match target {
            Target::Sidebar(at) => {
                let state = self.settings_state_mut()?;
                if at < state.pages.categories.len() {
                    (state.category, state.in_page) = (at, false);
                    self.show_category();
                }
            }
            Target::Result(row) if row < self.results.len() => {
                self.selected = row;
                let controls = self.settings_state()?.controls(row).len();
                let state = self.settings_state_mut()?;
                state.in_page = true;
                state.control = state.control.min(controls.saturating_sub(1));
            }
            Target::PrimaryAction => effects.extend(self.activate()),
            Target::Control([row, control]) if row < self.results.len() => {
                let same = self.selected == row && self.settings_state()?.control == control;
                if !same {
                    effects.extend(self.commit_edit());
                }
                self.selected = row;
                let state = self.settings_state_mut()?;
                (state.in_page, state.control) = (true, control);
                if !(same && state.editing.is_some()) {
                    effects.extend(self.activate());
                }
            }
            _ => return if effects.is_empty() { None } else { Some(effects) },
        }
        Some(effects)
    }

    fn run_control(&mut self, control: &str, action: &str, form: Option<BTreeMap<String, FieldValue>>) -> Vec<Effect> {
        let Some(view) = self.views.last() else { return vec![] };
        let plugin = view.plugin;
        let Some(mut result) = self.results.get(self.selected).cloned() else { return vec![] };
        let id = RunId(self.next_run);
        self.next_run = self.next_run.wrapping_add(1);
        let run =
            ActionRun { id, result_id: control.into(), action_id: action.into(), in_view: true, form, at: self.now };
        result.source = Source::ViewResult { plugin, result_id: control.into() };
        result.actions = vec![ActionSpec::new(action, action)];
        match self.plugins[plugin].run_action(&run) {
            Answer::Now(requests) => self.carry_out(result, requests, None),
            Answer::Later => vec![],
        }
    }

    pub(crate) fn open_settings_at(&mut self, category: Option<String>) -> Vec<Effect> {
        let effects = self.open_settings();
        if let Some(state) = self.settings_state_mut() {
            state.category = state.pages.categories.iter().position(|c| Some(&c.id) == category.as_ref()).unwrap_or(0);
            state.in_page = false;
            self.show_category();
        }
        effects
    }

    pub(crate) fn settings_category_of(&self, plugin: usize) -> Option<String> {
        (plugin != self.settings_plugin).then(|| plugin_category(&self.plugins[plugin].manifest().id))
    }
}
