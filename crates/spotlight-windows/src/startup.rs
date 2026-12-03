//! Starting at login, through the current user's `Run` registry key: what Windows'
//! own Settings > Apps > Startup page lists and switches.
//!
//! That page (and Task Manager's Startup tab) doesn't delete the `Run` entry when the
//! person switches an app off; it marks it disabled under `StartupApproved`. So "on"
//! means registered *and* not switched off there.

use windows::{
    Win32::{
        Foundation::ERROR_SUCCESS,
        System::Registry::{
            HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_BINARY, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW,
            RegSetKeyValueW,
        },
    },
    core::HSTRING,
};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";

/// This app's entry among the apps Windows starts at login.
pub struct StartAtLogin {
    /// The entry's name, which Windows' Startup page shows.
    name: HSTRING,
}

impl StartAtLogin {
    pub fn new(name: &str) -> Self {
        Self { name: name.into() }
    }

    /// Windows will start the app at the next login.
    pub fn is_on(&self) -> bool {
        self.registered() && !self.switched_off_in_windows()
    }

    /// There is an entry, whether or not it's switched off in Windows' Startup page.
    fn registered(&self) -> bool {
        // SAFETY: only asks whether the value exists; no buffer is passed.
        let found = unsafe {
            RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(RUN), &self.name, RRF_RT_REG_SZ, None, None, None)
        };
        found == ERROR_SUCCESS
    }

    /// Start `command` at login, even if it was switched off in Windows' Startup page.
    pub fn turn_on(&self, command: &str) -> windows::core::Result<()> {
        self.register(command)?;
        // No StartupApproved entry means approved.
        // SAFETY: plain registry call; a missing value just returns an error, ignored.
        unsafe {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(APPROVED), &self.name);
        }
        Ok(())
    }

    /// If there is an entry, point it at `command` (the app may have moved), leaving it
    /// on or off as it was. Without an entry, nothing changes.
    pub fn repoint(&self, command: &str) -> windows::core::Result<()> {
        if self.registered() { self.register(command) } else { Ok(()) }
    }

    /// Make the entry start `command`.
    fn register(&self, command: &str) -> windows::core::Result<()> {
        let data: Vec<u16> = command.encode_utf16().chain([0]).collect();
        // SAFETY: `data` is a NUL-terminated UTF-16 string and its size in bytes is given.
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                &HSTRING::from(RUN),
                &self.name,
                REG_SZ.0,
                Some(data.as_ptr().cast()),
                (data.len() * 2) as u32,
            )
        }
        .ok()
    }

    /// Stop starting at login.
    pub fn turn_off(&self) {
        // SAFETY: plain registry calls; a missing value just returns an error, ignored.
        unsafe {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(RUN), &self.name);
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(APPROVED), &self.name);
        }
    }

    /// The entry is marked disabled in Windows' Startup page: its first byte is odd
    /// (2 means on, 3 off).
    fn switched_off_in_windows(&self) -> bool {
        let mut flags = [0u8; 12];
        let mut size = flags.len() as u32;
        // SAFETY: `flags` is `size` bytes long, and RegGetValueW writes at most that.
        let read = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                &HSTRING::from(APPROVED),
                &self.name,
                RRF_RT_REG_BINARY,
                None,
                Some(flags.as_mut_ptr().cast()),
                Some(&mut size),
            )
        };
        read == ERROR_SUCCESS && size > 0 && flags[0] & 1 == 1
    }
}
