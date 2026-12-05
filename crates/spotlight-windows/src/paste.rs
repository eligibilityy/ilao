use std::{
    thread,
    time::{Duration, Instant},
};

use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_CONTROL,
    VK_V,
};

use crate::{clipboard, focus};

const WAIT_FOR_FOCUS: Duration = Duration::from_millis(500);

// Hiding the launcher hands focus back to the app the user was in. Ctrl+V is pressed once
// that app has it, so the paste never lands in the launcher.
pub fn paste(ours: isize, text: &str) {
    if let Err(e) = clipboard::copy_text(ours, text) {
        eprintln!("could not put the text to paste on the clipboard: {e}");
        return;
    }
    thread::spawn(move || {
        let started = Instant::now();
        while focus::foreground() == ours && started.elapsed() < WAIT_FOR_FOCUS {
            thread::sleep(Duration::from_millis(10));
        }
        if focus::foreground() == ours || focus::foreground() == 0 {
            eprintln!("no app took focus back, so nothing was pasted");
            return;
        }
        press_ctrl_v();
    });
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
