use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};

use ilao_plugin_host::{FileScope, is_inside};
use windows::{
    Win32::{
        Foundation::HANDLE,
        Storage::FileSystem::{BusTypeUsb, GetDriveTypeW, GetLogicalDrives},
        System::{
            IO::DeviceIoControl,
            Ioctl::{
                IOCTL_STORAGE_QUERY_PROPERTY, PropertyStandardQuery, STORAGE_DEVICE_DESCRIPTOR, STORAGE_PROPERTY_QUERY,
                StorageDeviceProperty,
            },
            WindowsProgramming::DRIVE_FIXED,
        },
    },
    core::HSTRING,
};

use super::own::Place;

pub fn places(scope: &FileScope) -> Vec<Place> {
    let windows_drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    let drives = built_in_drives();
    let mut tops: Vec<String> =
        drives.iter().filter(|drive| !drive.eq_ignore_ascii_case(&windows_drive)).cloned().collect();
    let home = std::env::var("USERPROFILE").ok();
    tops.extend(home.filter(|home| !tops.iter().any(|top| is_inside(home, top))));
    for folder in scope.also() {
        let usual = FileScope::default();
        if !tops.iter().any(|top| is_inside(folder, top)) || usual.skips(folder) {
            tops.push(folder.clone());
        }
    }
    let built_in = |path: &str| drives.iter().any(|drive| is_inside(path, drive));
    tops.into_iter().map(|path| Place { watched: built_in(&path), path }).collect()
}

fn built_in_drives() -> Vec<String> {
    // SAFETY: plain Win32 call.
    let letters = unsafe { GetLogicalDrives() };
    let drives = (0..26).filter(|n| letters & 1 << n != 0).map(|n| format!("{}:", char::from(b'A' + n)));
    drives.filter(|drive| is_built_in(drive)).collect()
}

fn is_built_in(drive: &str) -> bool {
    // SAFETY: plain Win32 call with a string that outlives it.
    let kind = unsafe { GetDriveTypeW(&HSTRING::from(format!("{drive}\\"))) };
    kind == DRIVE_FIXED && !is_on_usb(drive).unwrap_or_default()
}

fn is_on_usb(drive: &str) -> Option<bool> {
    let device = std::fs::OpenOptions::new().access_mode(0).open(format!(r"\\.\{drive}")).ok()?;
    let query = STORAGE_PROPERTY_QUERY {
        PropertyId: StorageDeviceProperty,
        QueryType: PropertyStandardQuery,
        ..Default::default()
    };
    let mut about = STORAGE_DEVICE_DESCRIPTOR::default();
    let mut filled = 0;
    // SAFETY: `query` and `about` outlive the call, which is told their sizes.
    unsafe {
        DeviceIoControl(
            HANDLE(device.as_raw_handle()),
            IOCTL_STORAGE_QUERY_PROPERTY,
            Some((&raw const query).cast()),
            size_of_val(&query) as u32,
            Some((&raw mut about).cast()),
            size_of_val(&about) as u32,
            Some(&mut filled),
            None,
        )
        .ok()?;
    }
    Some(about.BusType == BusTypeUsb)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_and_added_folders_are_covered_but_not_all_of_windows_drive() {
        let home = std::env::var("USERPROFILE").unwrap();
        let drive = std::env::var("SystemDrive").unwrap();

        let places = places(&FileScope::new(&format!(r"{drive}\Work; {home}"), ""));

        let paths: Vec<&str> = places.iter().map(|place| place.path.as_str()).collect();
        assert!(paths.contains(&format!(r"{drive}\Work").as_str()), "{paths:?}");
        assert!(!paths.contains(&drive.as_str()), "{paths:?}");
        assert!(paths.iter().filter(|path| **path == home).count() == 1, "{paths:?}");
        assert!(places.iter().all(|place| place.watched), "{places:?}");
    }

    #[test]
    fn an_added_folder_that_is_covered_anyway_is_not_covered_twice() {
        let home = std::env::var("USERPROFILE").unwrap();

        let places = places(&FileScope::new(&format!(r"{home}\Documents\Work; {home}\AppData\Notes"), ""));

        let has = |path: String| places.iter().any(|place| place.path == path);
        assert!(!has(format!(r"{home}\Documents\Work")) && has(format!(r"{home}\AppData\Notes")), "{places:?}");
    }

    #[test]
    fn windows_drive_is_built_in() {
        assert_eq!(is_on_usb(&std::env::var("SystemDrive").unwrap()), Some(false));
    }
}
