use std::{collections::BTreeMap, ops::Range, sync::Arc};

use crate::{
    CommandView, Effect, Form, Key, Launcher, Layout, PRIMARY, RootResult, Section, Shelves, ShelvesScreen, Source,
    Theme, Timer, Toast, View,
    actions::{BUSY_AFTER, Confirming},
    arguments::TypedArguments,
    dropdown::ViewDropdown,
    form::FormState,
    protocol::{
        CommandMode, CommandSpec, FieldKind, FieldValue, PluginFailure, QueryId, ResultSpec, ViewAnswer, ViewQuery,
        ViewSpec,
    },
    ranking,
    required_settings::Asking,
    settings_pages::SettingsState,
};

pub(crate) struct OpenView {
    pub(crate) plugin: usize,
    command_id: String,
    title: String,
    keyword: Option<String>,
    beneath: Beneath,
    list: Vec<RootResult>,
    filtering: bool,
    loading: bool,
    may_find_more: bool,
    empty: Option<RootResult>,
    placeholder: Option<String>,
    pub(crate) dropdown: Option<ViewDropdown>,
    layout: Layout,
    pub(crate) form: Option<FormState>,
    pub(crate) settings: Option<SettingsState>,
    pub(crate) asking: Option<Asking>,
    pub(crate) shelves: Option<Shelves>,
    selected_text: Option<Arc<str>>,
    pushed: Option<u32>,
    answered: Option<QueryId>,
    typed: Option<QueryId>,
    enter_held: bool,
    returned_to: bool,
    stays_on_top: bool,
}

impl OpenView {
    fn new(plugin: usize, command: CommandSpec, beneath: Beneath) -> Self {
        Self {
            plugin,
            command_id: command.id,
            title: command.title,
            keyword: None,
            beneath,
            list: vec![],
            filtering: false,
            loading: false,
            may_find_more: true,
            empty: None,
            placeholder: None,
            dropdown: None,
            layout: Layout::default(),
            form: None,
            settings: None,
            asking: None,
            shelves: None,
            selected_text: None,
            pushed: None,
            answered: None,
            typed: None,
            enter_held: false,
            returned_to: false,
            stays_on_top: false,
        }
    }

    pub(crate) fn plugin(&self) -> usize {
        self.plugin
    }

    pub(crate) fn command_id(&self) -> &str {
        &self.command_id
    }

    fn clear(&mut self) {
        self.list.clear();
        self.empty = None;
        self.dropdown = None;
        (self.filtering, self.loading, self.may_find_more, self.answered) = (false, false, true, None);
        (self.typed, self.enter_held) = (None, false);
    }
}

pub(crate) struct LoadingBar {
    id: u32,
    shown: bool,
}

struct Beneath {
    query: String,
    selected_id: Option<String>,
    arguments: Option<TypedArguments>,
}

impl Launcher {
    pub(crate) fn in_command_view(&self) -> bool {
        !self.views.is_empty()
    }

    pub(crate) fn view_command(&self, plugin: usize, command_id: &str) -> Option<CommandSpec> {
        let manifest = self.manifest_of(plugin);
        manifest.commands.into_iter().find(|c| c.id == command_id && c.mode == CommandMode::View)
    }

    pub(crate) fn open_by_keyword(&mut self, text: &str) -> Option<Vec<Effect>> {
        if self.in_command_view() {
            return None;
        }
        let (word, rest) = text.split_once(' ')?;
        let Some((plugin, command)) = self.command_by_keyword(word, |c| c.mode == CommandMode::View) else {
            return self.jump_by_keyword(word, rest.trim_start());
        };
        if let Some(effects) = self.ask_before_keyword(plugin, &command, text) {
            return Some(effects);
        }
        let keyword = Some(word.to_string());
        Some(self.open_view(plugin, command, keyword, rest.trim_start().to_string(), String::new(), None))
    }

    pub(crate) fn command_by_keyword(
        &self,
        word: &str,
        may_open: impl Fn(&CommandSpec) -> bool,
    ) -> Option<(usize, CommandSpec)> {
        let has_keyword = |c: &CommandSpec| c.keyword.as_deref().is_some_and(|k| k.eq_ignore_ascii_case(word));
        (0..self.plugins.len()).find_map(|plugin| {
            let mut commands = self.manifest_of(plugin).commands.into_iter();
            commands.find(|c| has_keyword(c) && may_open(c)).map(|command| (plugin, command))
        })
    }

    pub(crate) fn without_keyword(&self, text: String) -> (String, bool) {
        let keyword = self.views.last().and_then(|v| v.keyword.as_deref());
        let rest = keyword.and_then(|keyword| {
            let (word, rest) = text.split_once(' ')?;
            word.eq_ignore_ascii_case(keyword).then(|| rest.trim_start().to_string())
        });
        match rest {
            Some(rest) => (rest, true),
            None => (text, false),
        }
    }

    pub(crate) fn open_view(
        &mut self,
        plugin: usize,
        command: CommandSpec,
        keyword: Option<String>,
        query: String,
        beneath_query: String,
        pushed: Option<u32>,
    ) -> Vec<Effect> {
        let view = OpenView { keyword, pushed, ..OpenView::new(plugin, command, self.beneath(beneath_query)) };
        self.put_on_top(view, query)
    }

    pub(crate) fn open_view_with_selected_text(
        &mut self,
        plugin: usize,
        command: CommandSpec,
        selected_text: Option<Arc<str>>,
        beneath_query: String,
    ) -> Vec<Effect> {
        let view = OpenView { selected_text, ..OpenView::new(plugin, command, self.beneath(beneath_query)) };
        self.put_on_top(view, String::new())
    }

    pub(crate) fn open_asking(
        &mut self,
        plugin: usize,
        command: CommandSpec,
        asking: Asking,
        beneath_query: String,
    ) -> Vec<Effect> {
        let beneath = Beneath { arguments: self.arguments.take(), ..self.beneath(beneath_query) };
        let view = OpenView { asking: Some(asking), ..OpenView::new(plugin, command, beneath) };
        self.put_on_top(view, String::new())
    }

    fn beneath(&self, query: String) -> Beneath {
        let selected = || self.results.get(self.selected).map(|r| r.row.id.clone());
        Beneath { query, selected_id: self.reselect.clone().or_else(selected), arguments: None }
    }

    fn put_on_top(&mut self, view: OpenView, query: String) -> Vec<Effect> {
        self.cancel_pending();
        self.close_dropdown();
        self.views.push(view);
        self.results.clear();
        let mut effects = self.set_query(query);
        if self.shelves().is_some() {
            effects.extend(self.store_opened());
        }
        effects
    }

    pub(crate) fn go_back(&mut self) -> Vec<Effect> {
        let Some(view) = self.views.pop() else { return vec![] };
        self.abandon_run();
        self.stop_asking_to_discard();
        if view.asking.is_none() {
            let still_open = if view.pushed.is_some() { 1 + self.pushed().len() } else { 0 };
            self.plugins[view.plugin].close_view(still_open);
        }
        self.view_query = None;
        self.query = view.beneath.query;
        self.query_revision = self.query_revision.wrapping_add(1);
        self.selected = 0;
        if let Some(beneath) = self.views.last_mut() {
            beneath.returned_to = true;
            self.show_view_list();
            let id = view.beneath.selected_id.as_deref();
            self.selected = self.results.iter().position(|r| Some(r.row.id.as_str()) == id).unwrap_or(0);
        } else {
            self.reselect = view.beneath.selected_id;
            self.arguments = view.beneath.arguments;
        }
        let mut effects = self.search();
        if view.asking.is_some_and(|a| a.hides_after) && self.visible {
            effects.extend(self.hide(true));
        }
        effects
    }

    pub(crate) fn leave_for_root_search(&mut self) -> Vec<Effect> {
        let panel_was_open = self.action_panel.take().is_some();
        self.close_dropdown();
        if !self.in_command_view() {
            return if panel_was_open { vec![] } else { self.hide(true) };
        }
        if self.has_unsaved_form() {
            self.confirming = Some(Confirming::Discard { to_root_search: true });
            return vec![];
        }
        self.back_to_root_search()
    }

    pub(crate) fn back_to_root_search(&mut self) -> Vec<Effect> {
        let hides_after = self.views.iter().any(|v| v.asking.as_ref().is_some_and(|a| a.hides_after));
        self.abandon_run();
        self.stop_asking_to_discard();
        let Some(first) = self.views.first_mut() else { return vec![] };
        let query = std::mem::take(&mut first.beneath.query);
        let selected_id = first.beneath.selected_id.take();
        self.leave_command_views();
        self.query = query;
        self.query_revision = self.query_revision.wrapping_add(1);
        self.selected = 0;
        self.reselect = selected_id;
        let mut effects = self.search();
        if hides_after && self.visible {
            effects.extend(self.hide(true));
        }
        effects
    }

    pub(crate) fn has_unsaved_form(&self) -> bool {
        let forms = self.views.iter().filter(|v| v.asking.is_none()).filter_map(|v| v.form.as_ref());
        forms.into_iter().any(FormState::has_unsaved)
    }

    pub(crate) fn leave_view(&mut self) -> Vec<Effect> {
        let top = self.views.last().filter(|v| v.asking.is_none());
        if top.and_then(|v| v.form.as_ref()).is_some_and(FormState::has_unsaved) {
            self.confirming = Some(Confirming::Discard { to_root_search: false });
            return vec![];
        }
        self.go_back()
    }

    pub(crate) fn ask_before_losing_form(&mut self) -> Option<Vec<Effect>> {
        if !self.has_unsaved_form() {
            return None;
        }
        let effects = if self.visible { vec![] } else { self.show() };
        self.action_panel = None;
        self.confirming = Some(Confirming::Discard { to_root_search: false });
        Some(effects)
    }

    fn stop_asking_to_discard(&mut self) {
        self.confirming.take_if(|c| matches!(c, Confirming::Discard { .. }));
    }

    pub(crate) fn submitting_form(&mut self, being_submitted: bool) {
        if let Some(form) = self.open_form() {
            form.submitting(being_submitted);
        }
    }

    pub(crate) fn push_view_of(&mut self, plugin: usize, id: u32) -> Vec<Effect> {
        let Some(top) = self.views.last().filter(|v| v.plugin == plugin) else { return vec![] };
        let command = CommandSpec::new(&top.command_id, &top.title);
        self.open_view(plugin, command, None, String::new(), self.query.clone(), Some(id))
    }

    fn pushed(&self) -> Vec<u32> {
        let mut pushed: Vec<u32> = self.views.iter().rev().map_while(|v| v.pushed).collect();
        pushed.reverse();
        pushed
    }

    pub(crate) fn pop_view_of(&mut self, plugin: usize) -> Vec<Effect> {
        if self.views.last().is_none_or(|v| v.plugin != plugin) {
            return vec![];
        }
        self.go_back()
    }

    pub(crate) fn leave_command_views(&mut self) {
        for view in std::mem::take(&mut self.views) {
            if view.pushed.is_none() && view.asking.is_none() {
                self.plugins[view.plugin].close_view(0);
            }
        }
        self.view_query = None;
    }

    pub(crate) fn show_view_again(&mut self) {
        if let Some(view) = self.views.last_mut() {
            view.returned_to = true;
            self.search_view();
        }
    }

    pub(crate) fn search_view(&mut self) -> Vec<Effect> {
        if let Some(list) = self.asking_form() {
            self.view_query = None;
            let id = QueryId(self.next_query);
            self.next_query = self.next_query.wrapping_add(1);
            self.view_list_arrived(id, list);
            return vec![];
        }
        let Some(view) = self.views.last_mut() else { return vec![] };
        if view.filtering && !view.returned_to {
            view.may_find_more = view.loading;
            self.show_view_list();
            return vec![];
        }
        let (plugin, command_id, selected_text) = (view.plugin, view.command_id.clone(), view.selected_text.clone());
        let id = QueryId(self.next_query);
        self.next_query = self.next_query.wrapping_add(1);
        self.view_query = Some(id);
        let (text, pushed) = (self.query.clone(), self.pushed());
        let query = ViewQuery { id, command_id, text, at: self.now, pushed, selected_text };
        if let ViewAnswer::Now(list) = self.plugins[plugin].view_results(&query) {
            self.view_list_arrived(id, list);
        }
        vec![]
    }

    pub(crate) fn view_results_arrived(&mut self, plugin_id: &str, query: QueryId, list: ViewSpec) -> Vec<Effect> {
        if !self.answers_open_view(plugin_id, query) {
            return vec![];
        }
        self.view_list_arrived(query, list);
        let view = self.views.last_mut().expect("an open View");
        view.typed = None;
        if std::mem::take(&mut view.enter_held) { self.run_acted_on(PRIMARY) } else { vec![] }
    }

    pub(crate) fn typed_in_view(&mut self) {
        let query = self.view_query;
        if let Some(view) = self.views.last_mut() {
            view.typed = query.filter(|_| view.answered != query);
        }
    }

    pub(crate) fn hold_enter_for_view(&mut self) -> bool {
        let Some(view) = self.views.last_mut().filter(|v| v.typed.is_some()) else { return false };
        view.enter_held = true;
        true
    }

    pub(crate) fn forget_held_enter(&mut self) {
        if let Some(view) = self.views.last_mut() {
            view.enter_held = false;
        }
    }

    pub(crate) fn view_failed(&mut self, plugin_id: &str, query: QueryId, failure: &PluginFailure) {
        if self.answers_open_view(plugin_id, query) {
            let view = self.views.last_mut().expect("an open View");
            view.clear();
            self.results.clear();
            let name = self.plugins[view.plugin].manifest().name;
            self.toast = Some(Toast::failure(&name, failure));
        }
    }

    pub(crate) fn redraw_failed(&mut self, plugin_id: &str, query: QueryId, failure: &PluginFailure) {
        if self.visible && self.answers_open_view(plugin_id, query) {
            let plugin = self.views.last().expect("an open View").plugin;
            self.toast = Some(Toast::failure(&self.plugins[plugin].manifest().name, failure));
        }
    }

    pub(crate) fn forget_typed_passwords(&mut self) {
        for view in &mut self.views {
            if let Some(form) = &mut view.form {
                form.forget_passwords();
            }
            if let Some(settings) = &mut view.settings {
                settings.stop_editing_password();
            }
        }
    }

    pub(crate) fn reopen_view_of(&mut self, plugin: usize) {
        while self.views.last().is_some_and(|v| v.plugin == plugin && v.pushed.is_some()) {
            self.views.pop();
        }
        let Some(view) = self.views.last_mut().filter(|v| v.plugin == plugin) else { return };
        view.clear();
        self.results.clear();
        self.stop_asking_to_discard();
        self.search_view();
    }

    #[cfg(feature = "testing")]
    pub(crate) fn awaits_a_plugin(&self) -> bool {
        let view_unanswered =
            self.views.last().is_some_and(|v| self.view_query.is_some() && v.answered != self.view_query);
        view_unanswered || self.pending.is_some() || self.running.is_some() || !self.finishing_in_background.is_empty()
    }

    fn answers_open_view(&self, plugin_id: &str, query: QueryId) -> bool {
        let plugin = self.plugin_index(plugin_id);
        self.views.last().is_some_and(|v| Some(v.plugin) == plugin) && self.view_query == Some(query)
    }

    fn view_list_arrived(&mut self, query: QueryId, list: ViewSpec) {
        let plugin = self.views.last().expect("an open View").plugin;
        let results = self.view_results(plugin, list.results);
        let empty = list.empty.and_then(|empty| self.view_results(plugin, vec![empty]).pop());
        let view = self.views.last_mut().expect("an open View");
        let chose = view.dropdown.as_ref().zip(list.dropdown.as_ref()).is_some_and(|(b, now)| b.value() != now.value);
        view.stays_on_top |= chose;
        let again = (view.answered == Some(query) || std::mem::take(&mut view.returned_to)) && !view.stays_on_top;
        let (selected_index, selected_id) = (self.selected, self.results.get(self.selected).map(|r| r.row.id.clone()));
        let selected_id = selected_id.filter(|_| again);
        let search_text = list.search_text.filter(|_| view.answered.is_none() && self.query.is_empty());
        if let Some(text) = search_text {
            self.query = text;
            self.query_revision = self.query_revision.wrapping_add(1);
        }
        view.answered = Some(query);
        view.filtering = list.filtering;
        view.loading = list.loading.unwrap_or(false);
        view.may_find_more = view.loading || self.query.is_empty();
        view.empty = empty;
        view.placeholder = list.placeholder;
        view.dropdown = ViewDropdown::redrawn(view.dropdown.take(), list.dropdown);
        view.layout = list.layout;
        view.shelves = list.shelves;
        view.list = results;
        if let Some(title) = list.title {
            view.title = title;
        }
        match list.form {
            Some(fields) => view.form.get_or_insert_with(FormState::default).drawn(fields),
            None => view.form = None,
        }
        match (list.settings, view.settings.as_mut()) {
            (Some(pages), Some(state)) => state.redrawn(pages),
            (Some(pages), None) => view.settings = Some(SettingsState::new(pages)),
            (None, _) => view.settings = None,
        }
        self.show_view_list();
        if let Some(id) = selected_id {
            let last = self.results.len().saturating_sub(1);
            self.selected = self.results.iter().position(|r| r.row.id == id).unwrap_or(selected_index.min(last));
        }
    }

    pub(crate) fn selection_moves_freely(&mut self) {
        if let Some(view) = self.views.last_mut() {
            view.stays_on_top = false;
        }
    }

    fn view_results(&self, plugin: usize, results: Vec<ResultSpec>) -> Vec<RootResult> {
        let mut results = self.plugin_results(plugin, results);
        for result in &mut results {
            if let Source::PluginResult { plugin, result_id } = &result.source {
                result.source = Source::ViewResult { plugin: *plugin, result_id: result_id.clone() };
            }
        }
        results
    }

    pub(crate) fn empty_result(&self) -> Option<&RootResult> {
        let view = self.views.last().filter(|v| self.results.is_empty() && !v.loading)?;
        view.empty.as_ref()
    }

    pub(crate) fn selected_result(&self) -> Option<&RootResult> {
        self.results.get(self.selected).or_else(|| self.empty_result())
    }

    pub(crate) fn shelves(&self) -> Option<&Shelves> {
        self.views.last()?.shelves.as_ref()
    }

    pub(crate) fn shelves_screen(&self) -> Option<ShelvesScreen> {
        let shelves = self.shelves()?;
        let colors = |r: &RootResult| self.shelved_theme(shelves, r).map(|t| t.colors.clone());
        Some(ShelvesScreen { previews: self.results.iter().map(colors).collect(), notice: shelves.notice.clone() })
    }

    fn shelved_theme<'a>(&self, shelves: &'a Shelves, result: &RootResult) -> Option<&'a Theme> {
        let Source::ViewResult { result_id, .. } = &result.source else { return None };
        shelves.themes.get(result_id)
    }

    pub(crate) fn theme_tried_on(&self) -> Option<Theme> {
        let shelves = self.shelves().filter(|s| s.tries_on && self.visible)?;
        self.shelved_theme(shelves, self.results.get(self.selected)?).cloned()
    }

    pub(crate) fn placeholder(&self) -> Option<String> {
        self.views.last().and_then(|v| v.placeholder.clone())
    }

    pub(crate) fn follow_loading(&mut self) -> Option<Effect> {
        if !self.views.last().is_some_and(|v| v.loading) {
            self.loading_bar = None;
            return None;
        }
        if self.loading_bar.is_some() {
            return None;
        }
        let id = self.next_loading;
        self.next_loading = id.wrapping_add(1);
        self.loading_bar = Some(LoadingBar { id, shown: false });
        Some(Effect::StartTimer { timer: Timer::Loading(id), after: BUSY_AFTER })
    }

    pub(crate) fn loading_timer_fired(&mut self, id: u32) {
        if let Some(bar) = self.loading_bar.as_mut().filter(|bar| bar.id == id) {
            bar.shown = true;
        }
    }

    pub(crate) fn shows_loading(&self) -> bool {
        self.loading_bar.as_ref().is_some_and(|bar| bar.shown)
    }

    pub(crate) fn may_find_more(&self) -> bool {
        self.views.last().is_some_and(|v| v.may_find_more)
    }

    fn show_view_list(&mut self) {
        let view = self.views.last().expect("an open View");
        if view.settings.is_some() {
            self.results = self.settings_results(view.plugin);
            self.selected = 0;
            return;
        }
        self.results = if view.filtering {
            let items = view.list.iter().map(|r| (r.row.title.as_str(), r.search_terms.as_slice()));
            let mut found = ranking::matching(&self.query, items);
            let sections = section_of_each(&view.list);
            found.sort_by_key(|&i| sections[i]);
            found.into_iter().map(|i| view.list[i].clone()).collect()
        } else {
            view.list.clone()
        };
        self.selected = 0;
    }

    pub(crate) fn open_form(&mut self) -> Option<&mut FormState> {
        self.views.last_mut().and_then(|v| v.form.as_mut())
    }

    pub(crate) fn in_form(&self) -> bool {
        self.views.last().is_some_and(|v| v.form.is_some())
    }

    pub(crate) fn form_screen(&self) -> Option<Form> {
        self.shown_form().map(FormState::screen)
    }

    pub(crate) fn shown_form(&self) -> Option<&FormState> {
        let view = self.views.last()?;
        let editing = view.settings.as_ref().and_then(|s| s.editing()).filter(|_| self.query.is_empty());
        editing.or(view.form.as_ref())
    }

    pub(crate) fn shown_form_mut(&mut self) -> Option<&mut FormState> {
        let in_page = self.query.is_empty();
        let view = self.views.last_mut()?;
        let editing = view.settings.as_mut().and_then(|s| s.editing_mut()).filter(|_| in_page);
        editing.or(view.form.as_mut())
    }

    pub(crate) fn form_values(&self) -> Option<BTreeMap<String, FieldValue>> {
        self.views.last().and_then(|v| v.form.as_ref()).map(FormState::values)
    }

    pub(crate) fn form_refuses(&self) -> bool {
        self.views.last().and_then(|v| v.form.as_ref()).is_some_and(FormState::refuses)
    }

    pub(crate) fn refuse_form(&mut self, problems: BTreeMap<String, String>) {
        if let Some(form) = self.open_form() {
            form.refuse(problems);
        }
    }

    pub(crate) fn change_field(&mut self, id: &str, value: FieldValue) {
        if let Some(form) = self.open_form() {
            form.change(id, value);
        }
    }

    pub(crate) fn focus_next_field(&mut self) {
        if let Some(form) = self.open_form() {
            form.focus_next();
        }
    }

    pub(crate) fn focus_previous_field(&mut self) {
        if let Some(form) = self.open_form() {
            form.focus_previous();
        }
    }

    pub(crate) fn field_clicked(&mut self, index: usize) -> Vec<Effect> {
        let Some(form) = self.open_form() else { return vec![] };
        form.focus(index);
        let Some(field) = form.field(index) else { return vec![] };
        if matches!(field.kind, FieldKind::Dropdown { .. }) {
            self.toggle_dropdown();
            return vec![];
        }
        let FieldKind::FilePicker { multiple, folders } = field.kind else { return vec![] };
        let field = field.id.clone();
        self.choosing_files = true;
        vec![Effect::ChooseFiles { field, multiple, folders }]
    }

    pub(crate) fn layout(&self) -> Layout {
        self.views.last().map_or(Layout::default(), |v| v.layout)
    }

    pub(crate) fn move_selection(&mut self, key: Key) {
        let last = self.results.len().saturating_sub(1);
        self.selected = match (self.layout(), key) {
            (Layout::Grid { columns }, Key::Up | Key::Down) => self.in_next_grid_row(usize::from(columns.max(1)), key),
            (_, Key::Up) | (Layout::Grid { .. }, Key::Left) => self.selected.saturating_sub(1),
            (_, Key::Down) | (Layout::Grid { .. }, Key::Right) => (self.selected + 1).min(last),
            _ => return,
        };
    }

    pub(crate) fn page_in_grid(&mut self, columns: usize, key: Key, rows: usize) {
        for _ in 0..rows {
            let in_last_row = self.grid_row(columns, self.selected).end >= self.results.len();
            if key == Key::Down && in_last_row {
                return;
            }
            self.selected = self.in_next_grid_row(columns, key);
        }
    }

    fn grid_row(&self, columns: usize, at: usize) -> Range<usize> {
        let sections = section_of_each(&self.results);
        let start = sections.partition_point(|&s| s < sections[at]);
        let end = sections.partition_point(|&s| s <= sections[at]);
        let first = at - (at - start) % columns;
        first..(first + columns).min(end)
    }

    fn in_next_grid_row(&self, columns: usize, key: Key) -> usize {
        let row_of = |at: usize| self.grid_row(columns, at);
        if self.results.is_empty() {
            return 0;
        }
        let row = row_of(self.selected);
        let next = match key {
            Key::Up if row.start == 0 => return self.selected,
            Key::Up => row_of(row.start - 1),
            _ if row.end == self.results.len() => return row.end - 1,
            _ => row_of(row.end),
        };
        (next.start + self.selected - row.start).min(next.end - 1)
    }

    pub(crate) fn sections(&self, results: usize) -> Vec<Section> {
        if results == 0 {
            return vec![];
        }
        match self.views.last() {
            Some(view) if self.results.iter().chain(&view.list).any(|r| r.section.is_some()) => {
                headings(self.results.iter().map(section_title))
            }
            Some(view) if matches!(view.layout, Layout::Grid { .. }) => vec![],
            Some(view) => vec![Section::new(&view.title, 0)],
            None if self.query.is_empty() => self.empty_sections.clone(),
            None => vec![Section::new("Results", 0)],
        }
    }

    pub(crate) fn view_screen(&self) -> View {
        let list = self.list_screen();
        match self.views.last() {
            Some(view) => View::Command(CommandView { title: view.title.clone(), list }),
            None => View::RootSearch(list),
        }
    }
}

pub(crate) fn headings<'a>(titles: impl Iterator<Item = &'a str>) -> Vec<Section> {
    let mut above = None;
    let starts = titles.enumerate().filter(|&(_, title)| above.replace(title) != Some(title));
    starts.map(|(at, title)| Section::new(title, at)).collect()
}

fn section_title(result: &RootResult) -> &str {
    result.section.as_deref().unwrap_or_default()
}

fn section_of_each(results: &[RootResult]) -> Vec<usize> {
    let mut section = 0;
    let starts_one = |at: usize| at > 0 && section_title(&results[at]) != section_title(&results[at - 1]);
    let each = (0..results.len()).map(|at| {
        section += usize::from(starts_one(at));
        section
    });
    each.collect()
}
