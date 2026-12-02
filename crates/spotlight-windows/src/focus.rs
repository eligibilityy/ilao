//! Handing keyboard focus back to the app the person was using.
//!
//! The launcher window is parked off-screen instead of hidden (ADR-0005), and a parked
//! window keeps focus unless it gives it away. These functions do what Windows itself
//! does when a window is hidden: activate the previous app, or the next real one.

use windows::Win32::{
    Foundation::HWND,
    Graphics::Dwm::{DWMWA_CLOAK, DWMWA_CLOAKED, DwmGetWindowAttribute, DwmSetWindowAttribute},
    UI::WindowsAndMessaging::{
        GW_HWNDNEXT, GWL_EXSTYLE, GetForegroundWindow, GetTopWindow, GetWindow, GetWindowLongW,
        GetWindowTextLengthW, IsIconic, IsWindow, IsWindowVisible, SetForegroundWindow, WS_EX_TOOLWINDOW,
    },
};

/// The window that has keyboard focus right now (0 if none).
pub fn foreground() -> isize {
    unsafe { GetForegroundWindow() }.0 as isize
}

/// Give focus away from `ours`: to `preferred` if it is still a real window that isn't
/// ours, otherwise to the window Windows would pick next (see [`next_app_window`]).
pub fn give_focus_away(ours: isize, preferred: Option<isize>) {
    let target = preferred.filter(|&p| p != ours && is_window(p)).or_else(|| next_app_window(ours));
    if let Some(t) = target {
        // SAFETY: plain Win32 call; a stale handle just makes it fail.
        unsafe {
            let _ = SetForegroundWindow(hwnd(t));
        }
    }
}

/// Make `ours` the foreground window.
pub fn take_focus(ours: isize) {
    unsafe {
        let _ = SetForegroundWindow(hwnd(ours));
    }
}

/// Cloak or uncloak a window. Windows still composes a cloaked window (it lays out,
/// paints and keeps its frame) but never shows it.
pub fn set_cloaked(ours: isize, cloaked: bool) {
    let value: i32 = cloaked.into();
    unsafe {
        let _ = DwmSetWindowAttribute(hwnd(ours), DWMWA_CLOAK, &value as *const i32 as *const _, 4);
    }
}

/// The first top-level window in Z-order that a person would think of as an app
/// window: visible, not minimised, not a tool window, titled, and not "cloaked"
/// (Store apps keep invisible cloaked windows around). Never `ours`.
pub fn next_app_window(ours: isize) -> Option<isize> {
    unsafe {
        let mut h = GetTopWindow(None).ok()?;
        loop {
            let raw = h.0 as isize;
            if raw != ours && is_app_window(h) {
                return Some(raw);
            }
            h = GetWindow(h, GW_HWNDNEXT).ok()?;
        }
    }
}

unsafe fn is_app_window(h: HWND) -> bool {
    unsafe {
        let tool = (GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0) != 0;
        if tool || !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() || GetWindowTextLengthW(h) == 0 {
            return false;
        }
        let mut cloaked: u32 = 0;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut _, 4);
        cloaked == 0
    }
}

fn is_window(raw: isize) -> bool {
    unsafe { IsWindow(Some(hwnd(raw))) }.as_bool()
}

fn hwnd(raw: isize) -> HWND {
    HWND(raw as *mut _)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Needs a real desktop session with at least one app window open, so it's opt-in:
    // `cargo test -p spotlight-windows -- --ignored`
    #[test]
    #[ignore = "needs an interactive Windows desktop"]
    fn finds_a_real_app_window_that_is_not_ours() {
        let ours = foreground();
        let next = next_app_window(ours).expect("some app window is open");
        assert_ne!(next, ours);
        assert!(is_window(next));
    }

    #[test]
    fn a_dead_handle_is_not_a_window() {
        assert!(!is_window(0x7fff_fff0));
    }
}
