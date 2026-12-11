use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
};

use ilao_core::Frecency;

use crate::busy_file::read_when_free;

pub const FILE_NAME: &str = "frecency.json";

pub fn open(path: PathBuf) -> (Frecency, Saver) {
    match load(&path) {
        Some(frecency) => (frecency, Saver::new(path)),
        None => (Frecency::default(), Saver(None)),
    }
}

fn load(path: &Path) -> Option<Frecency> {
    let problem = match read_when_free(path) {
        Ok(json) => match serde_json::from_slice(&json) {
            Ok(frecency) => return Some(frecency),
            Err(e) => e.to_string(),
        },
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Some(Frecency::default()),
        Err(e) => e.to_string(),
    };
    let damaged = path.with_extension("damaged.json");
    match fs::rename(path, &damaged) {
        Ok(()) => {
            log::warn!("{} can't be read ({problem}), so it was renamed to {}", path.display(), damaged.display());
            Some(Frecency::default())
        }
        Err(e) => {
            log::warn!(
                "{} can't be read ({problem}) or renamed ({e}), so nothing is saved to it until ilao restarts",
                path.display()
            );
            None
        }
    }
}

pub struct Saver(Option<mpsc::Sender<Frecency>>);

impl Saver {
    fn new(path: PathBuf) -> Self {
        let (sender, receiver) = mpsc::channel::<Frecency>();
        thread::spawn(move || {
            while let Ok(mut newest) = receiver.recv() {
                while let Ok(newer) = receiver.try_recv() {
                    newest = newer;
                }
                if let Err(e) = write(&path, &newest) {
                    log::warn!("could not save {}: {e}", path.display());
                }
            }
        });
        Self(Some(sender))
    }

    pub fn save(&self, frecency: Frecency) {
        if let Some(saves) = &self.0 {
            let _ = saves.send(frecency);
        }
    }
}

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
    use std::{
        os::windows::fs::OpenOptionsExt,
        time::{Duration, Instant},
    };

    use super::*;

    fn folder(test: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("ilao-test-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    fn some_frecency() -> Frecency {
        serde_json::from_str(r#"{"scores":{"apps/paint.app":{"score":2.5,"at":1767225600000}}}"#).unwrap()
    }

    #[test]
    fn what_is_saved_is_loaded_back() {
        let path = folder("round-trip").join(FILE_NAME);
        let (_, saver) = open(path.clone());

        saver.save(some_frecency());

        let started = Instant::now();
        while load(&path) != Some(some_frecency()) {
            assert!(started.elapsed() < Duration::from_secs(5), "never saved");
            thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn a_file_another_program_holds_is_never_saved_over() {
        let folder = folder("held");
        let path = folder.join(FILE_NAME);
        write(&path, &some_frecency()).unwrap();
        let held = fs::OpenOptions::new().read(true).share_mode(0).open(&path).unwrap();

        let (frecency, saver) = open(path.clone());
        assert_eq!(frecency, Frecency::default());
        drop(held);
        saver.save(Frecency::default());
        thread::sleep(Duration::from_millis(300));

        assert_eq!(load(&path), Some(some_frecency()));
    }

    #[test]
    fn a_first_start_starts_fresh() {
        assert_eq!(load(&folder("fresh").join(FILE_NAME)), Some(Frecency::default()));
    }

    #[test]
    fn a_damaged_file_is_set_aside_and_survives_the_next_save() {
        for (name, damaged) in
            [("not-json", &b"{ not json"[..]), ("not-utf8", &b"{\"scores\": \xff"[..]), ("zeros", &[0; 64])]
        {
            let folder = folder(name);
            let path = folder.join(FILE_NAME);
            fs::create_dir_all(&folder).unwrap();
            fs::write(&path, damaged).unwrap();

            assert_eq!(load(&path), Some(Frecency::default()), "{name}");
            write(&path, &some_frecency()).unwrap();

            assert_eq!(fs::read(folder.join("frecency.damaged.json")).unwrap(), damaged, "{name}");
            assert_eq!(load(&path), Some(some_frecency()), "{name}");
        }
    }
}
