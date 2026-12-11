use windows::Win32::System::SystemInformation::GetLocalTime;

pub fn local_time() -> String {
    // SAFETY: plain Win32 call that returns a value.
    let t = unsafe { GetLocalTime() };
    format!("{}-{:02}-{:02} {:02}:{:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}
