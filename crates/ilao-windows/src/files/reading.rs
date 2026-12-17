use std::{
    os::windows::fs::MetadataExt,
    sync::{
        Condvar, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

use ilao_plugin_host::FileScope;
use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_SYSTEM};

use super::index::{Folder, Index, Item};

const READERS: usize = 2;

pub struct Covered {
    pub tops: Vec<String>,
    pub scope: FileScope,
}

impl Covered {
    pub fn top_of(&self, path: &str) -> Option<&str> {
        let holding = self.tops.iter().filter(|top| ilao_plugin_host::is_inside(path, top));
        holding.max_by_key(|top| top.len()).map(String::as_str)
    }

    pub fn is_top(&self, path: &str) -> bool {
        self.tops.iter().any(|top| top.eq_ignore_ascii_case(path))
    }
}

pub fn seconds(at: SystemTime) -> u32 {
    at.duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs() as u32)
}

pub fn changed_at(about: &std::fs::Metadata) -> u32 {
    about.modified().map_or(0, seconds)
}

pub fn is_hidden(about: &std::fs::Metadata) -> bool {
    about.file_attributes() & (FILE_ATTRIBUTE_HIDDEN.0 | FILE_ATTRIBUTE_SYSTEM.0) != 0
}

pub fn items_in(folder: &str, covered: &Covered) -> Option<Vec<Item>> {
    let mut items = vec![];
    for entry in std::fs::read_dir(format!("{folder}\\")).ok()?.flatten() {
        let Ok(about) = entry.metadata() else { continue };
        let Ok(name) = entry.file_name().into_string() else { continue };
        if is_hidden(&about) || about.file_type().is_symlink() {
            continue;
        }
        let path = format!("{folder}\\{name}");
        if covered.scope.skips(&path) || about.is_dir() && covered.is_top(&path) {
            continue;
        }
        items.push(Item { name, folder: about.is_dir(), changed: changed_at(&about) });
    }
    Some(items)
}

#[derive(Default)]
struct ToRead {
    folders: Vec<Folder>,
    being_read: usize,
}

pub fn read(folders: Vec<Folder>, index: &Mutex<Index>, covered: &Covered, stop: &AtomicBool) {
    let to_read = Mutex::new(ToRead { folders, being_read: 0 });
    let more = Condvar::new();
    let next = || {
        let mut left = to_read.lock().unwrap();
        loop {
            if stop.load(Ordering::Acquire) {
                return None;
            }
            if let Some(folder) = left.folders.pop() {
                left.being_read += 1;
                return Some(folder);
            }
            if left.being_read == 0 {
                return None;
            }
            left = more.wait(left).unwrap();
        }
    };
    std::thread::scope(|scope| {
        for _ in 0..READERS {
            scope.spawn(|| {
                while let Some(folder) = next() {
                    let items = items_in(&folder.path, covered).unwrap_or_default();
                    let inside = index.lock().unwrap().add(&folder, &items);
                    let mut left = to_read.lock().unwrap();
                    left.folders.extend(inside);
                    left.being_read -= 1;
                    more.notify_all();
                }
                more.notify_all();
            });
        }
    });
}
