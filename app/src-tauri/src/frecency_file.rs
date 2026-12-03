use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
};

use spotlight_core::Frecency;

pub const FILE_NAME: &str = "frecency.json";

pub fn load(path: &Path) -> Frecency {
    match fs::read_to_string(path) {
        Ok(json) => serde_json::from_str(&json).unwrap_or_else(|e| {
            eprintln!("ignoring unreadable {}: {e}", path.display());
            Frecency::default()
        }),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Frecency::default(),
        Err(e) => {
            eprintln!("could not read {}: {e}", path.display());
            Frecency::default()
        }
    }
}

pub struct Saver(mpsc::Sender<Frecency>);

impl Saver {
    pub fn new(path: PathBuf) -> Self {
        let (sender, receiver) = mpsc::channel::<Frecency>();
        thread::spawn(move || {
            while let Ok(mut newest) = receiver.recv() {
                while let Ok(newer) = receiver.try_recv() {
                    newest = newer;
                }
                if let Err(e) = write(&path, &newest) {
                    eprintln!("could not save {}: {e}", path.display());
                }
            }
        });
        Self(sender)
    }

    pub fn save(&self, frecency: Frecency) {
        let _ = self.0.send(frecency);
    }
}

// A temporary file and a rename, so a crash mid-write leaves the old file intact.
fn write(path: &Path, frecency: &Frecency) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, serde_json::to_vec(frecency)?)?;
    fs::rename(temporary, path)
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    fn folder(test: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("spotlight-test-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    fn some_frecency() -> Frecency {
        serde_json::from_str(r#"{"scores":{"apps/paint.app":{"score":2.5,"at":1767225600000}}}"#).unwrap()
    }

    #[test]
    fn what_is_saved_is_loaded_back() {
        let path = folder("round-trip").join(FILE_NAME);
        let saver = Saver::new(path.clone());

        saver.save(some_frecency());

        let started = Instant::now();
        while load(&path) != some_frecency() {
            assert!(started.elapsed() < Duration::from_secs(5), "never saved");
            thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn a_first_start_or_a_damaged_file_starts_fresh() {
        let folder = folder("fresh");
        assert_eq!(load(&folder.join(FILE_NAME)), Frecency::default());

        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join(FILE_NAME), "{ not json").unwrap();
        assert_eq!(load(&folder.join(FILE_NAME)), Frecency::default());
    }
}
