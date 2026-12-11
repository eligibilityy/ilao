use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_RWIN, VK_SHIFT,
};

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
