use webview2_com::{
    AcceleratorKeyPressedEventHandler,
    Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_KEY_EVENT_KIND, COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN, COREWEBVIEW2_PHYSICAL_KEY_STATUS,
        ICoreWebView2_3, ICoreWebView2Controller,
    },
    TrySuspendCompletedHandler,
};
use windows_core::Interface;

const SPACE: u32 = 0x20;

/// The page never sees Alt+Space: WebView2 keeps it for the window's own menu.
pub fn on_alt_space(controller: &ICoreWebView2Controller, pressed: impl Fn() + 'static) -> windows_core::Result<()> {
    let handler = AcceleratorKeyPressedEventHandler::create(Box::new(move |_, event| {
        let Some(event) = event else { return Ok(()) };
        let (mut kind, mut key) = (COREWEBVIEW2_KEY_EVENT_KIND::default(), 0);
        let mut status = COREWEBVIEW2_PHYSICAL_KEY_STATUS::default();
        // SAFETY: COM calls on the event while WebView2 raises it, with pointers that outlive them.
        unsafe {
            event.KeyEventKind(&mut kind)?;
            event.VirtualKey(&mut key)?;
            event.PhysicalKeyStatus(&mut status)?;
            if kind != COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN || key != SPACE {
                return Ok(());
            }
            event.SetHandled(true)?;
        }
        if !status.WasKeyDown.as_bool() {
            pressed();
        }
        Ok(())
    }));
    // SAFETY: a COM call on the WebView2's own thread. The handler lives as long as the WebView2 does.
    unsafe { controller.add_AcceleratorKeyPressed(&handler, &mut 0) }
}

pub fn suspend(controller: &ICoreWebView2Controller) -> windows_core::Result<()> {
    // SAFETY: COM calls on the WebView2's own thread, where `with_webview` runs.
    unsafe {
        controller.SetIsVisible(false)?;
        let page: ICoreWebView2_3 = controller.CoreWebView2()?.cast()?;
        page.TrySuspend(&TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(()))))
    }
}

pub fn resume(controller: &ICoreWebView2Controller) -> windows_core::Result<()> {
    // SAFETY: as above.
    unsafe {
        let page: ICoreWebView2_3 = controller.CoreWebView2()?.cast()?;
        page.Resume()?;
        controller.SetIsVisible(true)
    }
}
