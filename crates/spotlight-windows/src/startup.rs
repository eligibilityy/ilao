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

pub struct StartAtLogin {
    name: HSTRING,
}

impl StartAtLogin {
    pub fn new(name: &str) -> Self {
        Self { name: name.into() }
    }

    pub fn is_on(&self) -> bool {
        self.registered() && !self.switched_off_in_windows()
    }

    fn registered(&self) -> bool {
        // SAFETY: only asks whether the value exists, and passes no buffer.
        let found = unsafe {
            RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(RUN), &self.name, RRF_RT_REG_SZ, None, None, None)
        };
        found == ERROR_SUCCESS
    }

    pub fn turn_on(&self, command: &str) -> windows::core::Result<()> {
        self.register(command)?;
        // SAFETY: plain registry call; a missing value just returns an error, ignored.
        unsafe {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(APPROVED), &self.name);
        }
        Ok(())
    }

    pub fn repoint(&self, command: &str) -> windows::core::Result<()> {
        if self.registered() { self.register(command) } else { Ok(()) }
    }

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

    pub fn turn_off(&self) {
        // SAFETY: plain registry calls; a missing value just returns an error, ignored.
        unsafe {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(RUN), &self.name);
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(APPROVED), &self.name);
        }
    }

    // Windows' Startup page marks an entry off under StartupApproved instead of deleting
    // it. An odd first byte means off: 2 is on, 3 is off.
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
