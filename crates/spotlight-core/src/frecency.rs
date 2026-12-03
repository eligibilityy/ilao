//! Frecency: how often and how recently the person picked each Root Search Result.
//! Stored by the launcher, not by Plugins, so it works the same for every Plugin.

use std::{collections::HashMap, time::Duration};

use serde::{Deserialize, Serialize};

use crate::Timestamp;

/// Frecency for every Result the person has picked, by Result id. The Shell saves it
/// to app data when asked ([`crate::Effect::SaveFrecency`]) and hands it back to
/// [`crate::Launcher::new`] on the next start.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Frecency {
    #[serde(alias = "picks")] // its name in the first build that saved it
    scores: HashMap<String, DecayingScore>,
}

/// One Result's picks, folded into a single number: each pick adds 1, and the total
/// halves every [`HALF_LIFE`]. Ten picks two months ago count for less than one
/// today.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
struct DecayingScore {
    score: f64,
    /// When `score` was last brought up to date.
    at: Timestamp,
}

/// How long it takes a pick to count half as much.
const HALF_LIFE: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// Below this score a Result is forgotten: about 7 weeks after a single pick, or 10
/// weeks after a pick a day for a month. Keeps the saved file from growing forever
/// (every copied calculator answer is a Result of its own).
const FORGET_BELOW: f64 = 0.01;

/// The most a favorite's match score is boosted: by a quarter. A favorite overtakes
/// a match up to a quarter better, never a much better one ("paint" still finds
/// Paint before a favorite "Spain Travel Guide").
const MAX_BOOST: f64 = 0.25;

/// The frecency score that earns half of [`MAX_BOOST`]. One pick today is a sixth of
/// that.
const HALF_BOOST_AT: f64 = 5.0;

impl DecayingScore {
    /// The score as of `now`.
    fn score_at(&self, now: Timestamp) -> f64 {
        let age = now.since(self.at);
        self.score * 0.5_f64.powf(age.as_secs_f64() / HALF_LIFE.as_secs_f64())
    }
}

impl Frecency {
    /// The person picked the Result with this id. Results not picked for months are
    /// forgotten meanwhile.
    pub(crate) fn pick(&mut self, id: &str, now: Timestamp) {
        let score = self.score(id, now) + 1.0;
        self.scores.retain(|_, p| p.score_at(now) >= FORGET_BELOW);
        self.scores.insert(id.to_owned(), DecayingScore { score, at: now });
    }

    /// How often and how recently the Result with this id was picked, as of `now`.
    pub(crate) fn score(&self, id: &str, now: Timestamp) -> f64 {
        self.scores.get(id).map_or(0.0, |p| p.score_at(now))
    }

    /// The ids of every Result still remembered, highest score first; ties go to the
    /// one picked last.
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

    /// How much to boost a match for this Result: from 0 (never picked) towards
    /// [`MAX_BOOST`] (picked all the time).
    pub(crate) fn boost(&self, id: &str, now: Timestamp) -> f64 {
        let score = self.score(id, now);
        MAX_BOOST * score / (score + HALF_BOOST_AT)
    }

    /// Whether the Result with this id has been picked and not yet forgotten.
    pub(crate) fn remembers(&self, id: &str) -> bool {
        self.scores.contains_key(id)
    }
}
