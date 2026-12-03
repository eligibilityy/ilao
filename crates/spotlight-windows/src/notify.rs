//! Telling the person something while the launcher is closed: a notification from
//! the notification area (a "balloon", which Windows 10 and 11 show as a toast).
//!
//! A balloon belongs to a notify icon. Tauri doesn't hand out its tray icon's handle,
//! and a toast proper needs an AppUserModelID that only an installed app has, so the
//! balloon brings a short-lived notify icon of its own and takes it away afterwards.

use std::time::Duration;

use windows::{
    Win32::{
        Foundation::HWND,
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Shell::{
                NIF_ICON, NIF_INFO, NIF_TIP, NIIF_WARNING, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW, Shell_NotifyIconW,
            },
            WindowsAndMessaging::{HICON, LoadIconW},
        },
    },
    core::PCWSTR,
};

/// Our notify icon's id among the window's notify icons (Tauri's tray icon has its own
/// window, so any number works).
const BALLOON_ICON_ID: u32 = 0x5350;

/// How long the notification and its icon stay. Windows shows a balloon for at most
/// about this long anyway.
const SHOWN_FOR: Duration = Duration::from_secs(15);

/// The id Tauri's build gives the app's icon among the program's resources.
const APP_ICON_RESOURCE: usize = 32512;

/// Show a warning `title` and `message` from the notification area, on behalf of the
/// window `owner`. Returns at once.
pub fn warn(owner: isize, title: &str, message: &str) {
    let mut data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: HWND(owner as *mut _),
        uID: BALLOON_ICON_ID,
        uFlags: NIF_ICON | NIF_TIP | NIF_INFO,
        hIcon: app_icon(),
        dwInfoFlags: NIIF_WARNING,
        ..Default::default()
    };
    copy_into(&mut data.szTip, "Spotlight");
    copy_into(&mut data.szInfoTitle, title);
    copy_into(&mut data.szInfo, message);

    // SAFETY: `data` is a fully set up NOTIFYICONDATAW that outlives the call.
    if !unsafe { Shell_NotifyIconW(NIM_ADD, &data) }.as_bool() {
        eprintln!("could not show a notification: {title}");
        return;
    }
    std::thread::spawn(move || {
        std::thread::sleep(SHOWN_FOR);
        // Only the window and id say which icon to remove.
        let data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: HWND(owner as *mut _),
            uID: BALLOON_ICON_ID,
            ..Default::default()
        };
        // SAFETY: as above.
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &data);
        }
    });
}

/// The program's own icon, or none (Windows then shows a blank one).
fn app_icon() -> HICON {
    // SAFETY: the module handle of our own program, and an icon looked up by resource id;
    // icons loaded this way are shared and never need freeing.
    unsafe {
        let program = GetModuleHandleW(None).ok();
        LoadIconW(program.map(Into::into), PCWSTR(APP_ICON_RESOURCE as *const u16)).unwrap_or_default()
    }
}

/// Copy `text` into a fixed-size UTF-16 field, cut short if it doesn't fit, always
/// ending with NUL.
fn copy_into<const N: usize>(field: &mut [u16; N], text: &str) {
    for (slot, unit) in field.iter_mut().zip(text.encode_utf16().take(N - 1).chain([0])) {
        *slot = unit;
    }
}
