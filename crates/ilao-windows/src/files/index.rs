use std::{
    cmp::Reverse,
    collections::{HashMap, HashSet, hash_map::DefaultHasher},
    hash::{Hash, Hasher},
};

use ilao_plugin_host::{Fit, FoundFile, Words};
use memchr::memmem::Finder;

const TOP: u32 = u32::MAX;
const GONE: u32 = u32::MAX - 1;
const FOLDER: u32 = 1 << 31;
const BETWEEN_NAMES: u8 = 0xff;
const NEARBY: usize = 16;
const GONE_BEFORE_PACKING: usize = 10_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub name: String,
    pub folder: bool,
    pub changed: u32,
}

pub struct Folder {
    pub path: String,
    pub id: u32,
}

#[derive(Debug, Clone, Copy)]
struct Entry {
    name_and_kind: u32,
    lowercase: u32,
    parent: u32,
    changed: u32,
}

#[derive(Default)]
pub struct Index {
    entries: Vec<Entry>,
    names: Vec<u8>,
    lowercase: Vec<u8>,
    folders: HashMap<u64, u32>,
    gone: usize,
}

fn key(path: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    path.to_lowercase().hash(&mut hasher);
    hasher.finish()
}

impl Entry {
    fn is_folder(&self) -> bool {
        self.name_and_kind & FOLDER != 0
    }

    fn is_gone(&self) -> bool {
        self.parent == GONE
    }
}

impl Index {
    pub fn add_top(&mut self, path: &str) -> Folder {
        let searched_as = path.rsplit_once('\\').map_or("", |(_, name)| name);
        self.push(path, searched_as, TOP, true, 0);
        self.folder_at(path, self.entries.len() as u32 - 1)
    }

    pub fn add(&mut self, parent: &Folder, items: &[Item]) -> Vec<Folder> {
        let mut folders = vec![];
        for item in items {
            self.push(&item.name, &item.name, parent.id, item.folder, item.changed);
            if item.folder {
                let path = format!("{}\\{}", parent.path, item.name);
                folders.push(self.folder_at(&path, self.entries.len() as u32 - 1));
            }
        }
        folders
    }

    fn push(&mut self, name: &str, searched_as: &str, parent: u32, folder: bool, changed: u32) {
        let kind = if folder { FOLDER } else { 0 };
        let name_and_kind = self.names.len() as u32 | kind;
        self.entries.push(Entry { name_and_kind, lowercase: self.lowercase.len() as u32, parent, changed });
        self.names.extend(name.as_bytes());
        self.lowercase.extend(searched_as.to_lowercase().as_bytes());
        self.lowercase.push(BETWEEN_NAMES);
    }

    fn folder_at(&mut self, path: &str, id: u32) -> Folder {
        self.folders.insert(key(path), id);
        Folder { path: path.into(), id }
    }

    pub fn folder(&self, path: &str) -> Option<Folder> {
        let id = *self.folders.get(&key(path))?;
        (!self.entries[id as usize].is_gone()).then(|| Folder { path: path.into(), id })
    }

    pub fn folder_paths(&self) -> Vec<String> {
        let entries = self.entries.iter().enumerate();
        let folders = entries.filter(|(_, e)| e.is_folder() && !e.is_gone());
        folders.map(|(id, _)| self.path(id as u32)).collect()
    }

    pub fn update(&mut self, read: Vec<(Folder, Vec<Item>)>, arrived: &HashSet<String>) -> Vec<Folder> {
        let replaced: HashSet<u32> = arrived.iter().filter_map(|path| Some(self.folder(path)?.id)).collect();
        let wanted: HashSet<u32> = read.iter().map(|(folder, _)| folder.id).collect();
        let mut before: HashMap<(u32, String, bool), u32> = HashMap::new();
        for (id, entry) in self.entries.iter().enumerate().filter(|(_, e)| wanted.contains(&e.parent)) {
            let (name, folder) = (self.name(id as u32).to_string(), entry.is_folder());
            before.insert((entry.parent, name, folder), id as u32);
        }
        let mut added = vec![];
        for (folder, items) in read {
            let mut new = vec![];
            for item in items {
                let same = (folder.id, item.name.clone(), item.folder);
                match before.get(&same).copied().filter(|id| !replaced.contains(id)) {
                    Some(id) => {
                        before.remove(&same);
                        self.entries[id as usize].changed = item.changed;
                    }
                    None => new.push(item),
                }
            }
            added.push((folder, new));
        }
        self.forget(before.into_values());
        added.retain(|(folder, _)| !self.entries[folder.id as usize].is_gone());
        added.into_iter().flat_map(|(folder, new)| self.add(&folder, &new)).collect()
    }

    fn forget(&mut self, ids: impl ExactSizeIterator<Item = u32>) {
        if ids.len() == 0 {
            return;
        }
        for id in ids {
            self.entries[id as usize].parent = GONE;
        }
        self.gone = 0;
        for id in 0..self.entries.len() {
            let parent = self.entries[id].parent;
            if parent != TOP && parent != GONE && self.entries[parent as usize].is_gone() {
                self.entries[id].parent = GONE;
            }
            self.gone += usize::from(self.entries[id].is_gone());
        }
    }

    pub fn pack(&mut self) {
        let wasteful = self.gone > GONE_BEFORE_PACKING && self.gone > self.entries.len() / 4;
        if wasteful {
            let mut packed = Self::default();
            let mut moved: HashMap<u32, Folder> = HashMap::new();
            for (id, entry) in self.entries.iter().enumerate().filter(|(_, e)| !e.is_gone()) {
                let id = id as u32;
                let added = match moved.get(&entry.parent) {
                    None => Some(packed.add_top(self.name(id))),
                    Some(parent) => {
                        let folder = entry.is_folder();
                        packed.add(parent, &[Item { name: self.name(id).into(), folder, changed: entry.changed }]).pop()
                    }
                };
                if let Some(folder) = added {
                    moved.insert(id, folder);
                }
            }
            *self = packed;
        }
        let with_room = |used: usize| used + used / 16;
        self.entries.shrink_to(with_room(self.entries.len()));
        self.names.shrink_to(with_room(self.names.len()));
        self.lowercase.shrink_to(with_room(self.lowercase.len()));
        self.folders.shrink_to(with_room(self.folders.len()));
    }

    fn name(&self, id: u32) -> &str {
        let start = |id: usize| self.entries.get(id).map(|e| (e.name_and_kind & !FOLDER) as usize);
        let name = start(id as usize).unwrap_or_default()..start(id as usize + 1).unwrap_or(self.names.len());
        std::str::from_utf8(&self.names[name]).unwrap_or_default()
    }

    fn lowercase(&self, id: usize) -> &str {
        let start = self.entries[id].lowercase as usize;
        let end = self.entries.get(id + 1).map_or(self.lowercase.len(), |e| e.lowercase as usize) - 1;
        std::str::from_utf8(&self.lowercase[start..end]).unwrap_or_default()
    }

    fn path(&self, id: u32) -> String {
        let mut names = vec![];
        let mut at = id;
        while at < GONE {
            names.push(self.name(at));
            at = self.entries[at as usize].parent;
        }
        names.reverse();
        names.join("\\")
    }

    fn files(&self, ids: impl Iterator<Item = u32>) -> Vec<FoundFile> {
        ids.map(|id| FoundFile { path: self.path(id), changed: self.entries[id as usize].changed }).collect()
    }

    pub fn search(&self, words: &Words, limit: usize) -> Vec<FoundFile> {
        let finder = Finder::new(words.longest());
        let mut fits: Vec<(Fit, Reverse<u32>, u32)> = vec![];
        let (mut at, mut next) = (0, 0);
        while let Some(found) = finder.find(&self.lowercase[at..]) {
            let id = self.entry_at(at + found, next);
            next = id + 1;
            let name = self.lowercase(id);
            at = self.entries[id].lowercase as usize + name.len() + 1;
            let entry = &self.entries[id];
            if !entry.is_gone()
                && let Some(fit) = words.fit(name)
            {
                fits.push((fit, Reverse(entry.changed), id as u32));
            }
        }
        self.files(first(fits, limit).into_iter().map(|(_, _, id)| id))
    }

    fn entry_at(&self, at: usize, from: usize) -> usize {
        let after = |e: &Entry| e.lowercase as usize > at;
        let near = self.entries[from..].iter().take(NEARBY).position(after);
        near.map_or_else(|| self.entries.partition_point(|e| !after(e)), |steps| from + steps) - 1
    }

    pub fn recently_changed(&self, limit: usize, now: u32) -> Vec<FoundFile> {
        let entries = self.entries.iter().enumerate();
        let files = entries.filter(|(_, e)| !e.is_gone() && !e.is_folder() && e.changed <= now);
        let newest = first(files.map(|(id, e)| (Reverse(e.changed), id as u32)).collect(), limit);
        self.files(newest.into_iter().map(|(_, id)| id))
    }
}

fn first<T: Ord>(mut all: Vec<T>, limit: usize) -> Vec<T> {
    if limit < all.len() {
        all.select_nth_unstable(limit);
        all.truncate(limit);
    }
    all.sort_unstable();
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, changed: u32) -> Item {
        Item { name: name.into(), folder: false, changed }
    }

    fn folder(name: &str) -> Item {
        Item { name: name.into(), folder: true, changed: 0 }
    }

    fn disk() -> Index {
        let mut index = Index::default();
        let top = index.add_top("D:");
        let work = index.add(&top, &[file("Report.txt", 1), folder("Work")]).remove(0);
        index.add(&work, &[file("my report.txt", 3), file("Été.jpg", 2), file("report-2.txt", 4)]);
        index
    }

    fn found(index: &Index, typed: &str) -> Vec<String> {
        index.search(&Words::typed(typed).unwrap(), 50).into_iter().map(|f| f.path).collect()
    }

    #[test]
    fn names_are_found_best_first_with_their_whole_path() {
        assert_eq!(found(&disk(), "report"), [r"D:\Report.txt", r"D:\Work\report-2.txt", r"D:\Work\my report.txt"]);
        assert_eq!(found(&disk(), "ÉTÉ"), [r"D:\Work\Été.jpg"]);
        assert_eq!(found(&disk(), "txtmy"), Vec::<String>::new());
    }

    #[test]
    fn a_drive_is_never_found_but_an_added_folder_is() {
        let mut index = disk();
        index.add_top(r"E:\My Photos");

        assert_eq!(found(&index, "d"), Vec::<String>::new());
        assert_eq!(found(&index, "photos"), [r"E:\My Photos"]);
    }

    #[test]
    fn reading_a_folder_again_finds_what_is_new_and_forgets_what_is_gone() {
        let mut index = disk();
        let work = index.folder(r"d:\work").unwrap();

        let new = index.update(vec![(work, vec![file("my report.txt", 9), folder("report-3")])], &HashSet::new());

        assert_eq!(new.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(), [r"d:\work\report-3"]);
        assert_eq!(found(&index, "report").len(), 3);
        assert_eq!(index.recently_changed(1, 10)[0].path, r"D:\Work\my report.txt");
    }

    #[test]
    fn a_folder_that_is_gone_takes_everything_inside_along() {
        let mut index = disk();
        let top = index.folder("D:").unwrap();

        index.update(vec![(top, vec![file("Report.txt", 1)])], &HashSet::new());

        assert_eq!(found(&index, "report"), [r"D:\Report.txt"]);
        assert!(index.folder(r"D:\Work").is_none());
    }

    #[test]
    fn packing_keeps_everything_that_is_left() {
        let mut index = disk();
        let top = index.folder("D:").unwrap();
        let many: Vec<Item> = (0..20_000).map(|n| file(&format!("old-{n}"), 0)).collect();
        let left = vec![file("Report.txt", 1), folder("Work")];
        index.update(vec![(top, left.iter().cloned().chain(many).collect())], &HashSet::new());
        let top = index.folder("D:").unwrap();
        index.update(vec![(top, left)], &HashSet::new());

        index.pack();

        assert_eq!(index.entries.len(), 6);
        assert_eq!(found(&index, "report").len(), 3);
        assert!(index.folder(r"D:\Work").is_some());
    }

    #[test]
    fn files_from_the_future_are_not_recent() {
        assert_eq!(disk().recently_changed(9, 2).len(), 2);
    }
}
