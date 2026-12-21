use std::{
    fs, io,
    path::{Component, Path, PathBuf},
    thread,
    time::Duration,
};

use ilao_core::{FileHashes, NotPlaced, PackedFile, Reload, protocol::Manifest};
use sha2::{Digest, Sha256};

use crate::{Reloader, is_plain_name};

const TRIES: u32 = 5;
const BETWEEN_TRIES: Duration = Duration::from_millis(100);

pub fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Gets what is at `address`, or fails if it's more than `most` bytes.
pub trait Download {
    fn download(&self, address: &str, most: u64) -> Result<Vec<u8>, String>;
}

/// Downloads a file of the Store, and fails unless it's exactly what the Catalogue says.
pub fn download_file(from: &dyn Download, base: &str, file: &PackedFile) -> Result<Vec<u8>, String> {
    let address = format!("{base}/{}", file.url.replace(' ', "%20"));
    let bytes = from.download(&address, file.size)?;
    if bytes.len() as u64 != file.size || sha256(&bytes) != file.sha256 {
        return Err(format!("{address} isn't the file the Store lists"));
    }
    Ok(bytes)
}

/// Downloads a Plugin's files into `folder`, which holds nothing else afterwards.
pub fn download_plugin(from: &dyn Download, base: &str, files: &[PackedFile], folder: &Path) -> Result<(), String> {
    let written = (|| {
        remove(folder).map_err(|e| e.to_string())?;
        for file in files {
            let path = inside(folder, &file.path).ok_or_else(|| format!("{} is outside its folder", file.path))?;
            let bytes = download_file(from, base, file)?;
            let parent = path.parent().unwrap_or(folder);
            fs::create_dir_all(parent).and_then(|()| fs::write(&path, bytes)).map_err(|e| e.to_string())?;
        }
        Ok(())
    })();
    if written.is_err() {
        let _ = remove(folder);
    }
    written
}

fn inside(folder: &Path, path: &str) -> Option<PathBuf> {
    let path = Path::new(path);
    let plain = !path.as_os_str().is_empty() && path.components().all(|c| matches!(c, Component::Normal(_)));
    plain.then(|| folder.join(path))
}

fn remove(folder: &Path) -> io::Result<()> {
    match fs::remove_dir_all(folder) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Windows refuses for a moment while another program, such as a virus scanner, reads a file.
fn when_free(attempt: impl Fn() -> io::Result<()>) -> io::Result<()> {
    for _ in 1..TRIES {
        if attempt().is_ok() {
            return Ok(());
        }
        thread::sleep(BETWEEN_TRIES);
    }
    attempt()
}

fn hashes_in(folder: &Path) -> io::Result<FileHashes> {
    fn walk(folder: &Path, start: &str, found: &mut FileHashes) -> io::Result<()> {
        for entry in fs::read_dir(folder)? {
            let entry = entry?;
            let path = format!("{start}{}", entry.file_name().to_string_lossy());
            if entry.file_type()?.is_dir() {
                walk(&entry.path(), &format!("{path}/"), found)?;
            } else {
                found.insert(path, sha256(&fs::read(entry.path())?));
            }
        }
        Ok(())
    }
    let mut found = FileHashes::new();
    walk(folder, "", &mut found)?;
    Ok(found)
}

impl Reloader {
    /// Moves a downloaded Plugin into the plugins folder and loads it. What is there already is only replaced if
    /// it's exactly `replacing`.
    pub fn place(
        &mut self,
        id: &str,
        downloaded: &Path,
        replacing: Option<&FileHashes>,
        may_run: impl Fn(&Manifest) -> bool,
    ) -> Result<Vec<Reload>, NotPlaced> {
        let root = self.folders.plugins.clone().filter(|_| is_plain_name(id)).ok_or(NotPlaced::Failed)?;
        let folder = root.join(id);
        let failed = |what: &str, e: io::Error| {
            log::warn!("could not {what} {}: {e}", folder.display());
            NotPlaced::Failed
        };
        let before = downloaded.with_extension("before");
        remove(&before).map_err(|e| failed("make room for", e))?;
        let replaces = folder.exists();
        if replaces {
            let now = hashes_in(&folder).map_err(|e| failed("read", e))?;
            if replacing != Some(&now) {
                return Err(NotPlaced::UsersOwn);
            }
            when_free(|| fs::rename(&folder, &before)).map_err(|e| failed("replace", e))?;
        }
        if let Err(e) = when_free(|| fs::rename(downloaded, &folder)) {
            if replaces && let Err(e) = when_free(|| fs::rename(&before, &folder)) {
                log::warn!("could not put {} back: {e}", folder.display());
            }
            return Err(failed("write", e));
        }
        let _ = remove(&before);
        self.last_read.remove(&folder);
        Ok(self.changed(may_run))
    }

    /// Deletes a Plugin's folder, and what the Plugin stored if `and_data`. Fails with what is still there.
    pub fn delete(&mut self, id: &str, and_data: bool) -> Result<(), PathBuf> {
        if !is_plain_name(id) {
            return Ok(());
        }
        let folder = self.folders.plugins.as_ref().map(|plugins| plugins.join(id));
        if let Some(folder) = &folder {
            self.last_read.remove(folder);
        }
        self.forget(id);
        let stored = [&self.folders.data, &self.folders.cache].into_iter().filter(|_| and_data);
        let stored = stored.filter_map(|parent| Some(parent.as_ref()?.join(id)));
        let mut left = None;
        for path in folder.into_iter().chain(stored) {
            if let Err(e) = when_free(|| remove(&path)) {
                log::warn!("could not delete {}: {e}", path.display());
                left = left.or(Some(path));
            }
        }
        left.map_or(Ok(()), Err)
    }
}
