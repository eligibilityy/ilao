use std::{
    thread,
    time::{Duration, Instant},
};

use windows::Win32::UI::Input::KeyboardAndMouse::{VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT, VK_V};

use ilao_core::ClipboardContent;

use crate::{
    clipboard, focus,
    keys::{held, press_with_ctrl},
};

const WAIT_FOR_FOCUS: Duration = Duration::from_millis(500);
const WAIT_FOR_KEYS: Duration = Duration::from_secs(1);

pub fn paste(ours: isize, content: ClipboardContent) {
    thread::spawn(move || {
        if let Err(e) = clipboard::copy_content(ours, &content) {
            log::warn!("could not put what to paste on the clipboard: {e}");
            return;
        }
        let started = Instant::now();
        while focus::foreground() == ours && started.elapsed() < WAIT_FOR_FOCUS {
            thread::sleep(Duration::from_millis(10));
        }
        if focus::foreground() == ours || focus::foreground() == 0 {
            log::warn!("no app took focus back, so nothing was pasted");
            return;
        }
        let started = Instant::now();
        while held(&[VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN]) && started.elapsed() < WAIT_FOR_KEYS {
            thread::sleep(Duration::from_millis(10));
        }
        press_with_ctrl(VK_V);
    });
}
