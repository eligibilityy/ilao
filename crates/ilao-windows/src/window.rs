use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    Graphics::Dwm::{
        DWMWA_BORDER_COLOR, DWMWA_CLOAK, DWMWA_COLOR_DEFAULT, DWMWA_COLOR_NONE, DWMWA_WINDOW_CORNER_PREFERENCE,
        DWMWCP_DEFAULT, DWMWCP_DONOTROUND, DwmSetWindowAttribute,
    },
    Graphics::Gdi::{CreateRectRgn, SetWindowRgn},
    UI::{
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::{
            HWND_TOPMOST, SC_KEYMENU, SPI_GETCLIENTAREAANIMATION, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
            SWP_SHOWWINDOW, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SetWindowPos, SystemParametersInfoW, WM_SYSCOMMAND,
        },
    },
};

use crate::placement::Area;

pub fn set_cloaked(ours: isize, cloaked: bool) {
    let value: i32 = cloaked.into();
    // SAFETY: plain Win32 call with a 4-byte value; a stale handle just makes it fail.
    unsafe {
        let _ = DwmSetWindowAttribute(HWND(ours as *mut _), DWMWA_CLOAK, &value as *const i32 as *const _, 4);
    }
}

pub fn set_own_corners(ours: isize, own: bool) {
    let corners = if own { DWMWCP_DONOTROUND } else { DWMWCP_DEFAULT };
    let border = if own { DWMWA_COLOR_NONE } else { DWMWA_COLOR_DEFAULT };
    // SAFETY: plain Win32 calls with 4-byte values; a stale handle just makes them fail.
    unsafe {
        let h = HWND(ours as *mut _);
        let _ = DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE, &corners as *const _ as *const _, 4);
        let _ = DwmSetWindowAttribute(h, DWMWA_BORDER_COLOR, &border as *const u32 as *const _, 4);
    }
}

pub fn show_on_top_without_focus(ours: isize, x: i32, y: i32) {
    // SAFETY: plain Win32 call on our own window; a stale handle just makes it fail.
    unsafe {
        let _ = SetWindowPos(
            HWND(ours as *mut _),
            Some(HWND_TOPMOST),
            x,
            y,
            0,
            0,
            SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
}

pub fn place(ours: isize, x: i32, y: i32, width: i32, height: i32) {
    // SAFETY: plain Win32 call on our own window; a stale handle just makes it fail.
    unsafe {
        let _ = SetWindowPos(HWND(ours as *mut _), None, x, y, width, height, SWP_NOZORDER | SWP_NOACTIVATE);
    }
}

/// Cuts the window down to `part`, measured from its own corner: the rest isn't drawn and clicks there go to what is behind it.
pub fn show_only(ours: isize, part: Option<Area>) {
    // SAFETY: plain Win32 calls on our own window. Windows owns the region once it is set.
    unsafe {
        let region = part.map(|p| CreateRectRgn(p.x, p.y, p.x + p.width, p.y + p.height));
        SetWindowRgn(HWND(ours as *mut _), region, true);
    }
}

pub fn animations_on() -> bool {
    let mut on = windows::core::BOOL(1);
    // SAFETY: SPI_GETCLIENTAREAANIMATION writes one BOOL to the pointer given.
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(&mut on as *mut _ as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
    }
    on.as_bool()
}

pub fn disable_alt_menu(ours: isize) {
    // SAFETY: subclasses our own window on its own thread. The procedure below only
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
    if msg == WM_SYSCOMMAND && (wparam.0 as u32 & 0xFFF0) == SC_KEYMENU {
        return LRESULT(0);
    }
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}
