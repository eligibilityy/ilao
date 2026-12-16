use std::time::Duration;

use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
    VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_RWIN, VK_SHIFT,
};

pub(crate) const WAIT_FOR_KEYS: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BesidesAlt {
    pub ctrl: bool,
    pub shift: bool,
    pub win: bool,
}

pub fn held_besides_alt() -> BesidesAlt {
    BesidesAlt { ctrl: held(&[VK_CONTROL]), shift: held(&[VK_SHIFT]), win: held(&[VK_LWIN, VK_RWIN]) }
}

pub(crate) fn held(keys: &[VIRTUAL_KEY]) -> bool {
    // SAFETY: plain Win32 call; the high bit says the key is down now.
    keys.iter().any(|&key| unsafe { GetAsyncKeyState(i32::from(key.0)) } < 0)
}

pub(crate) fn press_with_ctrl(letter: VIRTUAL_KEY) {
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
    let inputs = [key(VK_CONTROL, false), key(letter, false), key(letter, true), key(VK_CONTROL, true)];
    // SAFETY: plain Win32 call with a correctly sized array of keyboard inputs.
    let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
    if sent as usize != inputs.len() {
        log::warn!("Windows took only {sent} of the {} key presses", inputs.len());
    }
}
