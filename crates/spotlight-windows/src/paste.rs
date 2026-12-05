use std::{
    thread,
    time::{Duration, Instant},
};

use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
    VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT, VK_V,
};

use spotlight_core::ClipboardContent;

use crate::{clipboard, focus};

const WAIT_FOR_FOCUS: Duration = Duration::from_millis(500);
const WAIT_FOR_KEYS: Duration = Duration::from_secs(1);

// Hiding the launcher hands focus back to the app the user was in. Ctrl+V is pressed once
// that app has it, so the paste never lands in the launcher, and once Shift, Alt and the
// Windows key are up, so the app doesn't get Ctrl+Shift+V or another shortcut.
// Reading and converting an image can take a moment, so even putting it on the clipboard
// happens off the UI thread.
pub fn paste(ours: isize, content: ClipboardContent) {
    thread::spawn(move || {
        if let Err(e) = clipboard::copy_content(ours, &content) {
            eprintln!("could not put what to paste on the clipboard: {e}");
            return;
        }
        let started = Instant::now();
        while focus::foreground() == ours && started.elapsed() < WAIT_FOR_FOCUS {
            thread::sleep(Duration::from_millis(10));
        }
        if focus::foreground() == ours || focus::foreground() == 0 {
            eprintln!("no app took focus back, so nothing was pasted");
            return;
        }
        let started = Instant::now();
        while held(&[VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN]) && started.elapsed() < WAIT_FOR_KEYS {
            thread::sleep(Duration::from_millis(10));
        }
        press_ctrl_v();
    });
}

fn held(keys: &[VIRTUAL_KEY]) -> bool {
    // SAFETY: plain Win32 call; the high bit says the key is down now.
    keys.iter().any(|&key| unsafe { GetAsyncKeyState(i32::from(key.0)) } < 0)
}

fn press_ctrl_v() {
    let key = |vk: VIRTUAL_KEY, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) },
                ..Default::default()
            },
        },
    };
    let inputs = [key(VK_CONTROL, false), key(VK_V, false), key(VK_V, true), key(VK_CONTROL, true)];
    // SAFETY: plain Win32 call with a correctly sized array of keyboard inputs.
    let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
    if sent as usize != inputs.len() {
        eprintln!("Windows took only {sent} of the {} key presses for Ctrl+V", inputs.len());
    }
}
