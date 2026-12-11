use std::thread;

use windows::{
    Win32::{
        Foundation::{CloseHandle, ERROR_SUCCESS},
        System::{
            Registry::{
                HKEY, HKEY_CURRENT_USER, KEY_NOTIFY, REG_NOTIFY_CHANGE_LAST_SET, RRF_RT_REG_DWORD, RegCloseKey,
                RegGetValueW, RegNotifyChangeKeyValue, RegOpenKeyExW,
            },
            Threading::{CreateEventW, INFINITE, WaitForSingleObject},
        },
    },
    core::HSTRING,
};

const PERSONALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

pub fn apps_use_dark_mode() -> bool {
    uses_light_theme("AppsUseLightTheme") == Some(false)
}

pub fn taskbar_uses_dark_mode() -> bool {
    uses_light_theme("SystemUsesLightTheme") != Some(true)
}

fn uses_light_theme(name: &str) -> Option<bool> {
    let mut light: u32 = 1;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: `light` is a 4-byte buffer and `size` says so; RRF_RT_REG_DWORD makes
    // Windows refuse any value that isn't a 4-byte number.
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(PERSONALIZE),
            &HSTRING::from(name),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut light as *mut u32).cast()),
            Some(&mut size),
        )
    };
    (read == ERROR_SUCCESS).then_some(light != 0)
}

pub fn watch(changed: impl Fn(bool) + Send + 'static) {
    watch_mode(apps_use_dark_mode, changed);
}

pub fn watch_taskbar(changed: impl Fn(bool) + Send + 'static) {
    watch_mode(taskbar_uses_dark_mode, changed);
}

fn watch_mode(read: fn() -> bool, changed: impl Fn(bool) + Send + 'static) {
    thread::spawn(move || {
        let mut key = HKEY::default();
        // SAFETY: opens a key for change notifications only; `key` receives the handle.
        let opened =
            unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(PERSONALIZE), None, KEY_NOTIFY, &mut key) };
        if opened != ERROR_SUCCESS {
            log::warn!("can't follow Windows' light and dark mode: {opened:?}");
            return;
        }
        // SAFETY: an unnamed auto-reset event, owned by this thread until it ends.
        let Ok(signal) = (unsafe { CreateEventW(None, false, false, None) }) else {
            log::warn!("can't follow Windows' light and dark mode: no event");
            return;
        };
        let mut dark = None;
        loop {
            // SAFETY: `key` is open and `signal` is a valid event.
            let armed = unsafe { RegNotifyChangeKeyValue(key, false, REG_NOTIFY_CHANGE_LAST_SET, Some(signal), true) };
            if armed != ERROR_SUCCESS {
                log::warn!("stopped following Windows' light and dark mode: {armed:?}");
                break;
            }
            let now = read();
            if dark != Some(now) {
                dark = Some(now);
                changed(now);
            }
            // SAFETY: waits on the event created above.
            unsafe { WaitForSingleObject(signal, INFINITE) };
        }
        // SAFETY: closes the event and key opened above, once.
        unsafe {
            let _ = CloseHandle(signal);
            let _ = RegCloseKey(key);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_real_app_mode() {
        let stored = std::process::Command::new("reg")
            .args(["query", &format!(r"HKCU\{PERSONALIZE}"), "/v", "AppsUseLightTheme"])
            .output()
            .expect("reg.exe runs");
        let stored = String::from_utf8_lossy(&stored.stdout);
        let dark = stored.contains("0x0\r") || stored.trim_end().ends_with("0x0");

        assert_eq!(apps_use_dark_mode(), dark, "reg.exe says: {stored}");
    }

    #[test]
    fn reads_the_real_taskbar_mode() {
        let stored = std::process::Command::new("reg")
            .args(["query", &format!(r"HKCU\{PERSONALIZE}"), "/v", "SystemUsesLightTheme"])
            .output()
            .expect("reg.exe runs");
        let stored = String::from_utf8_lossy(&stored.stdout);
        let light = stored.contains("0x1\r") || stored.trim_end().ends_with("0x1");

        assert_eq!(taskbar_uses_dark_mode(), !light, "reg.exe says: {stored}");
    }

    #[test]
    fn watching_the_taskbar_reports_its_current_mode_as_it_starts() {
        let (sender, received) = std::sync::mpsc::channel();
        watch_taskbar(move |dark| {
            let _ = sender.send(dark);
        });
        let first = received.recv_timeout(std::time::Duration::from_secs(1)).expect("reported at once");
        assert_eq!(first, taskbar_uses_dark_mode());
    }

    #[test]
    fn watching_reports_the_current_mode_as_it_starts() {
        let (sender, received) = std::sync::mpsc::channel();
        watch(move |dark| {
            let _ = sender.send(dark);
        });
        let first = received.recv_timeout(std::time::Duration::from_secs(1)).expect("reported at once");
        assert_eq!(first, apps_use_dark_mode());
    }
}
