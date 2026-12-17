use std::{path::PathBuf, time::Duration};

use ilao_core::Timestamp;
use serde::{Deserialize, Serialize};

use crate::storage::Store;

const KEY: &str = "opened";
const MOST_KEPT: usize = 200;
const HALF_LIFE: Duration = Duration::from_secs(7 * 24 * 60 * 60);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Opened {
    path: String,
    score: f64,
    at: Timestamp,
}

impl Opened {
    fn score_at(&self, now: Timestamp) -> f64 {
        self.score * 0.5_f64.powf(now.since(self.at).as_secs_f64() / HALF_LIFE.as_secs_f64())
    }
}

pub struct OpenedFiles {
    newest_first: Vec<Opened>,
    store: Store,
}

impl OpenedFiles {
    pub fn kept_in(folder: Option<PathBuf>) -> Self {
        let store = Store::open(folder.map(|folder| folder.join("opened.json")));
        let newest_first = store.get(KEY).and_then(|json| serde_json::from_str(&json).ok()).unwrap_or_default();
        Self { newest_first, store }
    }

    pub fn opened(&mut self, path: String, now: Timestamp) {
        let score = self.score(&path, now) + 1.0;
        self.newest_first.retain(|opened| opened.path != path);
        self.newest_first.insert(0, Opened { path, score, at: now });
        self.newest_first.truncate(MOST_KEPT);
        let json = serde_json::to_string(&self.newest_first).expect("opened files serialize");
        if let Err(e) = self.store.set(KEY.into(), &json) {
            log::warn!("could not save which files were opened: {e}");
        }
    }

    pub fn score(&self, path: &str, now: Timestamp) -> f64 {
        self.newest_first.iter().find(|opened| opened.path == path).map_or(0.0, |opened| opened.score_at(now))
    }

    pub fn newest_first(&self, limit: usize) -> Vec<String> {
        self.newest_first.iter().take(limit).map(|opened| opened.path.clone()).collect()
    }

    pub fn with_name(&self, fits: impl Fn(&str) -> bool) -> Vec<String> {
        let name = |path: &str| path.rsplit('\\').next().unwrap_or_default().to_lowercase();
        self.newest_first.iter().filter(|o| fits(&name(&o.path))).map(|o| o.path.clone()).collect()
    }
}
