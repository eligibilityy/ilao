use std::{
    fs::{File, OpenOptions},
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{Sender, channel},
    },
    thread::JoinHandle,
    time::Duration,
};

use windows::Win32::{
    Foundation::{ERROR_NOTIFY_ENUM_DIR, HANDLE},
    Storage::FileSystem::{
        FILE_ACTION, FILE_ACTION_ADDED, FILE_ACTION_RENAMED_NEW_NAME, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OVERLAPPED,
        FILE_LIST_DIRECTORY, FILE_NOTIFY_CHANGE_ATTRIBUTES, FILE_NOTIFY_CHANGE_DIR_NAME, FILE_NOTIFY_CHANGE_FILE_NAME,
        FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_INFORMATION, ReadDirectoryChangesW,
    },
    System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED},
};

const ROOM: usize = 64 * 1024;

pub enum Heard<'a> {
    Changed(&'a str),
    Arrived(&'a str),
    Missed,
    Ended,
}

pub struct Watch {
    folder: Arc<File>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Watch {
    pub fn over(top: &str, heard: impl Fn(Heard) + Send + 'static) -> std::io::Result<Self> {
        let folder = OpenOptions::new()
            .access_mode(FILE_LIST_DIRECTORY.0)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OVERLAPPED.0)
            .open(format!("{top}\\"))?;
        let (folder, stop) = (Arc::new(folder), Arc::new(AtomicBool::new(false)));
        let (theirs, stopped, top) = (folder.clone(), stop.clone(), top.to_string());
        let (listening, started) = channel();
        let thread = std::thread::Builder::new()
            .name("watching files".into())
            .spawn(move || listen(&theirs, &top, &stopped, &listening, heard))?;
        let watch = Self { folder, stop, thread: Some(thread) };
        started.recv().map_err(std::io::Error::other)??;
        Ok(watch)
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        while self.thread.as_ref().is_some_and(|thread| !thread.is_finished()) {
            // SAFETY: the handle is open for as long as `folder` is kept.
            let _ = unsafe { CancelIoEx(handle_of(&self.folder), None) };
            std::thread::sleep(Duration::from_millis(1));
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn handle_of(folder: &File) -> HANDLE {
    HANDLE(folder.as_raw_handle())
}

fn listen(
    folder: &File,
    top: &str,
    stop: &AtomicBool,
    listening: &Sender<windows::core::Result<()>>,
    heard: impl Fn(Heard),
) {
    let mut room = vec![0u32; ROOM / size_of::<u32>()];
    let kinds = FILE_NOTIFY_CHANGE_FILE_NAME
        | FILE_NOTIFY_CHANGE_DIR_NAME
        | FILE_NOTIFY_CHANGE_LAST_WRITE
        | FILE_NOTIFY_CHANGE_ATTRIBUTES;
    while !stop.load(Ordering::Acquire) {
        let mut filled = 0;
        let mut waiting = OVERLAPPED::default();
        // SAFETY: `room` is aligned for the records. Neither it nor `waiting` is touched or dropped before
        // GetOverlappedResult has returned, which is once Windows is done with both.
        let read = unsafe {
            let room = room.as_mut_ptr().cast();
            let asked = ReadDirectoryChangesW(
                handle_of(folder),
                room,
                ROOM as u32,
                true,
                kinds,
                None,
                Some(&mut waiting),
                None,
            );
            let _ = listening.send(asked.clone());
            asked.and_then(|()| GetOverlappedResult(handle_of(folder), &waiting, &mut filled, true))
        };
        let overflowed = read.as_ref().is_err_and(|e| e.code() == ERROR_NOTIFY_ENUM_DIR.to_hresult());
        if let Err(e) = read
            && !overflowed
        {
            if !stop.load(Ordering::Acquire) {
                log::warn!("stopped watching {top}: {e}");
                heard(Heard::Ended);
            }
            return;
        }
        if overflowed || filled == 0 {
            heard(Heard::Missed);
            continue;
        }
        for (what, name) in records_in(&room) {
            let path = format!("{top}\\{name}");
            let arrived = what == FILE_ACTION_ADDED || what == FILE_ACTION_RENAMED_NEW_NAME;
            heard(if arrived { Heard::Arrived(&path) } else { Heard::Changed(&path) });
        }
    }
}

fn records_in(room: &[u32]) -> Vec<(FILE_ACTION, String)> {
    let mut records = vec![];
    let mut at = 0;
    loop {
        // SAFETY: Windows filled `room` with records that each say where the next one starts, and how long the name
        // at their end is.
        let next = unsafe {
            let record = &*room.as_ptr().byte_add(at).cast::<FILE_NOTIFY_INFORMATION>();
            let name =
                std::slice::from_raw_parts((&raw const record.FileName).cast(), record.FileNameLength as usize / 2);
            records.push((record.Action, String::from_utf16_lossy(name)));
            record.NextEntryOffset as usize
        };
        if next == 0 {
            return records;
        }
        at += next;
    }
}
