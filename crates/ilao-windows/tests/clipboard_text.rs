#![cfg(windows)]

use std::{
    sync::{Mutex, MutexGuard, Once, mpsc},
    thread,
    time::{Duration, Instant},
};

use ilao_plugin_host::ClipboardBusy;
use ilao_windows::clipboard::{copy_text, current_text};
use windows::{
    Win32::{
        Foundation::{HANDLE, HGLOBAL, HWND},
        System::{
            DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData},
            Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
            StationsAndDesktops::{
                CreateDesktopW, CreateWindowStationW, DESKTOP_CONTROL_FLAGS, SetProcessWindowStation, SetThreadDesktop,
            },
        },
        UI::WindowsAndMessaging::{CreateWindowExW, HWND_MESSAGE, WINDOW_EX_STYLE, WINDOW_STYLE},
    },
    core::{HSTRING, PCWSTR, w},
};

const MAXIMUM_ALLOWED: u32 = 0x0200_0000;

const CF_UNICODETEXT: u32 = 13;

static CLIPBOARD: Mutex<()> = Mutex::new(());
static MOVED: Once = Once::new();

fn a_clipboard_of_our_own() -> MutexGuard<'static, ()> {
    let turn = CLIPBOARD.lock().unwrap_or_else(|e| e.into_inner());
    // SAFETY: plain Win32 calls; this process only runs this file's tests.
    MOVED.call_once(|| unsafe {
        let station = CreateWindowStationW(PCWSTR::null(), 0, MAXIMUM_ALLOWED, None).expect("a window station");
        SetProcessWindowStation(station).expect("its own clipboard");
    });
    turn
}

fn while_another_app(does: impl FnOnce(HWND) + Send + 'static, test: impl FnOnce()) {
    let (ready, started) = mpsc::channel();
    let (finish, finished) = mpsc::channel::<()>();
    let app = thread::spawn(move || {
        // SAFETY: plain Win32 calls; the window belongs to this thread, which never answers its messages.
        unsafe {
            let desktop =
                CreateDesktopW(w!("ilao-test"), PCWSTR::null(), None, DESKTOP_CONTROL_FLAGS(0), MAXIMUM_ALLOWED, None);
            SetThreadDesktop(desktop.unwrap()).unwrap();
            let (style, ex_style) = (WINDOW_STYLE(0), WINDOW_EX_STYLE(0));
            let parent = Some(HWND_MESSAGE);
            let window = CreateWindowExW(ex_style, w!("STATIC"), None, style, 0, 0, 0, 0, parent, None, None, None);
            does(window.unwrap());
        }
        ready.send(()).unwrap();
        let _ = finished.recv();
        // SAFETY: plain Win32 call; it fails harmlessly if the clipboard isn't open.
        unsafe {
            let _ = CloseClipboard();
        }
    });
    started.recv().unwrap();
    test();
    drop(finish);
    app.join().unwrap();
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
    let _turn = a_clipboard_of_our_own();

    clear();
    assert_eq!(current_text(), Ok(None), "an empty clipboard");
    add("PNG", 1);
    assert_eq!(current_text(), Ok(None), "no text");

    for text in ["22 lbs → ✓", "two\r\nlines", "  "] {
        copy_text(0, text).unwrap();
        assert_eq!(current_text(), Ok(Some(text.into())));
    }
    copy_text(0, "").unwrap();
    assert_eq!(current_text(), Ok(None), "empty text");

    for (mark, value, kept_out) in [
        ("ExcludeClipboardContentFromMonitorProcessing", 0, true),
        ("Clipboard Viewer Ignore", 0, true),
        ("CanIncludeInClipboardHistory", 0, true),
        ("CanIncludeInClipboardHistory", 1, false),
    ] {
        copy_text(0, "secret").unwrap();
        add(mark, value);
        assert_eq!(current_text() == Ok(None), kept_out, "{mark}: {value}");
    }
}

#[test]
fn plugins_reading_at_the_same_time_all_get_the_text() {
    let _turn = a_clipboard_of_our_own();
    let text = "long ".repeat(2_000);
    copy_text(0, &text).unwrap();

    let read_often = || (0..20).map(|_| current_text()).filter(|read| *read != Ok(Some(text.clone()))).collect();
    let missed: Vec<Result<Option<String>, ClipboardBusy>> = thread::scope(|s| {
        let readers: Vec<_> = (0..4).map(|_| s.spawn(read_often)).collect();
        readers.into_iter().flat_map(|r| -> Vec<_> { r.join().unwrap() }).collect()
    });

    assert_eq!(missed, []);
}

#[test]
fn a_clipboard_another_app_keeps_open_is_busy_rather_than_empty() {
    let _turn = a_clipboard_of_our_own();
    copy_text(0, "there").unwrap();

    // SAFETY: plain Win32 call; `while_another_app` closes it.
    let keep_open = |window| unsafe { OpenClipboard(Some(window)).unwrap() };
    while_another_app(keep_open, || assert_eq!(current_text(), Err(ClipboardBusy)));

    assert_eq!(current_text(), Ok(Some("there".into())));
}

#[test]
fn text_promised_by_an_app_that_stopped_answering_isnt_waited_for() {
    let _turn = a_clipboard_of_our_own();
    // SAFETY: plain Win32 calls, closed again; giving no block promises to render the text when asked.
    let promise_text = |window| unsafe {
        OpenClipboard(Some(window)).unwrap();
        EmptyClipboard().unwrap();
        let _ = SetClipboardData(CF_UNICODETEXT, None);
        CloseClipboard().unwrap();
    };

    while_another_app(promise_text, || {
        let started = Instant::now();
        assert_eq!(current_text(), Err(ClipboardBusy));
        assert!(started.elapsed() < Duration::from_secs(2));
    });
}
