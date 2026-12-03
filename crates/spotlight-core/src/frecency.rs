use std::{collections::HashMap, time::Duration};

use serde::{Deserialize, Serialize};

use crate::{Timestamp, protocol::ResultSpec};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Frecency {
    #[serde(alias = "picks")]
    scores: HashMap<String, DecayingScore>,
    #[serde(default)]
    seen: HashMap<String, Seen>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Seen {
    pub plugin: String,
    pub result: ResultSpec,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
struct DecayingScore {
    score: f64,
    at: Timestamp,
}

const HALF_LIFE: Duration = Duration::from_secs(7 * 24 * 60 * 60);

const FORGET_BELOW: f64 = 0.01;

const MAX_BOOST: f64 = 0.25;

const HALF_BOOST_AT: f64 = 5.0;

impl DecayingScore {
    fn score_at(&self, now: Timestamp) -> f64 {
        let age = now.since(self.at);
        self.score * 0.5_f64.powf(age.as_secs_f64() / HALF_LIFE.as_secs_f64())
    }
}

impl Frecency {
    pub(crate) fn pick(&mut self, id: &str, now: Timestamp) {
        let score = self.score(id, now) + 1.0;
        self.scores.retain(|_, p| p.score_at(now) >= FORGET_BELOW);
        self.scores.insert(id.to_owned(), DecayingScore { score, at: now });
        self.seen.retain(|id, _| self.scores.contains_key(id));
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
