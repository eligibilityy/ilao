use std::path::PathBuf;

use ilao_core::{DecayingScore, Timestamp};
use serde::{Deserialize, Serialize};

use crate::{files::name_of, storage::Store};

const KEY: &str = "opened";
const MOST_KEPT: usize = 200;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Opened {
    path: String,
    #[serde(flatten)]
    score: DecayingScore,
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
        let score = DecayingScore::picked(self.score(&path, now), now);
        self.newest_first.retain(|opened| opened.path != path);
        self.newest_first.insert(0, Opened { path, score });
        self.newest_first.truncate(MOST_KEPT);
        let json = serde_json::to_string(&self.newest_first).expect("opened files serialize");
        if let Err(e) = self.store.set(KEY.into(), &json) {
            log::warn!("could not save which files were opened: {e}");
        }
    }

    pub fn score(&self, path: &str, now: Timestamp) -> f64 {
        self.newest_first.iter().find(|opened| opened.path == path).map_or(0.0, |opened| opened.score.score_at(now))
    }

    pub fn newest_first(&self, limit: usize) -> Vec<String> {
        self.newest_first.iter().take(limit).map(|opened| opened.path.clone()).collect()
    }

    pub fn with_name(&self, fits: impl Fn(&str) -> bool) -> Vec<String> {
        self.newest_first.iter().filter(|o| fits(&name_of(&o.path).to_lowercase())).map(|o| o.path.clone()).collect()
    }
}
