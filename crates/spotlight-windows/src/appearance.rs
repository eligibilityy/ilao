//! Windows' app mode: whether the person chose light or dark apps in Settings >
//! Personalization > Colors. The launcher's default Theme follows it.

use std::thread;

use windows::{
    Win32::{
        Foundation::ERROR_SUCCESS,
        System::Registry::{
            HKEY, HKEY_CURRENT_USER, KEY_NOTIFY, REG_NOTIFY_CHANGE_LAST_SET, RRF_RT_REG_DWORD, RegCloseKey,
            RegGetValueW, RegNotifyChangeKeyValue, RegOpenKeyExW,
        },
    },
    core::HSTRING,
};

const PERSONALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

/// Whether apps should be dark. Windows' own default, light, if the setting is missing.
pub fn apps_use_dark_mode() -> bool {
    let mut light: u32 = 1;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: `light` is a 4-byte buffer and `size` says so; RRF_RT_REG_DWORD makes
    // Windows refuse any value that isn't a 4-byte number.
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(PERSONALIZE),
            &HSTRING::from("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut light as *mut u32).cast()),
            Some(&mut size),
        )
    };
    read == ERROR_SUCCESS && light == 0
}

/// Call `changed` with the new answer to [`apps_use_dark_mode`] whenever the person
/// switches between light and dark apps, from a thread of its own, for as long as
/// the program runs.
pub fn watch(changed: impl Fn(bool) + Send + 'static) {
    thread::spawn(move || {
        let mut key = HKEY::default();
        // SAFETY: opens a key for change notifications only; `key` receives the handle.
        let opened =
            unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(PERSONALIZE), None, KEY_NOTIFY, &mut key) };
        if opened != ERROR_SUCCESS {
            eprintln!("can't follow Windows' light and dark mode: {opened:?}"); // ticket 08: logging
            return;
        }
        let mut dark = apps_use_dark_mode();
        loop {
            // Blocks until any value under the key is set (the accent color, say, as
            // well as light or dark), so check whether this one actually changed.
            // SAFETY: `key` is open; no event handle, so the call waits.
            let waited = unsafe { RegNotifyChangeKeyValue(key, false, REG_NOTIFY_CHANGE_LAST_SET, None, false) };
            if waited != ERROR_SUCCESS {
                eprintln!("stopped following Windows' light and dark mode: {waited:?}"); // ticket 08: logging
                break;
            }
            let now = apps_use_dark_mode();
            if now != dark {
                dark = now;
                changed(dark);
            }
        }
        // SAFETY: closes the key opened above, once.
        unsafe {
            let _ = RegCloseKey(key);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Against the real registry: the answer matches what Settings stores.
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
}
