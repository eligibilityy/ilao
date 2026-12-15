#![cfg(windows)]

use ilao_windows::clipboard::{copy_text, current_text};
use windows::{
    Win32::{
        Foundation::{HANDLE, HGLOBAL},
        System::{
            DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData},
            Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
            StationsAndDesktops::{CreateWindowStationW, SetProcessWindowStation},
        },
    },
    core::{HSTRING, PCWSTR},
};

const MAXIMUM_ALLOWED: u32 = 0x0200_0000;

fn use_a_clipboard_of_our_own() {
    // SAFETY: plain Win32 calls; this process only runs this file's one test.
    unsafe {
        let station = CreateWindowStationW(PCWSTR::null(), 0, MAXIMUM_ALLOWED, None).expect("a window station");
        SetProcessWindowStation(station).expect("its own clipboard");
    }
}

fn clear() {
    // SAFETY: plain Win32 calls, closed again at once.
    unsafe {
        OpenClipboard(None).unwrap();
        EmptyClipboard().unwrap();
        CloseClipboard().unwrap();
    }
}

fn add(format: &str, value: u32) {
    // SAFETY: the block holds the four bytes written to it, and Windows owns it afterwards.
    unsafe {
        let block: HGLOBAL = GlobalAlloc(GMEM_MOVEABLE, 4).unwrap();
        (GlobalLock(block) as *mut u32).write(value);
        let _ = GlobalUnlock(block);
        OpenClipboard(None).unwrap();
        SetClipboardData(RegisterClipboardFormatW(&HSTRING::from(format)), Some(HANDLE(block.0))).unwrap();
        CloseClipboard().unwrap();
    }
}

#[test]
fn only_text_that_isnt_marked_to_be_kept_out_of_the_history_is_read() {
    use_a_clipboard_of_our_own();

    clear();
    assert_eq!(current_text(), None, "an empty clipboard");
    add("PNG", 1);
    assert_eq!(current_text(), None, "no text");

    for text in ["22 lbs → ✓", "two\r\nlines", "  "] {
        copy_text(0, text).unwrap();
        assert_eq!(current_text().as_deref(), Some(text));
    }
    copy_text(0, "").unwrap();
    assert_eq!(current_text(), None, "empty text");

    for (mark, value, kept_out) in [
        ("ExcludeClipboardContentFromMonitorProcessing", 0, true),
        ("Clipboard Viewer Ignore", 0, true),
        ("CanIncludeInClipboardHistory", 0, true),
        ("CanIncludeInClipboardHistory", 1, false),
    ] {
        copy_text(0, "secret").unwrap();
        add(mark, value);
        assert_eq!(current_text().is_none(), kept_out, "{mark}: {value}");
    }
}
