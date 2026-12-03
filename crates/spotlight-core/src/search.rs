use crate::{
    EMPTY_ROOT_SEARCH_LIMIT, Effect, Launcher, ROOT_SEARCH_DEADLINE, ResultRow, RootResult, Source, Timer,
    protocol::{ActionSpec, QueryId, Ranking, ResultSpec, RootSearchAnswer, RootSearchQuery},
    ranking,
};

pub(crate) struct Pending {
    id: QueryId,
    waiting: Vec<usize>,
    gathered: Vec<RootResult>,
    shown: bool,
}

impl Launcher {
    pub(crate) fn search(&mut self) -> Vec<Effect> {
        self.cancel_pending();
        let id = QueryId(self.next_query);
        self.next_query = self.next_query.wrapping_add(1);
        let (candidates, waiting) = self.ask_plugins(id);

        if self.query.is_empty() {
            for &plugin in &waiting {
                self.plugins[plugin].cancel_root_search(id);
            }
            self.results = self.remembered_results(&candidates, &waiting);
            self.settle_selection();
            return vec![];
        }
        if waiting.is_empty() {
            self.show_ranked(candidates);
            return vec![];
        }
        self.pending = Some(Pending { id, waiting, gathered: candidates, shown: false });
        vec![Effect::StartTimer { timer: Timer::RootSearchDeadline(id), after: ROOT_SEARCH_DEADLINE }]
    }

    pub(crate) fn deadline_passed(&mut self, query: QueryId) {
        if self.pending.as_ref().is_some_and(|p| p.id == query) {
            self.stop_waiting();
        }
    }

    pub(crate) fn stop_waiting(&mut self) {
        let Some(pending) = self.pending.as_mut().filter(|p| !p.shown) else { return };
        pending.shown = true;
        let gathered = std::mem::take(&mut pending.gathered);
        self.show_ranked(gathered);
    }

    pub(crate) fn answer_arrived(&mut self, plugin_id: &str, query: QueryId, results: Vec<ResultSpec>) {
        let Some(plugin) = self.plugins.iter().position(|p| p.manifest().id == plugin_id) else { return };
        let Some(pending) = self.pending.as_mut().filter(|p| p.id == query) else { return };
        let Some(at) = pending.waiting.iter().position(|&p| p == plugin) else { return };
        pending.waiting.remove(at);
        let (late, all_in) = (pending.shown, pending.waiting.is_empty());

        let arrived = self.plugin_results(plugin, results);
        if late {
            self.insert_below_selection(arrived);
        } else if let Some(pending) = self.pending.as_mut() {
            pending.gathered.extend(arrived);
            if all_in {
                self.stop_waiting();
            }
        }
        if all_in {
            self.pending = None;
        }
    }

    fn insert_below_selection(&mut self, late: Vec<RootResult>) {
        let keep = if self.results.is_empty() { 0 } else { self.selected + 1 };
        let below: Vec<RootResult> = self.results.drain(keep..).chain(late).collect();
        let below = ranking::rank(&self.query, below, &self.frecency, self.now);
        self.results.extend(below);
        self.find_reselected();
    }

    fn show_ranked(&mut self, candidates: Vec<RootResult>) {
        self.results = ranking::rank(&self.query, candidates, &self.frecency, self.now);
        self.settle_selection();
    }

    fn settle_selection(&mut self) {
        if self.reselect.is_some() && !self.find_reselected() {
            self.selected = 0;
        }
        self.selected = self.selected.min(self.results.len().saturating_sub(1));
    }

    fn find_reselected(&mut self) -> bool {
        let Some(id) = &self.reselect else { return false };
        let Some(at) = self.results.iter().position(|r| &r.row.id == id) else { return false };
        self.selected = at;
        self.reselect = None;
        true
    }

    fn remembered_results(&self, candidates: &[RootResult], answering_later: &[usize]) -> Vec<RootResult> {
        let from_a_plugin_answering_later = |r: &&RootResult| matches!(r.source, Source::PluginResult { plugin, .. } if answering_later.contains(&plugin));
        self.frecency
            .most_frecent(self.now)
            .into_iter()
            .filter_map(|id| {
                let current = candidates.iter().find(|c| c.row.id == id);
                current.or_else(|| self.last_seen.get(&id).filter(from_a_plugin_answering_later)).cloned()
            })
            .take(EMPTY_ROOT_SEARCH_LIMIT)
            .collect()
    }

    pub(crate) fn cancel_pending(&mut self) {
        if let Some(pending) = self.pending.take() {
            for plugin in pending.waiting {
                self.plugins[plugin].cancel_root_search(pending.id);
            }
        }
    }

    fn ask_plugins(&mut self, id: QueryId) -> (Vec<RootResult>, Vec<usize>) {
        let query = RootSearchQuery { id, text: self.query.clone(), deadline: ROOT_SEARCH_DEADLINE };
        let mut candidates = vec![];
        let mut waiting = vec![];
        for plugin in 0..self.plugins.len() {
            let manifest = self.plugins[plugin].manifest();
            for c in manifest.commands {
                candidates.push(RootResult {
                    row: ResultRow {
                        id: result_id(&manifest.id, &c.id),
                        title: c.title,
                        subtitle: manifest.name.clone(),
                        icon: None,
                        answer: false,
                    },
                    source: Source::Command { plugin, command_id: c.id },
                    ranking: Ranking::ByTitle,
                    actions: vec![ActionSpec::new("run", "Run Command")],
                });
            }
            if manifest.root_search {
                match self.plugins[plugin].root_search(&query) {
                    RootSearchAnswer::Now(results) => candidates.extend(self.plugin_results(plugin, results)),
                    RootSearchAnswer::Later => waiting.push(plugin),
                }
            }
        }
        (candidates, waiting)
    }

    fn plugin_results(&self, plugin: usize, results: Vec<ResultSpec>) -> Vec<RootResult> {
        let plugin_id = self.plugins[plugin].manifest().id;
        results
            .into_iter()
            .map(|r| RootResult {
                row: ResultRow {
                    id: result_id(&plugin_id, &r.id),
                    title: r.title,
                    subtitle: r.subtitle,
                    icon: r.icon,
                    answer: r.ranking == Ranking::FromQuery,
                },
                source: Source::PluginResult { plugin, result_id: r.id },
                ranking: r.ranking,
                actions: r.actions,
            })
            .collect()
    }
}

fn result_id(plugin_id: &str, id_in_plugin: &str) -> String {
    format!("{plugin_id}/{id_in_plugin}")
}
