use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    Graphics::Dwm::{
        DWMWA_BORDER_COLOR, DWMWA_CLOAK, DWMWA_COLOR_DEFAULT, DWMWA_COLOR_NONE, DWMWA_WINDOW_CORNER_PREFERENCE,
        DWMWCP_DEFAULT, DWMWCP_DONOTROUND, DwmSetWindowAttribute,
    },
    UI::{
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::{
            HWND_TOPMOST, SC_KEYMENU, SPI_GETCLIENTAREAANIMATION, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
            SWP_SHOWWINDOW, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SetWindowPos, SystemParametersInfoW, WM_SYSCOMMAND,
        },
    },
};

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

pub fn resize(ours: isize, width: i32, height: i32) {
    // SAFETY: plain Win32 call on our own window; a stale handle just makes it fail.
    unsafe {
        let _ =
            SetWindowPos(HWND(ours as *mut _), None, 0, 0, width, height, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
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

/// The device pixels closest to `logical` at or below it that come to a whole number of CSS pixels at `scale`, so the page is laid out exactly as big as the window.
pub fn whole_css_pixels(logical: f64, scale: f64) -> i32 {
    let most = (logical * scale + 1e-6).floor() as i32;
    let whole = |device: &i32| {
        let css = *device as f64 / scale;
        (css - css.round()).abs() < 1e-6
    };
    (most.saturating_sub(100).max(1)..=most).rev().find(whole).unwrap_or(most)
}

#[cfg(test)]
mod tests {
    use super::whole_css_pixels;

    #[test]
    fn at_100_percent_the_size_is_unchanged() {
        assert_eq!(whole_css_pixels(750.0, 1.0), 750);
    }

    #[test]
    fn at_125_percent_the_size_is_a_multiple_of_5_device_pixels() {
        assert_eq!(whole_css_pixels(750.0, 1.25), 935);
        assert_eq!(whole_css_pixels(475.0, 1.25), 590);
        assert_eq!(whole_css_pixels(920.0, 1.25), 1150);
    }

    #[test]
    fn at_150_and_175_percent_it_lands_on_whole_css_pixels() {
        assert_eq!(whole_css_pixels(475.0, 1.5), 711);
        assert_eq!(whole_css_pixels(475.0, 1.75), 826);
    }
}
