use std::{
    collections::HashSet,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use ilao_plugin_host::{FileScope, Found, Words};

use super::{
    index::Index,
    reading::{Covered, items_in, read},
    watching::{Heard, Watch},
};

const GATHER_FOR: Duration = Duration::from_millis(300);
const READ_UNWATCHED_AFTER: Duration = Duration::from_secs(60);
const FOLDERS_AT_ONCE: usize = 500;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub path: String,
    pub watched: bool,
}

#[derive(Default)]
struct Shared {
    index: Mutex<Index>,
    changed: Mutex<HashSet<String>>,
    read_once: AtomicBool,
    stop: AtomicBool,
}

enum Note {
    Changed,
    Missed(String),
    Searched,
    Stop,
}

pub struct OwnIndex {
    shared: Arc<Shared>,
    notes: Sender<Note>,
}

impl OwnIndex {
    pub fn start(places: Vec<Place>, scope: FileScope) -> Self {
        let (notes, inbox) = channel();
        let shared = Arc::new(Shared::default());
        let covered = Arc::new(Covered { tops: places.iter().map(|place| place.path.clone()).collect(), scope });
        let keeper =
            Keeper { shared: shared.clone(), covered, places, notes: notes.clone(), last_read: Instant::now() };
        std::thread::Builder::new()
            .name("keeping files".into())
            .spawn(move || keeper.keep(&inbox))
            .expect("the thread that keeps files starts");
        Self { shared, notes }
    }

    pub fn search(&self, words: &Words, limit: usize) -> Found {
        let _ = self.notes.send(Note::Searched);
        let still_reading = self.still_reading();
        Found { files: self.shared.index.lock().unwrap().search(words, limit), still_reading }
    }

    pub fn recently_changed(&self, limit: usize) -> Found {
        let _ = self.notes.send(Note::Searched);
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(u32::MAX, |since| since.as_secs() as u32);
        let still_reading = self.still_reading();
        Found { files: self.shared.index.lock().unwrap().recently_changed(limit, now), still_reading }
    }

    fn still_reading(&self) -> bool {
        !self.shared.read_once.load(Ordering::Acquire)
    }
}

impl Drop for OwnIndex {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Release);
        let _ = self.notes.send(Note::Stop);
    }
}

struct Keeper {
    shared: Arc<Shared>,
    covered: Arc<Covered>,
    places: Vec<Place>,
    notes: Sender<Note>,
    last_read: Instant,
}

impl Keeper {
    fn keep(mut self, inbox: &Receiver<Note>) {
        let watched: Vec<String> = self.watched().map(String::from).collect();
        let mut watches = vec![];
        for top in watched {
            match self.watch(&top) {
                Ok(watch) => watches.push(watch),
                Err(e) => {
                    log::warn!("could not watch {top}, so it's read again now and then: {e}");
                    let inside = |place: &&mut Place| ilao_plugin_host::is_inside(&place.path, &top);
                    self.places.iter_mut().filter(inside).for_each(|place| place.watched = false);
                }
            }
        }
        let tops = {
            let mut index = self.shared.index.lock().unwrap();
            self.covered.tops.iter().map(|top| index.add_top(top)).collect()
        };
        read(tops, &self.shared.index, &self.covered, &self.shared.stop);
        self.shared.index.lock().unwrap().pack();
        self.shared.read_once.store(true, Ordering::Release);
        self.last_read = Instant::now();
        while let Ok(note) = inbox.recv() {
            if self.shared.stop.load(Ordering::Acquire) {
                return;
            }
            match note {
                Note::Changed => {
                    std::thread::sleep(GATHER_FOR);
                    let changed = std::mem::take(&mut *self.shared.changed.lock().unwrap());
                    self.read_again(changed.into_iter().collect());
                }
                Note::Missed(top) => self.read_everything_in(&top),
                Note::Searched if self.last_read.elapsed() >= READ_UNWATCHED_AFTER => {
                    let unwatched: Vec<String> =
                        self.places.iter().filter(|place| !place.watched).map(|place| place.path.clone()).collect();
                    for top in unwatched {
                        self.read_everything_in(&top);
                    }
                    self.last_read = Instant::now();
                }
                Note::Searched => {}
                Note::Stop => return,
            }
        }
    }

    fn watched(&self) -> impl Iterator<Item = &str> {
        let tops = self.places.iter().filter(|place| place.watched).map(|place| place.path.as_str());
        tops.filter(|top| {
            let outer =
                |other: &Place| other.watched && other.path != *top && ilao_plugin_host::is_inside(top, &other.path);
            !self.places.iter().any(outer)
        })
    }

    fn watch(&self, top: &str) -> std::io::Result<Watch> {
        let (shared, covered, notes, watched) =
            (self.shared.clone(), self.covered.clone(), self.notes.clone(), top.to_string());
        let heard = move |heard: Heard| match heard {
            Heard::Missed => {
                let _ = notes.send(Note::Missed(watched.clone()));
            }
            Heard::Changed(path) => {
                let Some((folder, _)) = path.rsplit_once('\\') else { return };
                if covered.scope.skips(path) || covered.top_of(folder).is_none() {
                    return;
                }
                let mut changed = shared.changed.lock().unwrap();
                let first = changed.is_empty();
                changed.insert(folder.to_string());
                if first {
                    let _ = notes.send(Note::Changed);
                }
            }
        };
        Watch::over(top, heard)
    }

    fn read_again(&self, mut folders: Vec<String>) {
        folders.sort_by_key(String::len);
        for some in folders.chunks(FOLDERS_AT_ONCE) {
            if self.shared.stop.load(Ordering::Acquire) {
                return;
            }
            let known = some.iter().filter(|path| self.shared.index.lock().unwrap().folder(path).is_some());
            let mut read_now = vec![];
            for path in known {
                match items_in(path, &self.covered) {
                    Some(items) => read_now.push((path, items)),
                    None if self.covered.tops.contains(path) => read_now.push((path, vec![])),
                    None => {}
                }
            }
            let new = {
                let mut index = self.shared.index.lock().unwrap();
                let still_known: Vec<_> =
                    read_now.into_iter().filter_map(|(path, items)| Some((index.folder(path)?, items))).collect();
                index.update(still_known)
            };
            read(new, &self.shared.index, &self.covered, &self.shared.stop);
        }
        self.shared.index.lock().unwrap().pack();
    }

    fn read_everything_in(&self, top: &str) {
        let folders = self.shared.index.lock().unwrap().folder_paths();
        self.read_again(folders.into_iter().filter(|path| ilao_plugin_host::is_inside(path, top)).collect());
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf};

    use super::*;

    struct Disk {
        folder: PathBuf,
    }

    impl Disk {
        fn new(test: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("ilao-own-index-{test}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&folder);
            fs::create_dir_all(&folder).unwrap();
            let disk = Self { folder };
            disk.save("report.txt");
            disk.save(r"work\report-1.txt");
            disk.save(r"work\deep\report-2.txt");
            disk.save(r"node_modules\report-junk.txt");
            disk.save(r".git\report-junk.txt");
            disk
        }

        fn at(&self, name: &str) -> PathBuf {
            self.folder.join(name)
        }

        fn save(&self, name: &str) {
            let path = self.at(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "x").unwrap();
        }

        fn top(&self) -> String {
            self.folder.display().to_string()
        }

        fn index(&self) -> OwnIndex {
            self.index_with("", "")
        }

        fn index_with(&self, also: &str, never: &str) -> OwnIndex {
            let scope = FileScope::new(&format!("{};{also}", self.top()), never);
            let places = scope.also().iter().map(|path| Place { path: path.clone(), watched: true }).collect();
            let index = OwnIndex::start(places, scope);
            let started = Instant::now();
            while index.still_reading() {
                assert!(started.elapsed() < Duration::from_secs(10));
                std::thread::sleep(Duration::from_millis(1));
            }
            index
        }
    }

    impl Drop for Disk {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.folder);
        }
    }

    fn names(index: &OwnIndex, typed: &str) -> Vec<String> {
        let found = index.search(&Words::typed(typed).unwrap(), 50).files;
        let mut names: Vec<String> = found.iter().map(|file| file.name().to_string()).collect();
        names.sort();
        names
    }

    fn soon(index: &OwnIndex, typed: &str, wanted: &[&str]) {
        let started = Instant::now();
        while names(index, typed) != wanted {
            assert!(started.elapsed() < Duration::from_secs(5), "{:?}, not {wanted:?}", names(index, typed));
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn files_are_found_in_every_folder_but_the_skipped_ones() {
        let disk = Disk::new("reads");

        let index = disk.index();

        assert_eq!(names(&index, "report"), ["report-1.txt", "report-2.txt", "report.txt"]);
        assert_eq!(names(&index, "deep"), ["deep"]);
        let deep = index.search(&Words::typed("report-2").unwrap(), 1).files.remove(0);
        assert_eq!(deep.path, disk.at(r"work\deep\report-2.txt").display().to_string());
    }

    #[test]
    fn new_changed_and_deleted_files_are_noticed() {
        let disk = Disk::new("notices");
        let index = disk.index();

        disk.save(r"work\report-3.txt");
        fs::remove_file(disk.at("report.txt")).unwrap();

        soon(&index, "report", &["report-1.txt", "report-2.txt", "report-3.txt"]);
    }

    #[test]
    fn a_renamed_folder_takes_what_is_inside_along() {
        let disk = Disk::new("renames");
        let index = disk.index();

        fs::rename(disk.at("work"), disk.at("play")).unwrap();

        soon(&index, "work", &[]);
        soon(&index, "report", &["report-1.txt", "report-2.txt", "report.txt"]);
        let moved = index.search(&Words::typed("report-2").unwrap(), 1).files.remove(0);
        assert_eq!(moved.path, disk.at(r"play\deep\report-2.txt").display().to_string());
    }

    #[test]
    fn a_folder_moved_in_from_elsewhere_is_read() {
        let disk = Disk::new("moved-in");
        let elsewhere = Disk::new("moved-from");
        let index = disk.index();

        fs::rename(elsewhere.at("work"), disk.at("theirs")).unwrap();

        soon(&index, "report-1", &["report-1.txt", "report-1.txt"]);
        fs::rename(disk.at("theirs"), elsewhere.at("work")).unwrap();
        soon(&index, "report-1", &["report-1.txt"]);
    }

    #[test]
    fn many_files_at_once_are_all_noticed() {
        let disk = Disk::new("many");
        let index = disk.index();

        for n in 0..3000 {
            disk.save(&format!(r"unpacked\{}\needle-{n}.txt", n % 50));
        }

        let started = Instant::now();
        while index.search(&Words::typed("needle").unwrap(), 5000).files.len() != 3000 {
            assert!(started.elapsed() < Duration::from_secs(20));
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn an_added_folder_is_found_once_even_inside_another_and_one_left_out_is_not() {
        let disk = Disk::new("scope");

        let index = disk.index_with(&format!(r"{0}\work\deep;{0}\.git", disk.top()), &format!(r"{}\play", disk.top()));
        disk.save(r"play\report-9.txt");
        disk.save(r".git\report-git.txt");

        soon(&index, "report", &["report-1.txt", "report-2.txt", "report-git.txt", "report-junk.txt", "report.txt"]);
        assert_eq!(names(&index, "deep"), ["deep"]);
    }

    #[test]
    fn stopping_lets_go_of_the_folder() {
        let disk = Disk::new("stops");
        drop(disk.index());

        let started = Instant::now();
        while fs::rename(&disk.folder, disk.folder.with_extension("moved")).is_err() {
            assert!(started.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(10));
        }
        fs::rename(disk.folder.with_extension("moved"), &disk.folder).unwrap();
    }
}
