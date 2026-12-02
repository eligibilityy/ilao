//! Window composition and keyboard quirks of the launcher's own window.

use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    Graphics::Dwm::{DWMWA_CLOAK, DwmSetWindowAttribute},
    UI::{
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::{SC_KEYMENU, WM_SYSCOMMAND},
    },
};

/// Cloak or uncloak a window. Windows still composes a cloaked window (it lays out,
/// paints and keeps its frame) but never shows it.
pub fn set_cloaked(ours: isize, cloaked: bool) {
    let value: i32 = cloaked.into();
    // SAFETY: plain Win32 call with a 4-byte value; a stale handle just makes it fail.
    unsafe {
        let _ = DwmSetWindowAttribute(HWND(ours as *mut _), DWMWA_CLOAK, &value as *const i32 as *const _, 4);
    }
}

/// Stop Alt from ever opening the window's (invisible) system menu.
///
/// Windows opens it when Alt is pressed and released with no other key between. With
/// Alt+Space as the hotkey that happens by accident: hiding with Alt+Space leaves the
/// launcher having seen Alt go down but not up, and if Alt is then let go before
/// Space on the next open, the launcher sees the release and enters menu mode. The
/// next key beeps and is swallowed. The launcher has no menu, so the keyboard-menu
/// command is simply dropped.
///
/// Call on the thread that owns the window.
pub fn disable_alt_menu(ours: isize) {
    // SAFETY: subclassing our own window on its own thread; the procedure below only
    // drops one message and passes everything else on unchanged.
    unsafe {
        let _ = SetWindowSubclass(HWND(ours as *mut _), Some(drop_keyboard_menu), 1, 0);
    }
}

unsafe extern "system" fn drop_keyboard_menu(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    // The low four bits of a system command are used by Windows itself.
    if msg == WM_SYSCOMMAND && (wparam.0 as u32 & 0xFFF0) == SC_KEYMENU {
        return LRESULT(0);
    }
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}
