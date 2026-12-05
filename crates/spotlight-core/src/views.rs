use crate::{
    CommandView, Effect, Key, Launcher, Layout, RootResult, Source, Toast, View,
    protocol::{CommandMode, CommandSpec, PluginFailure, QueryId, ViewAnswer, ViewQuery, ViewSpec},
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
    answered: Option<QueryId>,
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
        let manifest = self.plugins[plugin].manifest();
        manifest.commands.into_iter().find(|c| c.id == command_id && c.mode == CommandMode::View)
    }

    pub(crate) fn open_by_keyword(&mut self, text: &str) -> Option<Vec<Effect>> {
        if self.in_command_view() {
            return None;
        }
        let (word, rest) = text.split_once(' ')?;
        let (plugin, command) = self.plugins.iter().enumerate().find_map(|(plugin, p)| {
            let command = p.manifest().commands.into_iter().find(|c| {
                c.mode == CommandMode::View && c.keyword.as_deref().is_some_and(|k| k.eq_ignore_ascii_case(word))
            })?;
            Some((plugin, command))
        })?;
        let keyword = Some(word.to_string());
        Some(self.open_view(plugin, command, keyword, rest.trim_start().to_string(), String::new()))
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
            answered: None,
        });
        self.results.clear();
        self.set_query(query)
    }

    pub(crate) fn go_back(&mut self) -> Vec<Effect> {
        let Some(view) = self.views.pop() else { return vec![] };
        self.plugins[view.plugin].close_view();
        self.view_query = None;
        self.query = view.beneath.query;
        self.query_revision = self.query_revision.wrapping_add(1);
        self.selected = 0;
        self.reselect = view.beneath.selected_id;
        self.search()
    }

    pub(crate) fn leave_command_views(&mut self) {
        for view in std::mem::take(&mut self.views) {
            self.plugins[view.plugin].close_view();
        }
        self.view_query = None;
    }

    pub(crate) fn search_view(&mut self) -> Vec<Effect> {
        let Some(view) = self.views.last() else { return vec![] };
        if view.filtering {
            self.show_view_list();
            return vec![];
        }
        let (plugin, command_id) = (view.plugin, view.command_id.clone());
        let id = QueryId(self.next_query);
        self.next_query = self.next_query.wrapping_add(1);
        self.view_query = Some(id);
        let query = ViewQuery { id, command_id, text: self.query.clone(), at: self.now };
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
    pub(crate) fn reopen_view_of(&mut self, plugin: usize) {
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
        let again = view.answered == Some(query);
        let (selected_index, selected_id) = (self.selected, self.results.get(self.selected).map(|r| r.row.id.clone()));
        let selected_id = selected_id.filter(|_| again);
        view.answered = Some(query);
        view.filtering = list.filtering;
        view.layout = list.layout;
        view.list = results;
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
