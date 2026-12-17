use ilao_core::SystemAction;
use windows::{
    Win32::{
        Foundation::{CloseHandle, HANDLE, LUID},
        Security::{
            AdjustTokenPrivileges, LUID_AND_ATTRIBUTES, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED, SE_SHUTDOWN_NAME,
            TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
        },
        System::{
            Power::SetSuspendState,
            Shutdown::{
                EWX_LOGOFF, EWX_POWEROFF, EWX_REBOOT, EXIT_WINDOWS_FLAGS, ExitWindowsEx, LockWorkStation,
                SHTDN_REASON_FLAG_PLANNED, SHTDN_REASON_MAJOR_OTHER,
            },
            Threading::{GetCurrentProcess, OpenProcessToken},
        },
        UI::{
            Input::KeyboardAndMouse::{
                VIRTUAL_KEY, VK_MEDIA_NEXT_TRACK, VK_MEDIA_PLAY_PAUSE, VK_MEDIA_PREV_TRACK, VK_VOLUME_DOWN,
                VK_VOLUME_MUTE, VK_VOLUME_UP,
            },
            Shell::{SHERB_NOCONFIRMATION, SHEmptyRecycleBinW},
        },
    },
    core::PCWSTR,
};

use crate::keys;

pub fn run(action: SystemAction) {
    std::thread::spawn(move || {
        if let Err(e) = carry_out(action) {
            log::warn!("could not {action:?}: {e}");
        }
    });
}

fn carry_out(action: SystemAction) -> windows::core::Result<()> {
    // SAFETY: plain Win32 calls with no pointers kept past the call.
    unsafe {
        match action {
            SystemAction::Lock => LockWorkStation(),
            SystemAction::Sleep => match SetSuspendState(0, 0, 0) {
                0 => Err(windows::core::Error::from_thread()),
                _ => Ok(()),
            },
            SystemAction::Restart => exit_windows(EWX_REBOOT),
            SystemAction::ShutDown => exit_windows(EWX_POWEROFF),
            SystemAction::SignOut => ExitWindowsEx(EWX_LOGOFF, SHTDN_REASON_MAJOR_OTHER | SHTDN_REASON_FLAG_PLANNED),
            SystemAction::EmptyRecycleBin => {
                let _ = SHEmptyRecycleBinW(None, PCWSTR::null(), SHERB_NOCONFIRMATION);
                Ok(())
            }
            SystemAction::PlayPause => press(VK_MEDIA_PLAY_PAUSE),
            SystemAction::NextTrack => press(VK_MEDIA_NEXT_TRACK),
            SystemAction::PreviousTrack => press(VK_MEDIA_PREV_TRACK),
            SystemAction::VolumeUp => press(VK_VOLUME_UP),
            SystemAction::VolumeDown => press(VK_VOLUME_DOWN),
            SystemAction::ToggleMute => press(VK_VOLUME_MUTE),
        }
    }
}

fn press(key: VIRTUAL_KEY) -> windows::core::Result<()> {
    keys::press(key);
    Ok(())
}

unsafe fn exit_windows(flags: EXIT_WINDOWS_FLAGS) -> windows::core::Result<()> {
    unsafe {
        enable_shutdown_privilege()?;
        ExitWindowsEx(flags, SHTDN_REASON_MAJOR_OTHER | SHTDN_REASON_FLAG_PLANNED)
    }
}

unsafe fn enable_shutdown_privilege() -> windows::core::Result<()> {
    unsafe {
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut token)?;
        let mut luid = LUID::default();
        let enabled = LookupPrivilegeValueW(PCWSTR::null(), SE_SHUTDOWN_NAME, &mut luid).and_then(|()| {
            let privileges = TOKEN_PRIVILEGES {
                PrivilegeCount: 1,
                Privileges: [LUID_AND_ATTRIBUTES { Luid: luid, Attributes: SE_PRIVILEGE_ENABLED }],
            };
            AdjustTokenPrivileges(token, false, Some(&privileges), 0, None, None)
        });
        let _ = CloseHandle(token);
        enabled
    }
}
