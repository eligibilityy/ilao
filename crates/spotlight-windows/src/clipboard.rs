//! Writing to the Windows clipboard.

use std::{thread, time::Duration};

use windows::Win32::{
    Foundation::{GlobalFree, HANDLE},
    System::{
        DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
        Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
    },
};

/// The clipboard format for UTF-16 text (`CF_UNICODETEXT`). Defined here rather than
/// pulling in the whole OLE part of the `windows` crate for one number.
const CF_UNICODETEXT: u32 = 13;

/// Put `text` on the clipboard, replacing what was there.
///
/// Only one program can have the clipboard open at a time, and clipboard managers
/// open it briefly after every copy, so a busy clipboard is tried a few more times.
pub fn copy_text(text: &str) -> windows::core::Result<()> {
    let mut attempts_left = 5;
    loop {
        // SAFETY: no window owns the clipboard (None); closed again below.
        match unsafe { OpenClipboard(None) } {
            Ok(()) => break,
            Err(_) if attempts_left > 0 => {
                attempts_left -= 1;
                thread::sleep(Duration::from_millis(10));
            }
            Err(e) => return Err(e),
        }
    }
    let result = put_text(text);
    // SAFETY: we opened it above.
    unsafe {
        let _ = CloseClipboard();
    }
    result
}

/// Replace the open clipboard's contents with `text`.
fn put_text(text: &str) -> windows::core::Result<()> {
    // Rust lesson: Rust strings are UTF-8; Windows wants UTF-16 ending in a 0.
    // `encode_utf16` converts, and `chain(once(0))` adds the terminator.
    let utf16: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: the clipboard is open (copy_text). The memory block is sized for
    // `utf16` and written only while locked. Once SetClipboardData succeeds Windows
    // owns the block; until then it's ours to free.
    unsafe {
        EmptyClipboard()?;
        let block = GlobalAlloc(GMEM_MOVEABLE, utf16.len() * size_of::<u16>())?;
        let target = GlobalLock(block) as *mut u16;
        if target.is_null() {
            let _ = GlobalFree(Some(block));
            return Err(windows::core::Error::from_thread());
        }
        std::ptr::copy_nonoverlapping(utf16.as_ptr(), target, utf16.len());
        let _ = GlobalUnlock(block); // "fails" with no error when the lock count reaches 0
        if let Err(e) = SetClipboardData(CF_UNICODETEXT, Some(HANDLE(block.0))) {
            let _ = GlobalFree(Some(block));
            return Err(e);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use windows::Win32::System::DataExchange::GetClipboardData;

    use super::*;

    /// What's on the clipboard as text, read back the Win32 way.
    fn clipboard_text() -> String {
        // SAFETY: open, read the text handle while locked, close.
        unsafe {
            OpenClipboard(None).unwrap();
            let handle = GetClipboardData(CF_UNICODETEXT).unwrap();
            let start = GlobalLock(windows::Win32::Foundation::HGLOBAL(handle.0)) as *const u16;
            let len = (0..).take_while(|&i| *start.add(i) != 0).count();
            let text = String::from_utf16_lossy(std::slice::from_raw_parts(start, len));
            let _ = GlobalUnlock(windows::Win32::Foundation::HGLOBAL(handle.0));
            let _ = CloseClipboard();
            text
        }
    }

    #[test]
    #[ignore = "replaces what's on your clipboard; run with --ignored"]
    fn copied_text_can_be_pasted_back() {
        copy_text("approx. 22.0462262185 lbs → ✓").unwrap();

        assert_eq!(clipboard_text(), "approx. 22.0462262185 lbs → ✓");
    }
}
