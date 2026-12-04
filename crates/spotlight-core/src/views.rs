use crate::{
    CommandView, Effect, Launcher, Source, View,
    protocol::{CommandMode, CommandSpec, QueryId, ResultSpec, ViewAnswer, ViewQuery},
};

pub(crate) struct OpenView {
    plugin: usize,
    command_id: String,
    title: String,
    keyword: Option<String>,
    beneath: Beneath,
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
        self.views.push(OpenView { plugin, command_id: command.id, title: command.title, keyword, beneath });
        self.results.clear();
        self.set_query(query)
    }

    pub(crate) fn go_back(&mut self) -> Vec<Effect> {
        let Some(view) = self.views.pop() else { return vec![] };
        self.view_query = None;
        self.query = view.beneath.query;
        self.query_revision = self.query_revision.wrapping_add(1);
        self.selected = 0;
        self.reselect = view.beneath.selected_id;
        self.search()
    }

    pub(crate) fn leave_command_views(&mut self) {
        self.views.clear();
        self.view_query = None;
    }

    pub(crate) fn search_view(&mut self) -> Vec<Effect> {
        let Some(view) = self.views.last() else { return vec![] };
        let (plugin, command_id) = (view.plugin, view.command_id.clone());
        let id = QueryId(self.next_query);
        self.next_query = self.next_query.wrapping_add(1);
        let query = ViewQuery { id, command_id, text: self.query.clone() };
        match self.plugins[plugin].view_results(&query) {
            ViewAnswer::Now(results) => {
                self.view_query = None;
                self.show_view_results(plugin, results);
            }
            ViewAnswer::Later => self.view_query = Some(id),
        }
        vec![]
    }

    pub(crate) fn view_results_arrived(&mut self, plugin_id: &str, query: QueryId, results: Vec<ResultSpec>) {
        let plugin = self.plugin_index(plugin_id);
        let current = self.views.last().is_some_and(|v| Some(v.plugin) == plugin);
        if current && self.view_query == Some(query) {
            self.view_query = None;
            self.show_view_results(plugin.expect("the open View's Plugin"), results);
        }
    }

    fn show_view_results(&mut self, plugin: usize, results: Vec<ResultSpec>) {
        self.results = self.plugin_results(plugin, results);
        for result in &mut self.results {
            if let Source::PluginResult { plugin, result_id } = &result.source {
                result.source = Source::ViewResult { plugin: *plugin, result_id: result_id.clone() };
            }
        }
        self.selected = 0;
    }

    pub(crate) fn view_screen(&self) -> View {
        let list = self.list_screen();
        match self.views.last() {
            Some(view) => View::Command(CommandView { title: view.title.clone(), list }),
            None => View::RootSearch(list),
        }
    }
}
