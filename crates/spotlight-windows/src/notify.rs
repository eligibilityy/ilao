use std::time::Duration;

use windows::{
    Win32::{
        Foundation::HWND,
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Shell::{
                NIF_ICON, NIF_INFO, NIF_TIP, NIIF_INFO, NIIF_WARNING, NIM_ADD, NIM_DELETE, NOTIFY_ICON_INFOTIP_FLAGS,
                NOTIFYICONDATAW, Shell_NotifyIconW,
            },
            WindowsAndMessaging::{HICON, LoadIconW},
        },
    },
    core::PCWSTR,
};

const BALLOON_ICON_ID: u32 = 0x5350;

const SHOWN_FOR: Duration = Duration::from_secs(15);

const APP_ICON_RESOURCE: usize = 32512;

pub fn warn(owner: isize, title: &str, message: &str) {
    show(owner, title, message, NIIF_WARNING);
}

/// Windows plays its notification sound with it.
pub fn remind(owner: isize, title: &str, message: &str) {
    show(owner, title, message, NIIF_INFO);
}

fn show(owner: isize, title: &str, message: &str, kind: NOTIFY_ICON_INFOTIP_FLAGS) {
    let mut data = NOTIFYICONDATAW {
        uFlags: NIF_ICON | NIF_TIP | NIF_INFO,
        hIcon: app_icon(),
        dwInfoFlags: kind,
        ..balloon_icon(owner)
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
        // SAFETY: as above.
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &balloon_icon(owner));
        }
    });
}

fn balloon_icon(owner: isize) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: HWND(owner as *mut _),
        uID: BALLOON_ICON_ID,
        ..Default::default()
    }
}

fn app_icon() -> HICON {
    // SAFETY: the module handle of our own program, and an icon looked up by resource
    // id. Icons loaded this way are shared and never need freeing.
    unsafe {
        let program = GetModuleHandleW(None).ok();
        LoadIconW(program.map(Into::into), PCWSTR(APP_ICON_RESOURCE as *const u16)).unwrap_or_default()
    }
}

fn copy_into<const N: usize>(field: &mut [u16; N], text: &str) {
    for (slot, unit) in field.iter_mut().zip(text.encode_utf16().take(N - 1).chain([0])) {
        *slot = unit;
    }
}
