use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};

use log::{Level, LevelFilter, Log, Metadata, Record};

const FOLDER_NAME: &str = "logs";
const MOST_BYTES: u64 = 1024 * 1024;

pub fn set_up(app_data: &Path) {
    let log = LogFile::new(&app_data.join(FOLDER_NAME), MOST_BYTES);
    if log::set_boxed_logger(Box::new(log)).is_err() {
        return;
    }
    log::set_max_level(LevelFilter::Warn);
    let previous_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        log::error!("{panic}");
        previous_hook(panic);
    }));
}

struct LogFile {
    folder: PathBuf,
    most_bytes: u64,
    writing: Mutex<()>,
}

impl LogFile {
    fn new(folder: &Path, most_bytes: u64) -> Self {
        Self { folder: folder.into(), most_bytes, writing: Mutex::new(()) }
    }

    fn add(&self, line: &str) -> io::Result<()> {
        let _writing = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        fs::create_dir_all(&self.folder)?;
        let path = self.folder.join("ilao.log");
        let line = format!("{line}\n");
        let length = fs::metadata(&path).map_or(0, |m| m.len());
        if length > 0 && length + line.len() as u64 > self.most_bytes {
            fs::rename(&path, self.folder.join("ilao.old.log"))?;
        }
        fs::OpenOptions::new().create(true).append(true).open(path)?.write_all(line.as_bytes())
    }
}

impl Log for LogFile {
    fn enabled(&self, metadata: &Metadata) -> bool {
        let most = if metadata.target().starts_with("ilao") { Level::Warn } else { Level::Error };
        metadata.level() <= most
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let line = format!("{} {} {}", ilao_windows::clock::local_time(), record.level(), record.args());
        eprintln!("{line}");
        if let Err(e) = self.add(&line) {
            eprintln!("could not write the log: {e}");
        }
    }

    fn flush(&self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(test: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("ilao-test-log-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn lines_are_added_after_those_of_earlier_runs() {
        let folder = folder("runs");

        LogFile::new(&folder, 1000).add("first run").unwrap();
        LogFile::new(&folder, 1000).add("second run").unwrap();

        assert_eq!(fs::read_to_string(folder.join("ilao.log")).unwrap(), "first run\nsecond run\n");
    }

    #[test]
    fn a_full_log_is_kept_once_and_a_new_one_started() {
        let folder = folder("full");
        let log = LogFile::new(&folder, 10);

        for line in ["one", "two", "three", "four", "five"] {
            log.add(line).unwrap();
        }

        assert_eq!(fs::read_to_string(folder.join("ilao.old.log")).unwrap(), "three\n");
        assert_eq!(fs::read_to_string(folder.join("ilao.log")).unwrap(), "four\nfive\n");
    }
}
