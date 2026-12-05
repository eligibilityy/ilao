use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use serde_json::Value;

pub(crate) struct Store {
    file: Option<PathBuf>,
    values: BTreeMap<String, Value>,
}

impl Store {
    // A file that can't be read is renamed out of the way, so the next save doesn't destroy
    // what may still be recovered from it.
    pub(crate) fn open(file: Option<PathBuf>) -> Self {
        let values = file.as_deref().map(read).unwrap_or_default();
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

fn read(file: &Path) -> BTreeMap<String, Value> {
    let Ok(text) = fs::read_to_string(file) else { return BTreeMap::new() };
    serde_json::from_str(&text).unwrap_or_else(|e| {
        let damaged = file.with_extension("damaged.json");
        eprintln!("{} can't be read ({e}), so it was renamed to {}", file.display(), damaged.display());
        if let Err(e) = fs::rename(file, &damaged) {
            eprintln!("could not rename {}: {e}", file.display());
        }
        BTreeMap::new()
    })
}
