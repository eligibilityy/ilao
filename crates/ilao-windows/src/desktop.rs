use std::{
    ffi::c_void,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use ilao_core::{CopiedFrom, Rect, WindowChange};
use ilao_plugin_host::{ClipboardBusy, Desktop, NoText, OpenWindow};
use windows::{
    Win32::{
        Foundation::{CloseHandle, ERROR_SUCCESS, HWND, LPARAM, RECT, WPARAM},
        Globalization::{GetLocaleInfoEx, LOCALE_SINTLSYMBOL},
        Graphics::{
            Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute},
            Gdi::{
                EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO,
                MonitorFromWindow,
            },
        },
        Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW},
        System::{
            Registry::{HKEY_CURRENT_USER, REG_DWORD, RegSetKeyValueW},
            Threading::{
                OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
                QueryFullProcessImageNameW, TerminateProcess,
            },
        },
        UI::WindowsAndMessaging::{
            EnumChildWindows, EnumWindows, GW_OWNER, GWL_EXSTYLE, GetWindow, GetWindowLongW, GetWindowPlacement,
            GetWindowRect, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, HWND_BROADCAST, IsIconic,
            IsWindowVisible, IsZoomed, PostMessageW, SMTO_ABORTIFHUNG, SW_MAXIMIZE, SW_RESTORE, SWP_NOACTIVATE,
            SWP_NOZORDER, SendMessageTimeoutW, SetForegroundWindow, SetWindowPos, ShowWindow, WINDOWPLACEMENT,
            WM_CLOSE, WM_SETTINGCHANGE, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
        },
    },
    core::{HSTRING, PCWSTR, PWSTR, w},
};

use crate::{appearance, clipboard, focus, pictures};

const PERSONALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
const FRAME_HOST: &str = "applicationframehost.exe";
const WEBVIEW: &str = "msedgewebview2.exe";

pub struct WindowsDesktop {
    ours: Vec<isize>,
    before_launcher: Arc<Mutex<Option<isize>>>,
}

impl WindowsDesktop {
    pub fn new(ours: Vec<isize>, before_launcher: Arc<Mutex<Option<isize>>>) -> Self {
        Self { ours, before_launcher }
    }
}

impl Desktop for WindowsDesktop {
    fn windows(&self) -> Vec<OpenWindow> {
        switchable_windows().into_iter().filter(|h| !self.ours.contains(h)).filter_map(open_window).collect()
    }

    fn window_before_launcher(&self) -> Option<u64> {
        let window = (*self.before_launcher.lock().unwrap())?;
        is_switchable(hwnd(window)).then_some(window as u64)
    }

    fn frame(&self, window: u64) -> Option<Rect> {
        let h = hwnd(window as isize);
        // SAFETY: plain Win32 query; a stale handle just answers no.
        if unsafe { IsZoomed(h) }.as_bool() {
            return restored_frame(h);
        }
        visible_frame(h).map(rect_of)
    }

    fn work_areas(&self) -> Vec<Rect> {
        let mut areas: Vec<Rect> = vec![];
        // SAFETY: the callback only pushes into `areas`, which outlives the call.
        unsafe {
            let _ = EnumDisplayMonitors(None, None, Some(add_work_area), LPARAM(&mut areas as *mut _ as isize));
        }
        areas.sort_by_key(|a| (a.x, a.y));
        areas
    }

    fn dark_mode(&self) -> bool {
        appearance::apps_use_dark_mode()
    }

    fn currency(&self) -> Option<String> {
        let mut code = [0u16; 9];
        // SAFETY: the buffer is as long as the length passed with it.
        let written = unsafe { GetLocaleInfoEx(windows::core::PCWSTR::null(), LOCALE_SINTLSYMBOL, Some(&mut code)) };
        let code = String::from_utf16_lossy(&code[..(written.max(1) - 1) as usize]);
        (code.len() == 3).then_some(code)
    }

    fn clipboard_text(&self) -> Result<Option<String>, ClipboardBusy> {
        clipboard::current_text()
    }

    fn screenshots_folder(&self) -> Option<PathBuf> {
        pictures::screenshots_folder()
    }

    fn text_in_picture(&self, picture: &Path) -> Result<String, NoText> {
        pictures::text_in(picture)
    }
}

unsafe extern "system" fn add_work_area(monitor: HMONITOR, _: HDC, _: *mut RECT, areas: LPARAM) -> windows::core::BOOL {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: `areas` is the Vec passed to EnumDisplayMonitors above; `info` is sized.
    unsafe {
        if GetMonitorInfoW(monitor, &mut info).as_bool() {
            (*(areas.0 as *mut Vec<Rect>)).push(rect_of(info.rcWork));
        }
    }
    true.into()
}

pub fn change_window(window: u64, change: WindowChange) {
    let h = hwnd(window as isize);
    // SAFETY: plain Win32 calls on a window handle; a stale handle just makes them fail.
    unsafe {
        match change {
            WindowChange::Focus => {
                if IsIconic(h).as_bool() {
                    let _ = ShowWindow(h, SW_RESTORE);
                }
                let _ = SetForegroundWindow(h);
            }
            WindowChange::Close => {
                let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
            WindowChange::Maximize => {
                let _ = ShowWindow(h, SW_MAXIMIZE);
            }
            WindowChange::Restore => {
                let _ = ShowWindow(h, SW_RESTORE);
            }
            WindowChange::Place(to) => {
                if IsZoomed(h).as_bool() || IsIconic(h).as_bool() {
                    let _ = ShowWindow(h, SW_RESTORE);
                }
                let (mut outer, visible) = (RECT::default(), visible_frame(h));
                let (Ok(()), Some(visible)) = (GetWindowRect(h, &mut outer), visible) else { return };
                let (left, top) = (visible.left - outer.left, visible.top - outer.top);
                let (right, bottom) = (outer.right - visible.right, outer.bottom - visible.bottom);
                let _ = SetWindowPos(
                    h,
                    None,
                    to.x - left,
                    to.y - top,
                    to.width + left + right,
                    to.height + top + bottom,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
        }
    }
}

pub fn end_process(process: u32) {
    // SAFETY: opens the process only to end it, and closes the handle once.
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_TERMINATE, false, process) else { return };
        if let Err(e) = TerminateProcess(handle, 1) {
            log::warn!("could not end process {process}: {e}");
        }
        let _ = CloseHandle(handle);
    }
}

pub fn set_dark_mode(dark: bool) {
    let light: u32 = (!dark).into();
    for name in ["AppsUseLightTheme", "SystemUsesLightTheme"] {
        // SAFETY: writes one 4-byte DWORD under the current user's Personalize key.
        let written = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                &HSTRING::from(PERSONALIZE),
                &HSTRING::from(name),
                REG_DWORD.0,
                Some((&light as *const u32).cast()),
                size_of::<u32>() as u32,
            )
        };
        if written != ERROR_SUCCESS {
            log::warn!("could not set {name}: {written:?}");
        }
    }
    // SAFETY: broadcasts a setting change with a short timeout, so a hung app can't block us.
    unsafe {
        let _ = SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            WPARAM(0),
            LPARAM(w!("ImmersiveColorSet").as_ptr() as isize),
            SMTO_ABORTIFHUNG,
            200,
            None,
        );
    }
}

fn switchable_windows() -> Vec<isize> {
    let mut found: Vec<isize> = vec![];
    // SAFETY: the callback only pushes into `found`, which outlives the call.
    unsafe {
        let _ = EnumWindows(Some(add_if_switchable), LPARAM(&mut found as *mut _ as isize));
    }
    found
}

unsafe extern "system" fn add_if_switchable(h: HWND, found: LPARAM) -> windows::core::BOOL {
    if is_switchable(h) {
        // SAFETY: `found` is the Vec passed to EnumWindows above.
        unsafe { (*(found.0 as *mut Vec<isize>)).push(h.0 as isize) };
    }
    true.into()
}

fn is_switchable(h: HWND) -> bool {
    // SAFETY: plain Win32 queries; a stale handle just answers no.
    unsafe {
        let ex_style = GetWindowLongW(h, GWL_EXSTYLE) as u32;
        let tool = ex_style & WS_EX_TOOLWINDOW.0 != 0;
        let owned = GetWindow(h, GW_OWNER).is_ok_and(|owner| !owner.is_invalid());
        if !IsWindowVisible(h).as_bool() || tool || (owned && ex_style & WS_EX_APPWINDOW.0 == 0) {
            return false;
        }
        if GetWindowTextLengthW(h) == 0 {
            return false;
        }
        let mut cloaked: u32 = 0;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut c_void, 4);
        cloaked == 0
    }
}

fn open_window(raw: isize) -> Option<OpenWindow> {
    let h = hwnd(raw);
    let title = window_text(h)?;
    let (process, exe) = process_of(h);
    let framed = exe.as_deref().is_some_and(|e| file_name(e).eq_ignore_ascii_case(FRAME_HOST));
    let (process, exe) = match (framed, framed.then(|| hosted_app(h, process)).flatten()) {
        (true, Some((hosted, hosted_exe))) => (Some(hosted), Some(hosted_exe)),
        (true, None) => (None, None),
        (false, _) => (Some(process), exe),
    };
    let app = exe.as_deref().map(app_name).unwrap_or_else(|| title.clone());
    Some(OpenWindow { id: raw as u64, title, app, exe, process })
}

pub(crate) fn app_of(process: u32) -> Option<CopiedFrom> {
    app_at(exe_path(process)?)
}

fn app_at(exe: String) -> Option<CopiedFrom> {
    let runs_inside_another_app = [FRAME_HOST, WEBVIEW].iter().any(|host| file_name(&exe).eq_ignore_ascii_case(host));
    (!runs_inside_another_app).then(|| CopiedFrom { app: app_name(&exe), exe })
}

pub(crate) fn app_in_front() -> Option<CopiedFrom> {
    let window = open_window(focus::foreground())?;
    let exe = window.exe.filter(|_| window.process != Some(std::process::id()))?;
    Some(CopiedFrom { app: window.app, exe })
}

fn window_text(h: HWND) -> Option<String> {
    let mut buffer = [0u16; 512];
    // SAFETY: the buffer's length is passed with it.
    let length = unsafe { GetWindowTextW(h, &mut buffer) };
    (length > 0).then(|| String::from_utf16_lossy(&buffer[..length as usize]))
}

fn process_of(h: HWND) -> (u32, Option<String>) {
    let mut process = 0;
    // SAFETY: writes the window's process id into `process`.
    unsafe { GetWindowThreadProcessId(h, Some(&mut process)) };
    (process, exe_path(process))
}

fn exe_path(process: u32) -> Option<String> {
    // SAFETY: opens the process only to read its image name, and closes the handle once.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?;
        let mut buffer = [0u16; 1024];
        let mut size = buffer.len() as u32;
        let read = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(buffer.as_mut_ptr()), &mut size);
        let _ = CloseHandle(handle);
        read.ok().map(|()| String::from_utf16_lossy(&buffer[..size as usize]))
    }
}

fn hosted_app(frame: HWND, frame_process: u32) -> Option<(u32, String)> {
    let mut found: (u32, Option<(u32, String)>) = (frame_process, None);
    // SAFETY: the callback only writes into `found`, which outlives the call.
    unsafe {
        let _ = EnumChildWindows(Some(frame), Some(find_hosted), LPARAM(&mut found as *mut _ as isize));
    }
    found.1
}

unsafe extern "system" fn find_hosted(child: HWND, found: LPARAM) -> windows::core::BOOL {
    // SAFETY: `found` is the tuple passed to EnumChildWindows above.
    let found = unsafe { &mut *(found.0 as *mut (u32, Option<(u32, String)>)) };
    let (process, exe) = process_of(child);
    if process != found.0
        && let Some(exe) = exe
    {
        found.1 = Some((process, exe));
        return false.into();
    }
    true.into()
}

fn app_name(exe: &str) -> String {
    file_description(exe).unwrap_or_else(|| {
        let stem = Path::new(exe).file_stem().map(|s| s.to_string_lossy().into_owned());
        stem.unwrap_or_else(|| exe.to_string())
    })
}

fn file_description(exe: &str) -> Option<String> {
    let path = HSTRING::from(exe);
    // SAFETY: the version block is read into a buffer of the size Windows asked for, and
    // VerQueryValueW returns pointers into that buffer, which lives until the end.
    unsafe {
        let size = GetFileVersionInfoSizeW(&path, None);
        if size == 0 {
            return None;
        }
        let mut block = vec![0u8; size as usize];
        GetFileVersionInfoW(&path, None, size, block.as_mut_ptr().cast()).ok()?;
        let mut languages: *mut c_void = std::ptr::null_mut();
        let mut length = 0;
        let translation = w!("\\VarFileInfo\\Translation");
        if !VerQueryValueW(block.as_ptr().cast(), translation, &mut languages, &mut length).as_bool() || length < 4 {
            return None;
        }
        let [language, codepage] = *(languages as *const [u16; 2]);
        let key = HSTRING::from(format!("\\StringFileInfo\\{language:04x}{codepage:04x}\\FileDescription"));
        let mut text: *mut c_void = std::ptr::null_mut();
        if !VerQueryValueW(block.as_ptr().cast(), PCWSTR(key.as_ptr()), &mut text, &mut length).as_bool() {
            return None;
        }
        let chars = std::slice::from_raw_parts(text as *const u16, length as usize);
        let chars = chars.split(|&c| c == 0).next().unwrap_or_default();
        let description = String::from_utf16_lossy(chars).trim().to_string();
        (!description.is_empty()).then_some(description)
    }
}

fn restored_frame(h: HWND) -> Option<Rect> {
    let mut placement = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    let mut monitor = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: both structs are sized as Windows asks; a stale handle just makes the calls fail.
    unsafe {
        GetWindowPlacement(h, &mut placement).ok()?;
        if !GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut monitor).as_bool() {
            return None;
        }
    }
    let normal = rect_of(placement.rcNormalPosition);
    let (dx, dy) = (monitor.rcWork.left - monitor.rcMonitor.left, monitor.rcWork.top - monitor.rcMonitor.top);
    Some(Rect::new(normal.x + dx, normal.y + dy, normal.width, normal.height))
}

fn visible_frame(h: HWND) -> Option<RECT> {
    let mut frame = RECT::default();
    // SAFETY: `frame` is a RECT and its size is passed with it.
    unsafe {
        DwmGetWindowAttribute(
            h,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut frame as *mut RECT as *mut c_void,
            size_of::<RECT>() as u32,
        )
        .ok()?;
    }
    Some(frame)
}

fn rect_of(r: RECT) -> Rect {
    Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top)
}

fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

fn hwnd(raw: isize) -> HWND {
    HWND(raw as *mut _)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn desktop() -> WindowsDesktop {
        WindowsDesktop::new(vec![], Arc::new(Mutex::new(None)))
    }

    #[test]
    fn lists_real_windows_with_a_title_and_an_app() {
        let windows = desktop().windows();

        for window in &windows {
            assert!(!window.title.is_empty(), "{window:?}");
            assert!(!window.app.is_empty(), "{window:?}");
            assert!(window.process != Some(0), "{window:?}");
        }
    }

    #[test]
    fn every_monitor_has_a_work_area() {
        let areas = desktop().work_areas();

        assert!(!areas.is_empty());
        assert!(areas.iter().all(|a| a.width > 0 && a.height > 0), "{areas:?}");
    }

    #[test]
    fn a_copy_comes_from_the_app_whose_process_it_is() {
        let from = app_of(std::process::id()).expect("this process has a program");

        assert_eq!(Path::new(&from.exe), std::env::current_exe().unwrap());
        assert!(!from.app.is_empty());
        assert_eq!(app_of(0), None);
    }

    #[test]
    fn a_copy_never_comes_from_a_program_that_runs_inside_other_apps() {
        for exe in [r"C:\Windows\System32\ApplicationFrameHost.exe", r"C:\EdgeWebView\msedgewebview2.exe"] {
            assert_eq!(app_at(exe.into()), None, "{exe}");
        }
    }

    #[test]
    fn names_an_app_by_its_file_description() {
        let notepad = r"C:\Windows\System32\notepad.exe";
        if Path::new(notepad).exists() {
            assert_ne!(app_name(notepad).to_lowercase(), "notepad.exe");
        }
    }
}
