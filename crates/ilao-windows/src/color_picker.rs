mod magnifier;

use std::{cell::RefCell, sync::Once};

use ilao_core::Color;
use magnifier::{Area, Look, Magnifier, Picture, pixel_at};
use windows::{
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::{
            Dwm::DwmFlush,
            Gdi::{
                ANTIALIASED_QUALITY, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BeginPaint, BitBlt, CLIP_DEFAULT_PRECIS,
                CreateCompatibleDC, CreateDIBSection, CreateFontW, DEFAULT_CHARSET, DIB_RGB_COLORS, DT_LEFT,
                DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject, DrawTextW, EndPaint, FW_SEMIBOLD,
                GdiFlush, GetDC, GetMonitorInfoW, HBITMAP, HDC, HGDIOBJ, InvalidateRect, MONITOR_DEFAULTTONEAREST,
                MONITORINFO, MonitorFromPoint, OUT_DEFAULT_PRECIS, PAINTSTRUCT, ReleaseDC, SRCCOPY, SelectObject,
                SetBkMode, SetTextColor, TRANSPARENT,
            },
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::{
                DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, MDT_EFFECTIVE_DPI,
                SetThreadDpiAwarenessContext,
            },
            Input::KeyboardAndMouse::{VK_DOWN, VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT, VK_SPACE, VK_UP},
            WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW,
                GetSystemMetrics, MSG, PostQuitMessage, RegisterClassW, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
                SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SW_SHOW, SetCursor, SetCursorPos, ShowWindow, WA_INACTIVE,
                WM_ACTIVATE, WM_CLOSE, WM_DISPLAYCHANGE, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP,
                WM_MOUSEMOVE, WM_PAINT, WM_RBUTTONUP, WM_SETCURSOR, WNDCLASSW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
                WS_POPUP,
            },
        },
    },
    core::{PCWSTR, w},
};

use crate::focus;

const CLASS: PCWSTR = w!("IlaoColorPicker");
const TEXT_HEIGHT: f64 = 15.0;
const ALREADY_DOWN: isize = 1 << 30;

thread_local! {
    static PICKER: RefCell<Option<Picker>> = const { RefCell::new(None) };
}

pub fn pick(done: impl FnOnce(Option<Color>) + Send + 'static) {
    std::thread::spawn(move || {
        let picked = pick_here().unwrap_or_else(|e| {
            log::warn!("could not show the color picker: {e}");
            None
        });
        done(picked);
    });
}

struct Picker {
    screens: Area,
    still: Bitmap,
    drawn: Bitmap,
    look: Look,
    magnifier: Option<Magnifier>,
    pressed: bool,
    picked: Option<Color>,
}

struct Bitmap {
    dc: HDC,
    bitmap: HBITMAP,
    before: HGDIOBJ,
    pixels: *mut u32,
    width: i32,
    height: i32,
}

impl Bitmap {
    fn new(width: i32, height: i32) -> windows::core::Result<Self> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        // SAFETY: the bitmap is selected into a DC of its own. Both are freed together on drop.
        unsafe {
            let dc = CreateCompatibleDC(None);
            let mut pixels = std::ptr::null_mut();
            let bitmap = match CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut pixels, None, 0) {
                Ok(bitmap) => bitmap,
                Err(e) => {
                    let _ = DeleteDC(dc);
                    return Err(e);
                }
            };
            let before = SelectObject(dc, bitmap.into());
            Ok(Self { dc, bitmap, before, pixels: pixels.cast(), width, height })
        }
    }

    fn whole(&self) -> Area {
        Area { left: 0, top: 0, right: self.width, bottom: self.height }
    }

    fn pixels(&self) -> &[u32] {
        // SAFETY: Windows made the section `width` × `height` pixels of 4 bytes, and GDI is done with it after the
        // flush.
        unsafe {
            let _ = GdiFlush();
            std::slice::from_raw_parts(self.pixels, (self.width * self.height) as usize)
        }
    }

    fn picture(&mut self) -> Picture<'_> {
        // SAFETY: as in `pixels`, and `self` is borrowed for as long as the picture lives.
        let pixels = unsafe {
            let _ = GdiFlush();
            std::slice::from_raw_parts_mut(self.pixels, (self.width * self.height) as usize)
        };
        Picture { width: self.width, height: self.height, pixels }
    }

    fn copy_from(&self, from: HDC, part: Area, x: i32, y: i32) -> windows::core::Result<()> {
        copy(from, (x, y), self.dc, part)
    }
}

impl Drop for Bitmap {
    fn drop(&mut self) {
        // SAFETY: made together in `new` and not used after this.
        unsafe {
            SelectObject(self.dc, self.before);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

fn copy(from: HDC, (x, y): (i32, i32), to: HDC, part: Area) -> windows::core::Result<()> {
    let (width, height) = (part.right - part.left, part.bottom - part.top);
    // SAFETY: plain GDI call on two live DCs.
    unsafe { BitBlt(to, part.left, part.top, width, height, Some(from), x, y, SRCCOPY) }
}

fn pick_here() -> windows::core::Result<Option<Color>> {
    // SAFETY: a window made, shown, run and destroyed on this thread. Its state is in a thread-local that is set
    // before the window exists, and `handle` does without it once it's taken.
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        for _ in 0..2 {
            let _ = DwmFlush();
        }
        let picker = Picker::of_every_screen()?;
        let Area { left, top, right, bottom } = picker.screens;
        PICKER.set(Some(picker));
        let before = focus::foreground();
        let window = window(left, top, right - left, bottom - top)?;
        follow_mouse(window);
        let _ = ShowWindow(window, SW_SHOW);
        let ours = window.0 as isize;
        if focus::foreground() != ours {
            focus::take_focus_back(ours);
        }
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            DispatchMessageW(&message);
        }
        if focus::foreground() == ours {
            focus::give_focus_away(ours, Some(before));
        }
        let picked = PICKER.take().and_then(|picker| picker.picked);
        let _ = DestroyWindow(window);
        Ok(picked)
    }
}

unsafe fn window(x: i32, y: i32, width: i32, height: i32) -> windows::core::Result<HWND> {
    static REGISTER: Once = Once::new();
    // SAFETY: the class is registered once with a procedure that outlives every window.
    unsafe {
        let instance = GetModuleHandleW(None)?;
        REGISTER.call_once(|| {
            let class = WNDCLASSW {
                lpfnWndProc: Some(handle),
                hInstance: instance.into(),
                lpszClassName: CLASS,
                ..Default::default()
            };
            RegisterClassW(&class);
        });
        let style = WS_EX_TOPMOST | WS_EX_TOOLWINDOW;
        CreateWindowExW(style, CLASS, CLASS, WS_POPUP, x, y, width, height, None, None, Some(instance.into()), None)
    }
}

unsafe extern "system" fn handle(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: plain Win32 calls on this thread's own window.
    unsafe {
        match message {
            WM_PAINT => {
                follow_mouse(window);
                paint(window);
            }
            WM_ERASEBKGND => return LRESULT(1),
            WM_SETCURSOR => {
                SetCursor(None);
                return LRESULT(1);
            }
            WM_MOUSEMOVE => draw_soon(window),
            WM_LBUTTONDOWN => {
                set_pressed(true);
            }
            WM_LBUTTONUP if set_pressed(false) => pick_at(clicked(lparam)),
            WM_RBUTTONUP | WM_CLOSE | WM_DISPLAYCHANGE => PostQuitMessage(0),
            WM_ACTIVATE if wparam.0 as u32 & 0xffff == WA_INACTIVE => PostQuitMessage(0),
            WM_KEYDOWN => key_pressed(wparam.0 as u16, lparam.0 & ALREADY_DOWN != 0),
            _ => return DefWindowProcW(window, message, wparam, lparam),
        }
    }
    LRESULT(0)
}

fn set_pressed(pressed: bool) -> bool {
    PICKER.with_borrow_mut(|picker| picker.as_mut().is_some_and(|p| std::mem::replace(&mut p.pressed, pressed)))
}

fn key_pressed(key: u16, held: bool) {
    let (across, down) = match key {
        key if key == VK_LEFT.0 => (-1, 0),
        key if key == VK_RIGHT.0 => (1, 0),
        key if key == VK_UP.0 => (0, -1),
        key if key == VK_DOWN.0 => (0, 1),
        _ if held => return,
        key if key == VK_RETURN.0 || key == VK_SPACE.0 => return pick_at(mouse()),
        // SAFETY: plain Win32 call that ends this thread's message loop.
        key if key == VK_ESCAPE.0 => return unsafe { PostQuitMessage(0) },
        _ => return,
    };
    let POINT { x, y } = mouse();
    // SAFETY: plain Win32 call. Windows keeps the mouse on a screen.
    let _ = unsafe { SetCursorPos(x + across, y + down) };
}

fn clicked(lparam: LPARAM) -> POINT {
    let (x, y) = (i32::from(lparam.0 as i16), i32::from((lparam.0 >> 16) as i16));
    let corner = PICKER.with_borrow(|picker| picker.as_ref().map_or((0, 0), |p| (p.screens.left, p.screens.top)));
    POINT { x: x + corner.0, y: y + corner.1 }
}

fn pick_at(at: POINT) {
    PICKER.with_borrow_mut(|picker| {
        if let Some(picker) = picker {
            picker.picked = picker.color_at(at);
        }
    });
    // SAFETY: plain Win32 call that ends this thread's message loop.
    unsafe { PostQuitMessage(0) };
}

fn draw_soon(window: HWND) {
    let covered = PICKER.with_borrow(|picker| picker.as_ref()?.magnifier.as_ref().map(Magnifier::covers));
    draw_again(window, covered.unwrap_or(Area { left: 0, top: 0, right: 1, bottom: 1 }));
}

fn follow_mouse(window: HWND) {
    let changed = PICKER.with_borrow_mut(|picker| picker.as_mut()?.move_to(mouse()));
    for part in changed.into_iter().flatten() {
        draw_again(window, part);
    }
}

fn draw_again(window: HWND, Area { left, top, right, bottom }: Area) {
    // SAFETY: plain Win32 call on this thread's own window.
    let _ = unsafe { InvalidateRect(Some(window), Some(&RECT { left, top, right, bottom }), false) };
}

fn paint(window: HWND) {
    PICKER.with_borrow(|picker| {
        // SAFETY: BeginPaint and EndPaint are paired, and `paint` outlives both.
        unsafe {
            let mut paint = PAINTSTRUCT::default();
            let dc = BeginPaint(window, &mut paint);
            if let Some(picker) = picker {
                let RECT { left, top, right, bottom } = paint.rcPaint;
                let _ = copy(picker.drawn.dc, (left, top), dc, Area { left, top, right, bottom });
            }
            let _ = EndPaint(window, &paint);
        }
    });
}

fn mouse() -> POINT {
    let mut at = POINT::default();
    // SAFETY: plain Win32 call. It fails only while another desktop is shown, such as the lock screen.
    let _ = unsafe { GetCursorPos(&mut at) };
    at
}

impl Picker {
    fn of_every_screen() -> windows::core::Result<Self> {
        // SAFETY: plain Win32 calls. The screen's DC is released before returning.
        unsafe {
            let (left, top) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN));
            let (width, height) = (GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN));
            let (still, drawn) = (Bitmap::new(width, height)?, Bitmap::new(width, height)?);
            let whole = still.whole();
            let screen = GetDC(None);
            let copied = still.copy_from(screen, whole, left, top);
            ReleaseDC(None, screen);
            copied?;
            drawn.copy_from(still.dc, whole, 0, 0)?;
            let screens = Area { left, top, right: left + width, bottom: top + height };
            Ok(Self { screens, still, drawn, look: Look::new(1.0), magnifier: None, pressed: false, picked: None })
        }
    }

    fn color_at(&self, at: POINT) -> Option<Color> {
        let (x, y) = (at.x - self.screens.left, at.y - self.screens.top);
        pixel_at(self.still.pixels(), self.still.whole(), x, y).map(Color::from_rgb)
    }

    fn move_to(&mut self, at: POINT) -> Option<[Area; 2]> {
        let color = self.color_at(at)?;
        let (left, top) = (self.screens.left, self.screens.top);
        if self.magnifier.as_ref().is_some_and(|now| now.is_at(at.x - left, at.y - top)) {
            return None;
        }
        let (monitor, scale) = monitor_at(at)?;
        if self.look.scale() != scale {
            self.look = Look::new(scale);
        }
        let on_still =
            |b: Area| Area { left: b.left - left, top: b.top - top, right: b.right - left, bottom: b.bottom - top };
        let now = Magnifier::at(at.x - left, at.y - top, &self.look, on_still(monitor));
        let whole = self.still.whole();
        let covers = now.covers().within(whole);
        let covered = self.magnifier.as_ref().map_or(covers, |before| before.covers().within(whole));
        let _ = self.drawn.copy_from(self.still.dc, covered, covered.left, covered.top);
        now.draw(&self.look, self.still.pixels(), &mut self.drawn.picture());
        write(self.drawn.dc, &String::from(color).to_uppercase(), now.text(), scale);
        self.magnifier = Some(now);
        Some([covered, covers])
    }
}

fn monitor_at(at: POINT) -> Option<(Area, f64)> {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let (mut dpi, mut same) = (96, 96);
    // SAFETY: plain Win32 calls, and `info` says its own size.
    unsafe {
        let monitor = MonitorFromPoint(at, MONITOR_DEFAULTTONEAREST);
        GetMonitorInfoW(monitor, &mut info).ok().ok()?;
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
    }
    let RECT { left, top, right, bottom } = info.rcMonitor;
    Some((Area { left, top, right, bottom }, f64::from(dpi) / 96.0))
}

fn write(dc: HDC, text: &str, within: Area, scale: f64) {
    let mut text: Vec<u16> = text.encode_utf16().collect();
    let Area { left, top, right, bottom } = within;
    let mut within = RECT { left, top, right, bottom };
    // SAFETY: the font is selected only for this call and then freed.
    unsafe {
        let font = CreateFontW(
            -(TEXT_HEIGHT * scale).round() as i32,
            0,
            0,
            0,
            FW_SEMIBOLD.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            ANTIALIASED_QUALITY,
            0,
            w!("Segoe UI"),
        );
        let before = SelectObject(dc, font.into());
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, COLORREF(0x00ff_ffff));
        DrawTextW(dc, &mut text, &mut within, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        SelectObject(dc, before);
        let _ = DeleteObject(font.into());
    }
}

#[cfg(test)]
pub(crate) fn bmp_of(text: &str) -> Vec<u8> {
    let (width, height) = (900, 80);
    let picture = Bitmap::new(width, height).unwrap();
    write(picture.dc, text, picture.whole(), 2.0);
    let pixels: Vec<u8> = picture.pixels().iter().flat_map(|pixel| pixel.to_le_bytes()).collect();
    let mut file = b"BM".to_vec();
    for part in [54 + pixels.len() as i32, 0, 54, 40, width, -height, 1 | 32 << 16, 0, pixels.len() as i32, 0, 0, 0, 0]
    {
        file.extend(part.to_le_bytes());
    }
    file.extend(pixels);
    file
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picker() -> Picker {
        let (still, drawn) = (Bitmap::new(600, 400).unwrap(), Bitmap::new(600, 400).unwrap());
        let screens = still.whole();
        let mut picker =
            Picker { screens, still, drawn, look: Look::new(1.0), magnifier: None, pressed: false, picked: None };
        for (i, pixel) in picker.still.picture().pixels.iter_mut().enumerate() {
            *pixel = (i as u32).wrapping_mul(2_654_435_761) & 0x00ff_ffff;
        }
        picker.drawn.copy_from(picker.still.dc, screens, 0, 0).unwrap();
        picker
    }

    #[test]
    fn moving_the_magnifier_leaves_nothing_behind() {
        let (mut moved, mut fresh) = (picker(), picker());
        for (x, y) in [(100, 100), (103, 101), (599, 399), (0, 0), (300, 200)] {
            moved.move_to(POINT { x, y });
        }
        fresh.move_to(POINT { x: 300, y: 200 });

        assert!(moved.drawn.pixels() == fresh.drawn.pixels());
    }

    #[test]
    fn a_mouse_that_stays_put_draws_nothing_again() {
        let mut picker = picker();

        assert!(picker.move_to(POINT { x: 100, y: 100 }).is_some());
        assert!(picker.move_to(POINT { x: 100, y: 100 }).is_none());
    }
}
