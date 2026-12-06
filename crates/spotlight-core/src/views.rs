use std::collections::BTreeMap;

use crate::{
    CommandView, Effect, Form, Key, Launcher, Layout, RootResult, Source, Toast, View,
    form::FormState,
    protocol::{
        CommandMode, CommandSpec, FieldKind, FieldValue, PluginFailure, QueryId, ViewAnswer, ViewQuery, ViewSpec,
    },
    ranking,
};

pub(crate) struct OpenView {
    plugin: usize,
    command_id: String,
    title: String,
    keyword: Option<String>,
    beneath: Beneath,
    list: Vec<RootResult>,
    filtering: bool,
    layout: Layout,
    form: Option<FormState>,
    // Pushed by its Plugin above the Command's own View, such as a Form.
    pushed: bool,
    answered: Option<QueryId>,
    // Gone back to from a View above, so its next answer keeps the selected Result.
    returned_to: bool,
}

impl OpenView {
    pub(crate) fn plugin(&self) -> usize {
        self.plugin
    }
}

struct Beneath {
    query: String,
    selected_id: Option<String>,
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
        let (plugin, command) = (0..self.plugins.len()).find_map(|plugin| {
            let command = self.manifest_of(plugin).commands.into_iter().find(|c| {
                c.mode == CommandMode::View && c.keyword.as_deref().is_some_and(|k| k.eq_ignore_ascii_case(word))
            })?;
            Some((plugin, command))
        })?;
        let keyword = Some(word.to_string());
        Some(self.open_view(plugin, command, keyword, rest.trim_start().to_string(), String::new(), false))
    }

    // The search box may still send text typed before it took in the View's empty query,
    // such as "f r" right after "f ". The Keyword is dropped from it again.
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
        pushed: bool,
    ) -> Vec<Effect> {
        self.cancel_pending();
        let selected_id = self.results.get(self.selected).map(|r| r.row.id.clone());
        let beneath = Beneath { query: beneath_query, selected_id };
        self.views.push(OpenView {
            plugin,
            command_id: command.id,
            title: command.title,
            keyword,
            beneath,
            list: vec![],
            filtering: false,
            layout: Layout::default(),
            form: None,
            pushed,
            answered: None,
            returned_to: false,
        });
        self.results.clear();
        self.set_query(query)
    }

    // Going back abandons a run in progress, so a Form's late answer can't go back again.
    pub(crate) fn go_back(&mut self) -> Vec<Effect> {
        let Some(view) = self.views.pop() else { return vec![] };
        self.abandon_run();
        let still_open = if view.pushed { self.depth() } else { 0 };
        self.plugins[view.plugin].close_view(still_open);
        self.view_query = None;
        self.query = view.beneath.query;
        self.query_revision = self.query_revision.wrapping_add(1);
        self.selected = 0;
        // A View beneath shows what it last showed at once, until its Plugin answers again.
        if let Some(beneath) = self.views.last_mut() {
            beneath.returned_to = true;
            self.show_view_list();
            let id = view.beneath.selected_id.as_deref();
            self.selected = self.results.iter().position(|r| Some(r.row.id.as_str()) == id).unwrap_or(0);
        } else {
            self.reselect = view.beneath.selected_id;
        }
        self.search()
    }

    // A Plugin's own View above its open one, such as a Form, is part of the same Command.
    pub(crate) fn push_view_of(&mut self, plugin: usize) -> Vec<Effect> {
        let Some(top) = self.views.last().filter(|v| v.plugin == plugin) else { return vec![] };
        let command = CommandSpec::new(&top.command_id, &top.title);
        self.open_view(plugin, command, None, String::new(), self.query.clone(), true)
    }

    // The top View's Command has its own View open, plus each pushed above it.
    fn depth(&self) -> usize {
        1 + self.views.iter().rev().take_while(|v| v.pushed).count()
    }

    pub(crate) fn pop_view_of(&mut self, plugin: usize) -> Vec<Effect> {
        if self.views.last().is_none_or(|v| v.plugin != plugin) {
            return vec![];
        }
        self.go_back()
    }

    pub(crate) fn leave_command_views(&mut self) {
        // Closing a Command closes the Views its Plugin pushed above it.
        for view in std::mem::take(&mut self.views) {
            if !view.pushed {
                self.plugins[view.plugin].close_view(0);
            }
        }
        self.view_query = None;
    }

    /// Asks the open View's Plugin for it again, keeping the selected Result, as when going back
    /// to it.
    pub(crate) fn show_view_again(&mut self) {
        if let Some(view) = self.views.last_mut() {
            view.returned_to = true;
            self.search_view();
        }
    }

    pub(crate) fn search_view(&mut self) -> Vec<Effect> {
        let Some(view) = self.views.last() else { return vec![] };
        // A View gone back to may have changed beneath, such as by saving a Form above it.
        if view.filtering && !view.returned_to {
            self.show_view_list();
            return vec![];
        }
        let (plugin, command_id) = (view.plugin, view.command_id.clone());
        let id = QueryId(self.next_query);
        self.next_query = self.next_query.wrapping_add(1);
        self.view_query = Some(id);
        let query = ViewQuery { id, command_id, text: self.query.clone(), at: self.now, depth: self.depth() };
        if let ViewAnswer::Now(list) = self.plugins[plugin].view_results(&query) {
            self.view_list_arrived(id, list);
        }
        vec![]
    }

    // A Plugin may send its View again for the same query, after its state changed. The
    // selected Result then stays selected.
    pub(crate) fn view_results_arrived(&mut self, plugin_id: &str, query: QueryId, list: ViewSpec) {
        if self.answers_open_view(plugin_id, query) {
            self.view_list_arrived(query, list);
        }
    }

    // The View shows nothing until the next query asks for it again.
    pub(crate) fn view_failed(&mut self, plugin_id: &str, query: QueryId, failure: &PluginFailure) {
        if self.answers_open_view(plugin_id, query) {
            let view = self.views.last_mut().expect("an open View");
            (view.list, view.filtering, view.answered) = (vec![], false, None);
            self.results.clear();
            let name = self.plugins[view.plugin].manifest().name;
            self.toast = Some(Toast::failure(&name, failure));
        }
    }

    // A stopped Plugin loses its View, so it is asked to show it again from the start. Its
    // old Results go meanwhile, since their Actions would reach a View that's gone.
    // Views it pushed went with its runtime, so its Command's own View is shown again.
    pub(crate) fn reopen_view_of(&mut self, plugin: usize) {
        while self.views.last().is_some_and(|v| v.plugin == plugin && v.pushed) {
            self.views.pop();
        }
        let Some(view) = self.views.last_mut().filter(|v| v.plugin == plugin) else { return };
        (view.list, view.filtering, view.answered) = (vec![], false, None);
        self.results.clear();
        self.search_view();
    }

    fn answers_open_view(&self, plugin_id: &str, query: QueryId) -> bool {
        let plugin = self.plugin_index(plugin_id);
        self.views.last().is_some_and(|v| Some(v.plugin) == plugin) && self.view_query == Some(query)
    }

    fn view_list_arrived(&mut self, query: QueryId, list: ViewSpec) {
        let plugin = self.views.last().expect("an open View").plugin;
        let mut results = self.plugin_results(plugin, list.results);
        for result in &mut results {
            if let Source::PluginResult { plugin, result_id } = &result.source {
                result.source = Source::ViewResult { plugin: *plugin, result_id: result_id.clone() };
            }
        }
        let view = self.views.last_mut().expect("an open View");
        let again = view.answered == Some(query) || std::mem::take(&mut view.returned_to);
        let (selected_index, selected_id) = (self.selected, self.results.get(self.selected).map(|r| r.row.id.clone()));
        let selected_id = selected_id.filter(|_| again);
        view.answered = Some(query);
        view.filtering = list.filtering;
        view.layout = list.layout;
        view.list = results;
        if let Some(title) = list.title {
            view.title = title;
        }
        match list.form {
            Some(fields) => view.form.get_or_insert_with(FormState::default).drawn(fields),
            None => view.form = None,
        }
        self.show_view_list();
        // If the selected Result is gone (deleted, say), the one that took its place is selected.
        if let Some(id) = selected_id {
            let last = self.results.len().saturating_sub(1);
            self.selected = self.results.iter().position(|r| r.row.id == id).unwrap_or(selected_index.min(last));
        }
    }

    fn show_view_list(&mut self) {
        let view = self.views.last().expect("an open View");
        self.results = if view.filtering {
            let titles = view.list.iter().map(|r| r.row.title.as_str());
            ranking::matching(&self.query, titles).into_iter().map(|i| view.list[i].clone()).collect()
        } else {
            view.list.clone()
        };
        self.selected = 0;
    }

    fn open_form(&mut self) -> Option<&mut FormState> {
        self.views.last_mut().and_then(|v| v.form.as_mut())
    }

    pub(crate) fn in_form(&self) -> bool {
        self.views.last().is_some_and(|v| v.form.is_some())
    }

    pub(crate) fn form_screen(&self) -> Option<Form> {
        self.views.last().and_then(|v| v.form.as_ref()).map(FormState::screen)
    }

    pub(crate) fn form_values(&self) -> Option<BTreeMap<String, FieldValue>> {
        self.views.last().and_then(|v| v.form.as_ref()).map(FormState::values)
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

    // Clicking a FilePicker field opens the file dialog.
    pub(crate) fn field_clicked(&mut self, index: usize) -> Vec<Effect> {
        let Some(form) = self.open_form() else { return vec![] };
        form.focus(index);
        let Some(field) = form.field(index) else { return vec![] };
        let FieldKind::FilePicker { multiple } = field.kind else { return vec![] };
        let field = field.id.clone();
        self.choosing_files = true;
        vec![Effect::ChooseFiles { field, multiple }]
    }

    pub(crate) fn layout(&self) -> Layout {
        self.views.last().map_or(Layout::default(), |v| v.layout)
    }

    // In a Grid, Up and Down move a whole row. Left and Right move only in a Grid, since
    // elsewhere they move the cursor in the search box.
    pub(crate) fn move_selection(&mut self, key: Key) {
        let step = match (self.layout(), key) {
            (Layout::Grid { columns }, Key::Up | Key::Down) => usize::from(columns.max(1)),
            (Layout::Grid { .. }, _) | (_, Key::Up | Key::Down) => 1,
            _ => return,
        };
        let last = self.results.len().saturating_sub(1);
        self.selected = match key {
            Key::Up | Key::Left => self.selected.checked_sub(step).unwrap_or(self.selected),
            _ => (self.selected + step).min(last),
        };
    }

    pub(crate) fn view_screen(&self) -> View {
        let list = self.list_screen();
        match self.views.last() {
            Some(view) => View::Command(CommandView { title: view.title.clone(), list }),
            None => View::RootSearch(list),
        }
    }
}
