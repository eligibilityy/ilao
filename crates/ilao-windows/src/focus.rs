use std::time::Duration;

use windows::Win32::{
    Foundation::HWND,
    Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute},
    UI::Input::KeyboardAndMouse::{INPUT, INPUT_MOUSE, SendInput},
    UI::WindowsAndMessaging::{
        GW_HWNDNEXT, GWL_EXSTYLE, GetForegroundWindow, GetTopWindow, GetWindow, GetWindowLongW, GetWindowTextLengthW,
        IsIconic, IsWindow, IsWindowVisible, SetForegroundWindow, WS_EX_TOOLWINDOW,
    },
};

pub(crate) const WAIT_FOR_FOCUS: Duration = Duration::from_millis(500);

pub fn foreground() -> isize {
    unsafe { GetForegroundWindow() }.0 as isize
}

pub fn foreground_other_than(ours: isize) -> Option<isize> {
    let fg = foreground();
    (fg != ours && fg != 0).then_some(fg)
}

pub fn give_focus_away(ours: isize, preferred: Option<isize>) {
    let target = preferred
        .filter(|&p| p != ours && is_window(p) && unsafe { is_app_window(hwnd(p)) })
        .or_else(|| next_app_window(ours));
    if let Some(t) = target {
        // SAFETY: plain Win32 call; a stale handle just makes it fail.
        unsafe {
            let _ = SetForegroundWindow(hwnd(t));
        }
    }
}

pub fn take_focus(ours: isize) {
    unsafe {
        let _ = SetForegroundWindow(hwnd(ours));
    }
}

pub(crate) fn give_focus_to(app: isize) {
    // SAFETY: plain Win32 call; a stale handle just makes it fail.
    unsafe {
        let _ = SetForegroundWindow(hwnd(app));
    }
}

pub(crate) fn take_focus_back(ours: isize) {
    let nothing = INPUT { r#type: INPUT_MOUSE, ..Default::default() };
    // SAFETY: plain Win32 call with a correctly sized input.
    unsafe { SendInput(&[nothing], size_of::<INPUT>() as i32) };
    take_focus(ours);
}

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
