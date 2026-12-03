//! Writing to the Windows clipboard.

use std::{thread, time::Duration};

use windows::Win32::{
    Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND},
    System::{
        DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
        Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
    },
};

/// The clipboard format for UTF-16 text (`CF_UNICODETEXT`). Defined here rather than
/// pulling in the whole OLE part of the `windows` crate for one number.
const CF_UNICODETEXT: u32 = 13;

/// Put `text` on the clipboard, replacing what was there, on behalf of the window
/// `ours` (Windows documents that a clipboard emptied with no owning window may
/// refuse the new contents).
///
/// Only one program can have the clipboard open at a time, and clipboard managers
/// open it briefly after every copy, so a busy clipboard is tried a few more times.
pub fn copy_text(ours: isize, text: &str) -> windows::core::Result<()> {
    // Ready the text first, so a failure leaves the old clipboard contents alone.
    let block = text_block(text)?;
    let mut attempts_left = 5;
    loop {
        // SAFETY: plain Win32 call; a stale window handle just makes it fail. Closed
        // again below.
        match unsafe { OpenClipboard(Some(HWND(ours as *mut _))) } {
            Ok(()) => break,
            Err(_) if attempts_left > 0 => {
                attempts_left -= 1;
                thread::sleep(Duration::from_millis(10));
            }
            Err(e) => {
                // SAFETY: the block is still ours: Windows never saw it.
                unsafe {
                    let _ = GlobalFree(Some(block));
                }
                return Err(e);
            }
        }
    }
    // SAFETY: the clipboard is open. Once SetClipboardData succeeds Windows owns the
    // block; if anything fails before that it's still ours to free.
    let result =
        unsafe { EmptyClipboard().and_then(|()| SetClipboardData(CF_UNICODETEXT, Some(HANDLE(block.0))).map(|_| ())) };
    unsafe {
        if result.is_err() {
            let _ = GlobalFree(Some(block));
        }
        let _ = CloseClipboard();
    }
    result
}

/// `text` as a block of movable global memory in the clipboard's text format.
fn text_block(text: &str) -> windows::core::Result<HGLOBAL> {
    // Rust lesson: Rust strings are UTF-8; Windows wants UTF-16 ending in a 0.
    // `encode_utf16` converts, and `chain(once(0))` adds the terminator.
    let utf16: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: the block is sized for `utf16` and written only while locked; it's
    // freed here if locking fails.
    unsafe {
        let block = GlobalAlloc(GMEM_MOVEABLE, utf16.len() * size_of::<u16>())?;
        let target = GlobalLock(block) as *mut u16;
        if target.is_null() {
            let error = windows::core::Error::from_thread();
            let _ = GlobalFree(Some(block));
            return Err(error);
        }
        std::ptr::copy_nonoverlapping(utf16.as_ptr(), target, utf16.len());
        let _ = GlobalUnlock(block); // "fails" with no error when the lock count reaches 0
        Ok(block)
    }
}

#[cfg(test)]
mod tests {
    use windows::Win32::System::{DataExchange::GetClipboardData, Memory::GlobalSize};

    use super::*;

    /// What's on the clipboard as text, read back the Win32 way.
    fn clipboard_text() -> Option<String> {
        // SAFETY: the clipboard is open while its text block is read; the read stays
        // within the block's size (GlobalSize) and stops at the first 0.
        unsafe {
            OpenClipboard(None).ok()?;
            let text = GetClipboardData(CF_UNICODETEXT).ok().and_then(|handle| {
                let block = HGLOBAL(handle.0);
                let start = GlobalLock(block) as *const u16;
                if start.is_null() {
                    return None;
                }
                let units = std::slice::from_raw_parts(start, GlobalSize(block) / size_of::<u16>());
                let text = String::from_utf16_lossy(units.split(|&u| u == 0).next().unwrap_or_default());
                let _ = GlobalUnlock(block);
                Some(text)
            });
            let _ = CloseClipboard();
            text
        }
    }

    #[test]
    #[ignore = "replaces what's on your clipboard; run with --ignored"]
    fn copied_text_can_be_pasted_back() {
        copy_text(0, "approx. 22.0462262185 lbs → ✓").unwrap(); // no window of our own in a test

        assert_eq!(clipboard_text().as_deref(), Some("approx. 22.0462262185 lbs → ✓"));
    }
}
