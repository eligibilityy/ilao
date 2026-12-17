use std::collections::BTreeMap;

use crate::{
    Accessory, Effect, Launcher, PRIMARY, RECENT_LIMIT, ROOT_SEARCH_DEADLINE, ResultRow, RootResult, Section, Source,
    Symbol, Timer, Toast, icons,
    protocol::{
        ActionSpec, CommandSpec, Manifest, PluginFailure, QueryId, Ranking, ResultSpec, RootSearchAnswer,
        RootSearchQuery,
    },
    ranking,
};

pub(crate) struct Pending {
    id: QueryId,
    waiting: Vec<usize>,
    gathered: Vec<RootResult>,
    shown: bool,
    bang: Option<BangWait>,
}

#[derive(Default, Clone, Copy)]
pub(crate) struct BangWait {
    enter_held: bool,
}

impl Launcher {
    pub(crate) fn search(&mut self) -> Vec<Effect> {
        self.cancel_pending();
        if self.in_command_view() {
            return self.search_view();
        }
        let id = QueryId(self.next_query);
        self.next_query = self.next_query.wrapping_add(1);
        if self.query.starts_with('!')
            && let Some(plugin) = (0..self.plugins.len()).find(|&p| self.manifest_of(p).bangs)
        {
            return self.ask_for_bang(id, plugin);
        }
        let (candidates, waiting) = self.ask_plugins(id);

        if self.query.is_empty() {
            for &plugin in &waiting {
                self.plugins[plugin].cancel_root_search(id);
            }
            self.show_sections(candidates, &waiting);
            self.settle_selection();
            return vec![];
        }
        if waiting.is_empty() {
            self.show_ranked(candidates);
            return vec![];
        }
        self.pending = Some(Pending { id, waiting, gathered: candidates, shown: false, bang: None });
        vec![Effect::StartTimer { timer: Timer::RootSearchDeadline(id), after: ROOT_SEARCH_DEADLINE }]
    }

    fn ask_for_bang(&mut self, id: QueryId, plugin: usize) -> Vec<Effect> {
        let query = RootSearchQuery { id, text: self.query.clone(), deadline: ROOT_SEARCH_DEADLINE, at: self.now };
        match self.plugins[plugin].root_search(&query) {
            RootSearchAnswer::Now(results) => self.show_bang_answer(plugin, results),
            RootSearchAnswer::Later => {
                self.results.clear();
                self.selected = 0;
                let bang = Some(BangWait::default());
                self.pending = Some(Pending { id, waiting: vec![plugin], gathered: vec![], shown: false, bang });
                vec![]
            }
        }
    }

    fn show_bang_answer(&mut self, plugin: usize, results: Vec<ResultSpec>) -> Vec<Effect> {
        self.results = self.plugin_results(plugin, results);
        self.selected = 0;
        vec![]
    }

    pub(crate) fn hold_enter_for_bang(&mut self) -> bool {
        match self.pending.as_mut().and_then(|p| p.bang.as_mut()) {
            Some(wait) => {
                wait.enter_held = true;
                true
            }
            None => false,
        }
    }

    pub(crate) fn deadline_passed(&mut self, query: QueryId) {
        if self.pending.as_ref().is_some_and(|p| p.id == query) {
            self.stop_waiting();
        }
    }

    pub(crate) fn stop_waiting(&mut self) {
        let Some(pending) = self.pending.as_mut().filter(|p| !p.shown && p.bang.is_none()) else { return };
        pending.shown = true;
        let gathered = std::mem::take(&mut pending.gathered);
        self.show_ranked(gathered);
    }

    pub(crate) fn root_search_failed(
        &mut self,
        plugin_id: &str,
        query: QueryId,
        failure: &PluginFailure,
    ) -> Vec<Effect> {
        let plugin = self.plugin_index(plugin_id);
        let enter_held = self.pending.as_ref().is_some_and(|p| {
            p.id == query
                && plugin.is_some_and(|plugin| p.waiting.contains(&plugin))
                && p.bang.is_some_and(|b| b.enter_held)
        });
        if enter_held {
            self.pending = None;
            let name = self.plugins[plugin.expect("a waited-on Plugin")].manifest().name;
            self.toast = Some(Toast::failure(&name, failure));
            return vec![];
        }
        self.answer_arrived(plugin_id, query, vec![])
    }

    pub(crate) fn answer_arrived(&mut self, plugin_id: &str, query: QueryId, results: Vec<ResultSpec>) -> Vec<Effect> {
        let Some(plugin) = self.plugin_index(plugin_id) else { return vec![] };
        let Some(pending) = self.pending.as_mut().filter(|p| p.id == query) else { return vec![] };
        let Some(at) = pending.waiting.iter().position(|&p| p == plugin) else { return vec![] };
        if let Some(BangWait { enter_held }) = pending.bang {
            self.pending = None;
            let mut effects = self.show_bang_answer(plugin, results);
            if enter_held {
                effects.extend(self.run_acted_on(PRIMARY));
            }
            return effects;
        }
        pending.waiting.remove(at);
        let (late, all_in) = (pending.shown, pending.waiting.is_empty());

        let arrived = self.plugin_results(plugin, results);
        let effects = self.refresh_favorites(&arrived);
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
        effects
    }

    fn insert_below_selection(&mut self, late: Vec<RootResult>) {
        let keep = if self.results.is_empty() { 0 } else { self.selected + 1 };
        let (fallbacks, below): (Vec<RootResult>, Vec<RootResult>) =
            self.results.drain(keep..).chain(late).partition(|r| matches!(r.source, Source::Fallback { .. }));
        let below = ranking::rank(&self.query, below, &self.frecency, self.now);
        self.results.extend(below);
        self.results.extend(fallbacks);
        self.find_reselected();
    }

    fn show_ranked(&mut self, candidates: Vec<RootResult>) {
        self.results = ranking::rank(&self.query, candidates, &self.frecency, self.now);
        self.results.extend(self.fallbacks());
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

    fn show_sections(&mut self, candidates: Vec<RootResult>, answering_later: &[usize]) {
        let (up_front, candidates): (Vec<RootResult>, Vec<RootResult>) =
            candidates.into_iter().partition(|c| c.ranking == Ranking::FromQuery);
        let favorites = self.favorite_results(&candidates);
        let recent = self.remembered_results(&candidates, answering_later);
        let shown_above = |c: &RootResult| favorites.iter().chain(&recent).any(|r| r.row.id == c.row.id);
        let (mut commands, mut others): (Vec<RootResult>, Vec<RootResult>) =
            candidates.into_iter().partition(|c| matches!(c.source, Source::Command { .. }));
        commands.retain(|c| !shown_above(c));
        others.retain(|c| !shown_above(c));
        let names: Vec<String> = self.plugins.iter().map(|p| p.manifest().name.to_lowercase()).collect();
        let used = |c: &RootResult| self.frecency.score(&c.row.id, self.now);
        commands.sort_by(|a, b| {
            names[a.source.plugin()]
                .cmp(&names[b.source.plugin()])
                .then(used(b).total_cmp(&used(a)))
                .then(a.row.title.to_lowercase().cmp(&b.row.title.to_lowercase()))
        });
        others.sort_by_cached_key(|c| (c.source.plugin(), c.row.title.to_lowercase()));

        let mut sections = vec![];
        let mut results = vec![];
        let mut add = |title: String, rows: Vec<RootResult>| {
            if !rows.is_empty() {
                sections.push(Section::new(&title, results.len()));
                results.extend(rows);
            }
        };
        let mut up_front = up_front;
        while let Some(plugin) = up_front.first().map(|r| r.source.plugin()) {
            let (theirs, rest) = up_front.into_iter().partition(|r| r.source.plugin() == plugin);
            add(self.manifest_of(plugin).name, theirs);
            up_front = rest;
        }
        add(crate::favorites::FAVORITES.into(), favorites);
        add("Recent".into(), recent);
        add("Commands".into(), commands);
        while let Some(plugin) = others.first().map(|r| r.source.plugin()) {
            let rest =
                others.split_off(others.iter().position(|r| r.source.plugin() != plugin).unwrap_or(others.len()));
            add(self.manifest_of(plugin).name, std::mem::replace(&mut others, rest));
        }
        self.empty_sections = sections;
        self.results = results;
    }

    fn favorite_results(&self, candidates: &[RootResult]) -> Vec<RootResult> {
        let lists_its_own = |plugin: usize| {
            candidates.iter().any(|c| matches!(c.source, Source::PluginResult { plugin: p, .. } if p == plugin))
        };
        let may_show = |plugin: usize| self.manifest_of(plugin).root_search && !lists_its_own(plugin);
        let favorites = self.frecency.favorites();
        let shown = favorites.ids().filter_map(|id| {
            let current = candidates.iter().find(|c| c.row.id == id).cloned();
            current.or_else(|| self.result_from_saved_copy(favorites.saved(id)?, may_show))
        });
        shown.collect()
    }

    fn remembered_results(&self, candidates: &[RootResult], answering_later: &[usize]) -> Vec<RootResult> {
        self.frecency
            .most_frecent(self.now)
            .into_iter()
            .filter(|id| !self.frecency.favorites().contains(id))
            .filter_map(|id| {
                let current = candidates.iter().find(|c| c.row.id == id);
                current.cloned().or_else(|| self.as_last_seen(&id, answering_later))
            })
            .take(RECENT_LIMIT)
            .collect()
    }

    fn as_last_seen(&self, id: &str, answering_later: &[usize]) -> Option<RootResult> {
        self.result_from_saved_copy(self.frecency.seen(id)?, |p| answering_later.contains(&p))
    }

    fn result_from_saved_copy(
        &self,
        copy: &crate::frecency::Seen,
        may_show: impl Fn(usize) -> bool,
    ) -> Option<RootResult> {
        let plugin = self.plugin_index(&copy.plugin).filter(|&p| may_show(p))?;
        self.plugin_results(plugin, vec![copy.result.clone()]).pop()
    }

    #[cfg(feature = "testing")]
    pub(crate) fn awaits_root_search(&self, query: QueryId) -> bool {
        self.pending.as_ref().is_some_and(|p| p.id == query)
    }

    pub(crate) fn plugin_index(&self, id: &str) -> Option<usize> {
        self.plugins.iter().position(|p| p.manifest().id == id)
    }

    pub(crate) fn cancel_pending(&mut self) {
        if let Some(pending) = self.pending.take() {
            for plugin in pending.waiting {
                self.plugins[plugin].cancel_root_search(pending.id);
            }
        }
    }

    fn ask_plugins(&mut self, id: QueryId) -> (Vec<RootResult>, Vec<usize>) {
        let query = RootSearchQuery { id, text: self.query.clone(), deadline: ROOT_SEARCH_DEADLINE, at: self.now };
        let mut candidates = vec![];
        let mut waiting = vec![];
        for plugin in 0..self.plugins.len() {
            let manifest = self.manifest_of(plugin);
            for c in manifest.commands.clone() {
                candidates.push(self.command_result(plugin, &manifest, c));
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

    fn hotkey_keys(&self, command: &str) -> Vec<Accessory> {
        let keys = |hotkey: &str| Accessory::Keys { keys: hotkey.split('+').map(String::from).collect() };
        self.working_hotkey_of(command).map(keys).into_iter().collect()
    }

    pub(crate) fn command_result(&self, plugin: usize, manifest: &Manifest, c: CommandSpec) -> RootResult {
        RootResult {
            row: ResultRow {
                id: result_id(&manifest.id, &c.id),
                title: c.title,
                subtitle: manifest.name.clone(),
                icon: Some(icons::icon_for(manifest, c.icon)),
                done: false,
                answer: false,
                conversion: None,
                keyword: c.keyword.clone(),
                accessories: self.hotkey_keys(&result_id(&manifest.id, &c.id)),
                source: None,
            },
            source: Source::Command { plugin, command_id: c.id },
            ranking: Ranking::ByTitle,
            actions: vec![ActionSpec { confirm: c.confirm, style: c.style, ..run_command() }],
            completion: None,
            detail: None,
            search_terms: c.keyword.into_iter().collect(),
            section: None,
            arguments: BTreeMap::new(),
        }
    }

    fn fallbacks(&self) -> Vec<RootResult> {
        if self.query.trim().is_empty() {
            return vec![];
        }
        let one_word = !self.query.trim().contains(char::is_whitespace);
        let mut fallbacks = vec![];
        for plugin in 0..self.plugins.len() {
            let manifest = self.manifest_of(plugin);
            let offered = manifest.fallbacks.clone().into_iter().filter(|f| one_word || !f.single_word);
            fallbacks.extend(offered.map(|f| RootResult {
                row: ResultRow {
                    id: format!("{}#fallback", result_id(&manifest.id, &f.id)),
                    title: f.title.replace("{query}", &self.query),
                    subtitle: manifest.name.clone(),
                    icon: Some(icons::icon_for(&manifest, f.icon)),
                    done: false,
                    answer: false,
                    conversion: None,
                    keyword: None,
                    accessories: vec![],
                    source: None,
                },
                source: Source::Fallback { plugin, command_id: f.id },
                ranking: Ranking::ByTitle,
                actions: vec![run_command()],
                completion: None,
                detail: None,
                search_terms: vec![],
                section: None,
                arguments: BTreeMap::new(),
            }));
        }
        fallbacks
    }

    pub(crate) fn plugin_results(&self, plugin: usize, results: Vec<ResultSpec>) -> Vec<RootResult> {
        let manifest = self.plugins[plugin].manifest();
        let plugin_id = manifest.id.clone();
        results
            .into_iter()
            .map(|r| RootResult {
                row: ResultRow {
                    id: result_id(&plugin_id, &r.id),
                    title: r.title,
                    subtitle: r.subtitle,
                    icon: Some(icons::icon_for(&manifest, r.icon)),
                    done: r.done,
                    answer: r.answer,
                    conversion: r.conversion,
                    keyword: None,
                    accessories: r.accessories,
                    source: None,
                },
                source: Source::PluginResult { plugin, result_id: r.id },
                ranking: r.ranking,
                actions: r.actions,
                completion: r.completion,
                detail: r.detail,
                search_terms: r.search_terms,
                section: r.section,
                arguments: BTreeMap::new(),
            })
            .collect()
    }
}

fn run_command() -> ActionSpec {
    ActionSpec::new("run", "Run Command").with_icon(Symbol::Play)
}

pub(crate) fn result_id(plugin_id: &str, id_in_plugin: &str) -> String {
    format!("{plugin_id}/{id_in_plugin}")
}
