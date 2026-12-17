use windows::Win32::{
    Media::Audio::{Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator, MMDeviceEnumerator, eMultimedia, eRender},
    System::Com::{CLSCTX_ALL, CoCreateInstance},
};

use crate::apps::with_com;

pub fn set(level: u8) {
    std::thread::spawn(move || {
        if let Err(e) = with_com(|| set_level(level)) {
            log::warn!("could not set the volume to {level}: {e}");
        }
    });
}

fn set_level(level: u8) -> windows::core::Result<()> {
    let speakers = speakers()?;
    // SAFETY: COM calls on this thread, where COM was initialized, with no event context.
    unsafe {
        speakers.SetMasterVolumeLevelScalar(f32::from(level.min(100)) / 100.0, std::ptr::null())?;
        if level > 0 { speakers.SetMute(false, std::ptr::null()) } else { Ok(()) }
    }
}

fn speakers() -> windows::core::Result<IAudioEndpointVolume> {
    // SAFETY: COM calls on this thread, where COM was initialized.
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        devices.GetDefaultAudioEndpoint(eRender, eMultimedia)?.Activate(CLSCTX_ALL, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "changes this PC's volume for a moment"]
    fn the_volume_is_set_and_unmuted() {
        with_com(|| {
            let speakers = speakers()?;
            let (before, muted) = unsafe { (speakers.GetMasterVolumeLevelScalar()?, speakers.GetMute()?) };
            unsafe { speakers.SetMute(true, std::ptr::null())? };

            set_level(37)?;

            let now = unsafe { (speakers.GetMasterVolumeLevelScalar()?, speakers.GetMute()?.as_bool()) };
            unsafe {
                speakers.SetMasterVolumeLevelScalar(before, std::ptr::null())?;
                speakers.SetMute(muted.as_bool(), std::ptr::null())?;
            }
            assert!((now.0 - 0.37).abs() < 0.01 && !now.1, "{now:?}");
            Ok(())
        })
        .unwrap();
    }
}
