use std::{
    fs::{File, OpenOptions},
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
    time::Duration,
};

use windows::Win32::{
    Foundation::HANDLE,
    Storage::FileSystem::{
        FILE_FLAG_BACKUP_SEMANTICS, FILE_LIST_DIRECTORY, FILE_NOTIFY_CHANGE_ATTRIBUTES, FILE_NOTIFY_CHANGE_DIR_NAME,
        FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_INFORMATION, ReadDirectoryChangesW,
    },
    System::IO::CancelIoEx,
};

const ROOM: usize = 64 * 1024;

pub enum Heard<'a> {
    Changed(&'a str),
    Missed,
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
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0)
            .open(format!("{top}\\"))?;
        let (folder, stop) = (Arc::new(folder), Arc::new(AtomicBool::new(false)));
        let (theirs, stopped, top) = (folder.clone(), stop.clone(), top.to_string());
        let thread = std::thread::Builder::new()
            .name("watching files".into())
            .spawn(move || listen(&theirs, &top, &stopped, heard))?;
        Ok(Self { folder, stop, thread: Some(thread) })
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        while self.thread.as_ref().is_some_and(|thread| !thread.is_finished()) {
            // SAFETY: the handle is open for as long as `folder` is kept. Cancelling is repeated because the thread
            // may not have been waiting yet.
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

fn listen(folder: &File, top: &str, stop: &AtomicBool, heard: impl Fn(Heard)) {
    let mut room = vec![0u32; ROOM / size_of::<u32>()];
    let kinds = FILE_NOTIFY_CHANGE_FILE_NAME
        | FILE_NOTIFY_CHANGE_DIR_NAME
        | FILE_NOTIFY_CHANGE_LAST_WRITE
        | FILE_NOTIFY_CHANGE_ATTRIBUTES;
    while !stop.load(Ordering::Acquire) {
        let mut filled = 0;
        // SAFETY: `room` is aligned for the records and isn't touched until the call returns.
        let read = unsafe {
            let room = room.as_mut_ptr().cast();
            ReadDirectoryChangesW(handle_of(folder), room, ROOM as u32, true, kinds, Some(&mut filled), None, None)
        };
        if let Err(e) = read {
            if !stop.load(Ordering::Acquire) {
                log::warn!("stopped watching {top}: {e}");
            }
            return;
        }
        if filled == 0 {
            heard(Heard::Missed);
            continue;
        }
        for name in names_in(&room) {
            heard(Heard::Changed(&format!("{top}\\{name}")));
        }
    }
}

fn names_in(room: &[u32]) -> Vec<String> {
    let mut names = vec![];
    let mut at = 0;
    loop {
        // SAFETY: Windows filled `room` with records that each say where the next one starts, and how long the name
        // at their end is.
        let next = unsafe {
            let record = &*room.as_ptr().byte_add(at).cast::<FILE_NOTIFY_INFORMATION>();
            let name =
                std::slice::from_raw_parts((&raw const record.FileName).cast(), record.FileNameLength as usize / 2);
            names.push(String::from_utf16_lossy(name));
            record.NextEntryOffset as usize
        };
        if next == 0 {
            return names;
        }
        at += next;
    }
}
