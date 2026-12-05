use std::{collections::BTreeMap, fs, path::PathBuf};

use serde_json::Value;

// One Plugin's key-value data. Without a file it lasts only as long as the Plugin Host.
pub(crate) struct Store {
    file: Option<PathBuf>,
    values: BTreeMap<String, Value>,
}

impl Store {
    pub(crate) fn open(file: Option<PathBuf>) -> Self {
        let values = file
            .as_ref()
            .and_then(|file| fs::read_to_string(file).ok())
            .and_then(|text| {
                serde_json::from_str(&text)
                    .inspect_err(|e| eprintln!("could not read {}: {e}", file.as_ref().unwrap().display()))
                    .ok()
            })
            .unwrap_or_default();
        Self { file, values }
    }

    pub(crate) fn get(&self, key: &str) -> Option<String> {
        self.values.get(key).map(Value::to_string)
    }

    pub(crate) fn set(&mut self, key: String, json: &str) -> serde_json::Result<()> {
        self.values.insert(key, serde_json::from_str(json)?);
        self.save();
        Ok(())
    }

    pub(crate) fn remove(&mut self, key: &str) {
        if self.values.remove(key).is_some() {
            self.save();
        }
    }

    // Written whole and then renamed into place, so a crash never leaves half a file.
    fn save(&self) {
        let Some(file) = &self.file else { return };
        let written = (|| {
            fs::create_dir_all(file.parent().expect("a storage file is in a folder"))?;
            let unfinished = file.with_extension("json.new");
            fs::write(&unfinished, serde_json::to_string_pretty(&self.values)?)?;
            fs::rename(&unfinished, file)
        })();
        if let Err(e) = written {
            eprintln!("could not save {}: {e}", file.display());
        }
    }
}
