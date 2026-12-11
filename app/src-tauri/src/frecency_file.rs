use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::Duration,
};

use ilao_core::Frecency;

pub const FILE_NAME: &str = "frecency.json";

pub fn load(path: &Path) -> Frecency {
    let problem = match read(path) {
        Ok(json) => match serde_json::from_slice(&json) {
            Ok(frecency) => return frecency,
            Err(e) => e.to_string(),
        },
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Frecency::default(),
        Err(e) => e.to_string(),
    };
    let damaged = path.with_extension("damaged.json");
    match fs::rename(path, &damaged) {
        Ok(()) => {
            log::warn!("{} can't be read ({problem}), so it was renamed to {}", path.display(), damaged.display())
        }
        Err(e) => log::warn!("{} can't be read ({problem}) or renamed: {e}", path.display()),
    }
    Frecency::default()
}

fn read(path: &Path) -> io::Result<Vec<u8>> {
    let mut attempts_left = 10;
    loop {
        match fs::read(path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound && attempts_left > 0 => {
                attempts_left -= 1;
                thread::sleep(Duration::from_millis(20));
            }
            read => return read,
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
                    log::warn!("could not save {}: {e}", path.display());
                }
            }
        });
        Self(sender)
    }

    pub fn save(&self, frecency: Frecency) {
        let _ = self.0.send(frecency);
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
    use std::time::Instant;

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
        let saver = Saver::new(path.clone());

        saver.save(some_frecency());

        let started = Instant::now();
        while load(&path) != some_frecency() {
            assert!(started.elapsed() < Duration::from_secs(5), "never saved");
            thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn a_first_start_starts_fresh() {
        assert_eq!(load(&folder("fresh").join(FILE_NAME)), Frecency::default());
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

            assert_eq!(load(&path), Frecency::default(), "{name}");
            write(&path, &some_frecency()).unwrap();

            assert_eq!(fs::read(folder.join("frecency.damaged.json")).unwrap(), damaged, "{name}");
            assert_eq!(load(&path), some_frecency(), "{name}");
        }
    }
}
