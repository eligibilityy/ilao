//! Asking Plugins for Root Search Results without ever waiting on a slow one.
//!
//! Each query goes to every Plugin that opted in. Answers that come back at once,
//! or before [`ROOT_SEARCH_DEADLINE`], are ranked together with the Commands; until
//! then the screen keeps what it had, so the list never jumps around mid-query.
//! Answers after the deadline are late: they go below the selection and never move
//! it. A newer query cancels the older one, and answers to it are ignored.

use crate::{
    EMPTY_ROOT_SEARCH_LIMIT, Effect, Launcher, ROOT_SEARCH_DEADLINE, ResultRow, RootResult, Source, Timer,
    protocol::{ActionSpec, QueryId, Ranking, ResultSpec, RootSearchAnswer, RootSearchQuery},
    ranking,
};

/// A query some Plugins still owe an answer.
pub(crate) struct Pending {
    id: QueryId,
    /// Plugins (by index) that said they'd answer later and haven't yet.
    waiting: Vec<usize>,
    /// What has come in so far, while the screen still waits for it.
    gathered: Vec<RootResult>,
    /// What came in has been shown (the deadline passed, or a key was pressed):
    /// answers from now on are late and go below the selection.
    shown: bool,
}

impl Launcher {
    /// Start a new Root Search for the current query, replacing any older one. With
    /// an empty query it shows the recently used Results instead.
    pub(crate) fn search(&mut self) -> Vec<Effect> {
        self.cancel_pending();
        let id = QueryId(self.next_query);
        self.next_query = self.next_query.wrapping_add(1);
        let (candidates, waiting) = self.ask_plugins(id);

        if self.query.is_empty() {
            for &plugin in &waiting {
                self.plugins[plugin].cancel_root_search(id); // no late answers for recents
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

    /// The deadline for `query` has passed: show what came in time.
    pub(crate) fn deadline_passed(&mut self, query: QueryId) {
        if self.pending.as_ref().is_some_and(|p| p.id == query) {
            self.stop_waiting();
        }
    }

    /// Show what has come in so far without waiting for the deadline; answers still
    /// to come are late.
    pub(crate) fn stop_waiting(&mut self) {
        let Some(pending) = self.pending.as_mut().filter(|p| !p.shown) else { return };
        pending.shown = true;
        let gathered = std::mem::take(&mut pending.gathered);
        self.show_ranked(gathered);
    }

    /// A Plugin answered a query it said it would answer later. Answers to a query
    /// that has been replaced, or from a Plugin that owes nothing, are ignored.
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
                self.stop_waiting(); // everyone answered in time: no need to wait out the deadline
            }
        }
        if all_in {
            self.pending = None;
        }
    }

    /// Late Results never move what's at or above the selection, so Enter still runs
    /// what the person is looking at. They're ranked in with everything below it.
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

    /// Fresh Results are in: select the Result to reselect if it's among them. If it
    /// isn't (yet: its Plugin may answer late), select the top rather than leave the
    /// old row number pointing at some other Result.
    fn settle_selection(&mut self) {
        if self.reselect.is_some() && !self.find_reselected() {
            self.selected = 0;
        }
        self.selected = self.selected.min(self.results.len().saturating_sub(1));
    }

    /// Select the Result to reselect if it's on screen now, and stop looking for it.
    fn find_reselected(&mut self) -> bool {
        let Some(id) = &self.reselect else { return false };
        let Some(at) = self.results.iter().position(|r| &r.row.id == id) else { return false };
        self.selected = at;
        self.reselect = None;
        true
    }

    /// The Results an empty Root Search shows: those picked before, most frecent
    /// first. One whose Plugin answered at once shows as it is now, or not at all if
    /// it's gone (an App uninstalled since); one whose Plugin answers later shows as
    /// it was last seen.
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

    /// Tell Plugins still working on the current query to stop.
    pub(crate) fn cancel_pending(&mut self) {
        if let Some(pending) = self.pending.take() {
            for plugin in pending.waiting {
                self.plugins[plugin].cancel_root_search(pending.id);
            }
        }
    }

    /// Every Command, plus whatever the Plugins that opt in to Root Search answer at
    /// once; and which of those Plugins will answer later.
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

    /// A Plugin's Results as Root Search Results.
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

/// A Root Search Result's id: unique across Plugins, stable across queries, and the
/// key for recently used.
fn result_id(plugin_id: &str, id_in_plugin: &str) -> String {
    format!("{plugin_id}/{id_in_plugin}")
}
