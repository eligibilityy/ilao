use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromPoint},
    UI::{
        HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::{SPI_SETWORKAREA, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_SETTINGCHANGE},
    },
};

const MARGIN: f64 = 16.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Monitor {
    pub bounds: Area,
    pub work: Area,
    pub scale: f64,
}

impl Monitor {
    /// Where a window of this size in CSS pixels goes: centred, a fifth of the way down, and always inside the work area.
    pub fn place(&self, width: f64, height: f64) -> Area {
        let device = |css: f64| (css * self.scale).round() as i32;
        let margin = device(MARGIN);
        let width = device(width).min(self.work.width - 2 * margin).max(1);
        let height = device(height).min(self.work.height - 2 * margin).max(1);
        let within = |at: i32, start: i32, room: i32, size: i32| {
            at.min(start + room - margin - size).max(start + margin.min((room - size).max(0)))
        };
        Area {
            x: within(self.bounds.x + (self.bounds.width - width) / 2, self.work.x, self.work.width, width),
            y: within(self.bounds.y + self.bounds.height / 5, self.work.y, self.work.height, height),
            width,
            height,
        }
    }
}

pub fn primary_monitor() -> Option<Monitor> {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let (mut dpi, mut dpi_y) = (0, 0);
    // SAFETY: plain Win32 queries; `info` carries its size and both DPI values outlive the call.
    unsafe {
        let monitor = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY);
        GetMonitorInfoW(monitor, &mut info).ok().ok()?;
        GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut dpi_y).ok()?;
    }
    let area = |r: RECT| Area { x: r.left, y: r.top, width: r.right - r.left, height: r.bottom - r.top };
    Some(Monitor { bounds: area(info.rcMonitor), work: area(info.rcWork), scale: dpi as f64 / 96.0 })
}

/// Calls `changed` on the window's own thread after its scaling, a monitor or the work area changed and every other handler has finished.
pub fn on_display_change(ours: isize, changed: impl Fn() + 'static) {
    let changed: Box<Box<dyn Fn()>> = Box::new(Box::new(changed));
    // SAFETY: subclasses our own window on its own thread. The callback is leaked, so the
    // pointer the procedure reads stays valid for as long as the window lives.
    unsafe {
        let _ = SetWindowSubclass(HWND(ours as *mut _), Some(follow_display), 2, Box::into_raw(changed) as usize);
    }
}

unsafe extern "system" fn follow_display(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _id: usize,
    changed: usize,
) -> LRESULT {
    let result = unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
    let work_area = msg == WM_SETTINGCHANGE && wparam.0 as u32 == SPI_SETWORKAREA.0;
    if msg == WM_DPICHANGED || msg == WM_DISPLAYCHANGE || work_area {
        // SAFETY: `changed` is the callback `on_display_change` leaked.
        let changed = unsafe { &*(changed as *const Box<dyn Fn()>) };
        changed();
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, rc::Rc};
    use windows::{
        Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, SendMessageW, WINDOW_EX_STYLE, WM_SIZE, WS_POPUP,
        },
        core::w,
    };

    const LAUNCHER: (f64, f64) = (750.0, 475.0);
    const SETTINGS: (f64, f64) = (920.0, 620.0);

    fn monitor(width: i32, height: i32, percent: i32) -> Monitor {
        let scale = percent as f64 / 100.0;
        let taskbar = (48.0 * scale) as i32;
        Monitor {
            bounds: Area { x: 0, y: 0, width, height },
            work: Area { x: 0, y: 0, width, height: height - taskbar },
            scale,
        }
    }

    #[test]
    fn it_is_centred_a_fifth_of_the_way_down_at_its_full_size() {
        let at = monitor(1920, 1080, 125).place(LAUNCHER.0, LAUNCHER.1);
        assert_eq!(at, Area { x: 491, y: 216, width: 938, height: 594 });
    }

    #[test]
    fn a_custom_scale_keeps_the_full_size() {
        let at = monitor(1920, 1080, 137).place(LAUNCHER.0, LAUNCHER.1);
        assert_eq!((at.width, at.height), (1028, 651));
    }

    #[test]
    fn it_moves_up_to_stay_above_the_taskbar() {
        let at = monitor(1920, 1080, 150).place(SETTINGS.0, SETTINGS.1);
        assert_eq!(at, Area { x: 270, y: 54, width: 1380, height: 930 });
    }

    #[test]
    fn it_shrinks_to_fit_a_small_scaled_screen() {
        let at = monitor(1366, 768, 150).place(SETTINGS.0, SETTINGS.1);
        assert_eq!(at, Area { x: 24, y: 24, width: 1318, height: 648 });
    }

    #[test]
    fn it_stays_clear_of_a_taskbar_at_the_top_or_the_side() {
        let mut screen = monitor(1366, 768, 100);
        screen.work = Area { x: 300, y: 100, width: 1066, height: 668 };
        let at = screen.place(SETTINGS.0, SETTINGS.1);
        assert_eq!(at, Area { x: 316, y: 132, width: 920, height: 620 });
    }

    #[test]
    fn it_stays_inside_the_work_area_at_every_scale() {
        for (width, height) in [(800, 600), (1280, 720), (1366, 768), (1920, 1080), (1080, 1920), (3840, 2160)] {
            for percent in 100..=500 {
                for size in [LAUNCHER, SETTINGS, (380.0, 168.0)] {
                    let screen = monitor(width, height, percent);
                    let (at, work) = (screen.place(size.0, size.1), screen.work);
                    let inside = at.x >= work.x
                        && at.y >= work.y
                        && at.x + at.width <= work.x + work.width
                        && at.y + at.height <= work.y + work.height;
                    assert!(inside && at.width > 0 && at.height > 0, "{width}x{height} at {percent}%: {at:?}");
                }
            }
        }
    }

    #[test]
    fn the_real_primary_monitor_has_a_size_and_a_scale() {
        let monitor = primary_monitor().expect("a primary monitor");
        assert!(monitor.bounds.width > 0 && monitor.work.height > 0 && monitor.scale >= 1.0, "{monitor:?}");
    }

    #[test]
    fn it_reports_scaling_monitor_and_work_area_changes_after_the_windows_own_handler() {
        let seen = Rc::new(RefCell::new(vec![]));
        unsafe extern "system" fn own_handler(
            hwnd: HWND,
            msg: u32,
            wparam: WPARAM,
            lparam: LPARAM,
            _id: usize,
            seen: usize,
        ) -> LRESULT {
            if msg == WM_DPICHANGED {
                unsafe { &*(seen as *const RefCell<Vec<&str>>) }.borrow_mut().push("the window's own");
                return LRESULT(0);
            }
            unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
        }
        // SAFETY: a window this test creates, uses and destroys on its own thread; `seen` outlives it.
        unsafe {
            let window =
                CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), None, WS_POPUP, 0, 0, 10, 10, None, None, None, None)
                    .unwrap();
            let _ = SetWindowSubclass(window, Some(own_handler), 1, Rc::as_ptr(&seen) as usize);
            let reported = seen.clone();
            on_display_change(window.0 as isize, move || reported.borrow_mut().push("ours"));

            SendMessageW(window, WM_DPICHANGED, None, None);
            assert_eq!(*seen.borrow(), ["the window's own", "ours"]);
            SendMessageW(window, WM_DISPLAYCHANGE, None, None);
            SendMessageW(window, WM_SETTINGCHANGE, Some(WPARAM(SPI_SETWORKAREA.0 as usize)), None);
            assert_eq!(seen.borrow().len(), 4);
            SendMessageW(window, WM_SETTINGCHANGE, None, None);
            SendMessageW(window, WM_SIZE, None, None);
            assert_eq!(seen.borrow().len(), 4, "other messages don't count");
            let _ = DestroyWindow(window);
        }
    }
}
