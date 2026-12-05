use windows::Win32::{
    Foundation::{ERROR_SUCCESS, HANDLE},
    System::Power::{DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS, PowerRegisterSuspendResumeNotification},
    UI::WindowsAndMessaging::{DEVICE_NOTIFY_CALLBACK, PBT_APMRESUMEAUTOMATIC},
};

type OnWake = Box<dyn Fn() + Send + Sync>;

/// Calls `on_wake` on a system thread each time the PC wakes from sleep or hibernation,
/// for as long as the app runs.
pub fn on_wake(on_wake: impl Fn() + Send + Sync + 'static) {
    // Both live as long as the app, which never unregisters.
    let on_wake: OnWake = Box::new(on_wake);
    let context: &'static OnWake = Box::leak(Box::new(on_wake));
    let parameters: &'static mut DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS =
        Box::leak(Box::new(DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS {
            Callback: Some(woke),
            Context: (context as *const OnWake).cast_mut().cast(),
        }));
    let mut registration = std::ptr::null_mut();
    // SAFETY: `parameters` and its context are never freed.
    let result = unsafe {
        PowerRegisterSuspendResumeNotification(
            DEVICE_NOTIFY_CALLBACK,
            HANDLE((parameters as *mut DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS).cast()),
            &mut registration,
        )
    };
    if result != ERROR_SUCCESS {
        eprintln!("could not listen for the PC waking: {result:?}");
    }
}

unsafe extern "system" fn woke(
    context: *const core::ffi::c_void,
    kind: u32,
    _setting: *const core::ffi::c_void,
) -> u32 {
    if kind == PBT_APMRESUMEAUTOMATIC {
        // SAFETY: the context is the leaked `OnWake` registered above.
        let on_wake = unsafe { &*context.cast::<OnWake>() };
        on_wake();
    }
    ERROR_SUCCESS.0
}
