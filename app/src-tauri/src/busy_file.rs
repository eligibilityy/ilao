use std::{fs, io, path::Path, thread, time::Duration};

pub fn read_when_free(path: &Path) -> io::Result<Vec<u8>> {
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
