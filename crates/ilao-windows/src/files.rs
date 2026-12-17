mod everything;
mod index;
mod own;
mod places;
mod reading;
mod watching;

use std::{
    sync::{
        Arc, Mutex,
        mpsc::{RecvTimeoutError, Sender, channel},
    },
    time::{Duration, Instant},
};

use ilao_plugin_host::{FileIndex, FileScope, Found, FoundFile, Words};
use own::{OwnIndex, Place};
use reading::{changed_at, is_hidden};
use windows::{
    Win32::UI::Shell::{OAIF_ALLOW_REGISTRATION, OAIF_EXEC, OPENASINFO, SHOpenWithDialog},
    core::{HSTRING, PCWSTR},
};

const LOOK_FOR_EVERYTHING_EVERY: Duration = Duration::from_secs(10);
const TRY_EVERYTHING_AGAIN_AFTER: Duration = Duration::from_secs(10 * 60);
const WAIT_FOR_EVERYTHING: Duration = Duration::from_secs(20);

type FindPlaces = dyn Fn(&FileScope) -> Vec<Place> + Send;

struct Parts {
    everything: Box<dyn Fn() -> Option<isize> + Send>,
    places: Box<FindPlaces>,
}

struct Source {
    parts: Parts,
    scope: Option<FileScope>,
    own: Option<OwnIndex>,
    started: Instant,
    unanswering: Option<(isize, Instant)>,
}

impl Source {
    fn gave_up_on(&self, window: isize) -> bool {
        self.unanswering.is_some_and(|(silent, at)| silent == window && at.elapsed() < TRY_EVERYTHING_AGAIN_AFTER)
    }

    fn choose(&mut self, searching: bool) -> Option<isize> {
        let Some(scope) = &self.scope else {
            self.own = None;
            return None;
        };
        let window = (self.parts.everything)().filter(|window| !self.gave_up_on(*window));
        if window.is_some() {
            self.own = None;
        } else if self.own.is_none() && (searching || self.started.elapsed() >= WAIT_FOR_EVERYTHING) {
            self.own = Some(OwnIndex::start((self.parts.places)(scope), scope.clone()));
        }
        window
    }

    fn find(
        &mut self,
        ask: impl Fn(isize, &FileScope) -> Option<Vec<FoundFile>>,
        own: impl Fn(&OwnIndex) -> Found,
    ) -> Found {
        if let Some(window) = self.choose(true) {
            match ask(window, self.scope.as_ref().expect("Everything is only asked while files are covered")) {
                Some(files) => return Found { files, still_reading: false },
                None => {
                    log::warn!("Everything didn't answer, so ilao reads the files itself for now");
                    self.unanswering = Some((window, Instant::now()));
                    self.choose(true);
                }
            }
        }
        self.own.as_ref().map(own).unwrap_or_default()
    }
}

pub struct PcFiles {
    source: Arc<Mutex<Source>>,
    _running: Sender<()>,
}

impl Default for PcFiles {
    fn default() -> Self {
        Self::with(Parts { everything: Box::new(everything::window), places: Box::new(places::places) })
    }
}

impl PcFiles {
    fn with(parts: Parts) -> Self {
        let source = Source { parts, scope: None, own: None, started: Instant::now(), unanswering: None };
        let source = Arc::new(Mutex::new(source));
        let (running, stopped) = channel();
        let theirs = source.clone();
        std::thread::Builder::new()
            .name("looking for Everything".into())
            .spawn(move || {
                while stopped.recv_timeout(LOOK_FOR_EVERYTHING_EVERY) == Err(RecvTimeoutError::Timeout) {
                    theirs.lock().unwrap().choose(false);
                }
            })
            .expect("the thread that looks for Everything starts");
        Self { source, _running: running }
    }
}

impl FileIndex for PcFiles {
    fn search(&mut self, words: &Words, limit: usize) -> Found {
        self.source
            .lock()
            .unwrap()
            .find(|window, scope| everything::search(window, words, scope, limit), |own| own.search(words, limit))
    }

    fn recently_changed(&mut self, limit: usize) -> Found {
        self.source
            .lock()
            .unwrap()
            .find(|window, scope| everything::recently_changed(window, scope, limit), |own| own.recently_changed(limit))
    }

    fn look_up(&mut self, paths: &[String]) -> Vec<FoundFile> {
        let scope = self.source.lock().unwrap().scope.clone().unwrap_or_default();
        let file = |path: &String| {
            let about = std::fs::metadata(path).ok().filter(|about| !is_hidden(about) && !scope.skips(path))?;
            Some(FoundFile { path: path.clone(), changed: changed_at(&about) })
        };
        paths.iter().filter_map(file).collect()
    }

    fn cover(&mut self, scope: Option<FileScope>) {
        let mut source = self.source.lock().unwrap();
        let had_own = source.own.take().is_some();
        source.scope = scope;
        source.choose(had_own);
    }
}

pub fn open_with(path: String, failed: impl FnOnce() + Send + 'static) {
    std::thread::spawn(move || {
        let file = HSTRING::from(&path);
        let info = OPENASINFO {
            pcszFile: PCWSTR(file.as_ptr()),
            pcszClass: PCWSTR::null(),
            oaifInFlags: OAIF_ALLOW_REGISTRATION | OAIF_EXEC,
        };
        // SAFETY: `file` outlives the call.
        if let Err(e) = crate::apps::with_com(|| unsafe { SHOpenWithDialog(None, &info) }) {
            log::warn!("could not show Open With for {path}: {e}");
            crate::apps::fail_unless_cancelled(&e, failed);
        }
    });
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn files_of(test: &str, everything: Arc<Mutex<Option<isize>>>) -> (PcFiles, std::path::PathBuf) {
        let folder = std::env::temp_dir().join(format!("ilao-pc-files-{test}-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("report.txt"), "x").unwrap();
        let parts = Parts {
            everything: Box::new(move || *everything.lock().unwrap()),
            places: Box::new(|scope| {
                scope.also().iter().map(|path| Place { path: path.clone(), watched: true }).collect()
            }),
        };
        let mut files = PcFiles::with(parts);
        files.cover(Some(FileScope::new(&folder.display().to_string(), "")));
        (files, folder)
    }

    fn has_own(files: &PcFiles) -> bool {
        files.source.lock().unwrap().own.is_some()
    }

    fn look(files: &PcFiles) {
        files.source.lock().unwrap().choose(false);
    }

    #[test]
    fn ilao_waits_for_everything_at_first_but_not_once_something_is_searched() {
        let (mut files, folder) = files_of("waits", Arc::default());
        look(&files);
        assert!(!has_own(&files));

        let words = Words::typed("report").unwrap();
        let started = Instant::now();
        while files.search(&words, 5).files.is_empty() {
            assert!(started.elapsed() < Duration::from_secs(5));
        }

        assert!(has_own(&files));
        let _ = fs::remove_dir_all(folder);
    }

    #[test]
    fn ilaos_own_index_goes_when_everything_comes_and_returns_when_it_goes() {
        let everything = Arc::new(Mutex::new(None));
        let (mut files, folder) = files_of("switches", everything.clone());
        files.source.lock().unwrap().started = Instant::now() - WAIT_FOR_EVERYTHING;
        look(&files);
        assert!(has_own(&files));

        *everything.lock().unwrap() = Some(1);
        look(&files);
        assert!(!has_own(&files));

        *everything.lock().unwrap() = None;
        look(&files);
        assert!(has_own(&files));

        files.cover(None);
        assert!(!has_own(&files));
        assert_eq!(files.search(&Words::typed("report").unwrap(), 5), Found::default());
        let _ = fs::remove_dir_all(folder);
    }

    #[test]
    fn when_everything_does_not_answer_ilao_reads_the_files_itself() {
        let (mut files, folder) = files_of("unanswering", Arc::new(Mutex::new(Some(1))));

        assert!(files.search(&Words::typed("report").unwrap(), 5).still_reading || has_own(&files));

        assert!(has_own(&files));
        look(&files);
        assert!(has_own(&files));
        let _ = fs::remove_dir_all(folder);
    }

    #[test]
    fn only_files_that_are_still_there_and_covered_are_looked_up() {
        let (mut files, folder) = files_of("looks-up", Arc::default());
        let path = |name: &str| folder.join(name).display().to_string();

        let found = files.look_up(&[path("report.txt"), path("gone.txt"), path(r"node_modules\a.js")]);

        assert_eq!(found.iter().map(|f| f.path.clone()).collect::<Vec<_>>(), [path("report.txt")]);
        let _ = fs::remove_dir_all(folder);
    }
}
