use std::{collections::HashMap, time::Duration};

use serde::{Deserialize, Serialize};

use crate::{Timestamp, favorites::Favorites, protocol::ResultSpec};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Frecency {
    #[serde(alias = "picks")]
    scores: HashMap<String, DecayingScore>,
    #[serde(default)]
    seen: HashMap<String, Seen>,
    #[serde(default)]
    queries: HashMap<String, Vec<String>>,
    #[serde(default)]
    favorites: Favorites,
    #[serde(default)]
    searches: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Seen {
    pub plugin: String,
    pub result: ResultSpec,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DecayingScore {
    score: f64,
    at: Timestamp,
}

const HALF_LIFE: Duration = Duration::from_secs(7 * 24 * 60 * 60);

const FORGET_BELOW: f64 = 0.01;

const MAX_BOOST: f64 = 0.25;

const HALF_BOOST_AT: f64 = 5.0;

const QUERIES_KEPT: usize = 5;

const SEARCHES_KEPT: usize = 50;

impl DecayingScore {
    pub fn picked(score_before: f64, now: Timestamp) -> Self {
        Self { score: score_before + 1.0, at: now }
    }

    pub fn score_at(&self, now: Timestamp) -> f64 {
        let age = now.since(self.at);
        self.score * 0.5_f64.powf(age.as_secs_f64() / HALF_LIFE.as_secs_f64())
    }
}

impl Frecency {
    pub(crate) fn pick(&mut self, id: &str, query: &str, now: Timestamp) {
        let score = DecayingScore::picked(self.score(id, now), now);
        self.scores.retain(|_, p| p.score_at(now) >= FORGET_BELOW);
        self.scores.insert(id.to_owned(), score);
        self.seen.retain(|id, _| self.scores.contains_key(id));
        self.queries.retain(|id, _| self.scores.contains_key(id));
        let query = normalized(query);
        if !query.is_empty() {
            let queries = self.queries.entry(id.to_owned()).or_default();
            queries.retain(|q| *q != query);
            queries.push(query);
            if queries.len() > QUERIES_KEPT {
                queries.remove(0);
            }
        }
    }

    pub(crate) fn forget_plugin(&mut self, plugin: &str) {
        let start = format!("{plugin}/");
        self.scores.retain(|id, _| !id.starts_with(&start));
        self.seen.retain(|id, _| !id.starts_with(&start));
        self.queries.retain(|id, _| !id.starts_with(&start));
        self.favorites.forget_plugin(&start);
    }

    pub(crate) fn queries(&self, id: &str, now: Timestamp) -> &[String] {
        if self.score(id, now) < FORGET_BELOW {
            return &[];
        }
        self.queries.get(id).map_or(&[], Vec::as_slice)
    }

    pub(crate) fn keep_search(&mut self, text: String) {
        self.searches.retain(|kept| normalized(kept) != normalized(&text));
        self.searches.push(text);
        if self.searches.len() > SEARCHES_KEPT {
            self.searches.remove(0);
        }
    }

    pub(crate) fn searches_newest_first(&self) -> impl Iterator<Item = (usize, &String)> {
        self.searches.iter().rev().enumerate()
    }

    pub(crate) fn favorites(&self) -> &Favorites {
        &self.favorites
    }

    pub(crate) fn favorites_mut(&mut self) -> &mut Favorites {
        &mut self.favorites
    }

    pub(crate) fn see(&mut self, id: &str, seen: Seen) {
        self.seen.insert(id.to_owned(), seen);
    }

    pub(crate) fn seen(&self, id: &str) -> Option<&Seen> {
        self.seen.get(id)
    }

    pub(crate) fn score(&self, id: &str, now: Timestamp) -> f64 {
        self.scores.get(id).map_or(0.0, |p| p.score_at(now))
    }

    pub(crate) fn most_frecent(&self, now: Timestamp) -> Vec<String> {
        let mut ids: Vec<(f64, Timestamp, &String)> = self
            .scores
            .iter()
            .map(|(id, p)| (p.score_at(now), p.at, id))
            .filter(|(score, _, _)| *score >= FORGET_BELOW)
            .collect();
        ids.sort_by(|(a, at_a, id_a), (b, at_b, id_b)| b.total_cmp(a).then(at_b.cmp(at_a)).then(id_a.cmp(id_b)));
        ids.into_iter().map(|(_, _, id)| id.clone()).collect()
    }

    pub(crate) fn boost(&self, id: &str, now: Timestamp) -> f64 {
        let score = self.score(id, now);
        MAX_BOOST * score / (score + HALF_BOOST_AT)
    }
}

pub(crate) fn normalized(query: &str) -> String {
    query.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}
