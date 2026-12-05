// Suspending the page while the launcher sits hidden frees much of WebView2's memory. A
// suspended page must be made invisible first, and visible again after resuming.

use webview2_com::{
    Microsoft::Web::WebView2::Win32::{ICoreWebView2_3, ICoreWebView2Controller},
    TrySuspendCompletedHandler,
};
use windows_core::Interface;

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
