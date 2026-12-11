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
            SWP_SHOWWINDOW, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SetWindowPos, SystemParametersInfoW, WM_NCACTIVATE,
            WM_NCPAINT, WM_SYSCOMMAND,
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

/// Keeps Windows from drawing its own frame. It draws an old one, with a title bar, on any window cut to a shape.
pub fn draw_no_frame(ours: isize) {
    // SAFETY: subclasses our own window on its own thread. The procedure below drops or
    // changes only the messages that draw the frame.
    unsafe {
        let _ = SetWindowSubclass(HWND(ours as *mut _), Some(skip_frame), 3, 0);
    }
}

const WM_NCUAHDRAWCAPTION: u32 = 0xAE;
const WM_NCUAHDRAWFRAME: u32 = 0xAF;
const DRAW_NOTHING: LPARAM = LPARAM(-1);

unsafe extern "system" fn skip_frame(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    _data: usize,
) -> LRESULT {
    match msg {
        WM_NCPAINT | WM_NCUAHDRAWCAPTION | WM_NCUAHDRAWFRAME => LRESULT(0),
        WM_NCACTIVATE => unsafe { DefSubclassProc(hwnd, msg, wparam, DRAW_NOTHING) },
        _ => unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) },
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, rc::Rc};
    use windows::{
        Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, SendMessageW, WINDOW_EX_STYLE, WS_OVERLAPPEDWINDOW,
        },
        core::w,
    };

    #[test]
    fn windows_draws_no_frame_of_its_own_on_a_window_cut_to_a_shape() {
        let seen = Rc::new(RefCell::new(Vec::<(u32, isize)>::new()));
        unsafe extern "system" fn below(
            hwnd: HWND,
            msg: u32,
            wparam: WPARAM,
            lparam: LPARAM,
            _id: usize,
            seen: usize,
        ) -> LRESULT {
            if msg == WM_NCPAINT || msg == WM_NCACTIVATE {
                unsafe { &*(seen as *const RefCell<Vec<(u32, isize)>>) }.borrow_mut().push((msg, lparam.0));
                return LRESULT(1);
            }
            unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
        }
        // SAFETY: a window this test creates, uses and destroys on its own thread; `seen` outlives it.
        unsafe {
            let window = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                None,
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                200,
                200,
                None,
                None,
                None,
                None,
            )
            .unwrap();
            let ours = window.0 as isize;
            let _ = SetWindowSubclass(window, Some(below), 7, Rc::as_ptr(&seen) as usize);
            draw_no_frame(ours);
            show_only(ours, Some(Area { x: 50, y: 50, width: 100, height: 100 }));
            seen.borrow_mut().clear();

            SendMessageW(window, WM_NCPAINT, Some(WPARAM(1)), None);
            assert_eq!(*seen.borrow(), []);

            let answer = SendMessageW(window, WM_NCACTIVATE, Some(WPARAM(1)), None);
            assert_eq!(*seen.borrow(), [(WM_NCACTIVATE, -1)], "passed on, asking for nothing to be drawn");
            assert_eq!(answer, LRESULT(1));
            let _ = DestroyWindow(window);
        }
    }
}
