use std::{
    cell::RefCell,
    sync::Once,
    time::{Duration, Instant},
};

use spotlight_plugin_host::{FileIndex, FoundFile, IndexUnavailable};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        System::{DataExchange::COPYDATASTRUCT, LibraryLoader::GetModuleHandleW},
        UI::{
            Shell::{OAIF_ALLOW_REGISTRATION, OAIF_EXEC, OPENASINFO, SHOpenWithDialog},
            WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowW, HWND_MESSAGE, MSG,
                MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW, QS_ALLINPUT, RegisterClassW, SMTO_ABORTIFHUNG,
                SMTO_NORMAL, SendMessageTimeoutW, TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WM_COPYDATA,
                WNDCLASSW,
            },
        },
    },
    core::{HSTRING, PCWSTR, w},
};

// Everything 1.4's window-message interface, from the Everything SDK's everything_ipc.h.
const EVERYTHING_WINDOW: PCWSTR = w!("EVERYTHING_TASKBAR_NOTIFICATION");
const COPYDATA_QUERY2W: usize = 18;
const REQUEST_FULL_PATH_AND_NAME: u32 = 0x4;
const SORT_DATE_MODIFIED_DESCENDING: u32 = 14;
const REPLY: usize = 0x5350_4c54;
const REPLY_WINDOW: PCWSTR = w!("SpotlightEverythingReply");
const WAIT_FOR_REPLY: Duration = Duration::from_secs(2);

const SKIPPED: &[&str] =
    &[r"!C:\Windows\", r"!\AppData\", r"!\$Recycle.Bin\", r"!\node_modules\", r"!\.git\", r"!\target\"];

thread_local! {
    static REPLIED: RefCell<Option<Vec<u8>>> = const { RefCell::new(None) };
}

pub struct Everything;

impl FileIndex for Everything {
    fn search(&self, query: &str, limit: usize) -> Result<Vec<FoundFile>, IndexUnavailable> {
        let reply = ask_everything(&everything_search(query), limit)?;
        Ok(reply
            .map(|reply| read_paths(&reply))
            .unwrap_or_default()
            .into_iter()
            .map(|path| FoundFile { path })
            .collect())
    }
}

// The person's text is grouped, with any open quote closed, so that its `|` or `"` can't
// swallow the exclusions.
fn everything_search(query: &str) -> String {
    let close = if query.matches('"').count() % 2 == 1 { "\"" } else { "" };
    format!("<{query}{close}> {}", SKIPPED.join(" "))
}

// No window, or a hung one, means Everything isn't there. A reply that is merely slow comes back
// as no Results.
fn ask_everything(search: &str, limit: usize) -> Result<Option<Vec<u8>>, IndexUnavailable> {
    // SAFETY: the reply window lives on this thread for the whole exchange and is destroyed
    // before returning. Everything reads the query only during SendMessageW, while `query`
    // and `data` are alive.
    unsafe {
        let everything = FindWindowW(EVERYTHING_WINDOW, PCWSTR::null()).map_err(|_| IndexUnavailable)?;
        let reply_window = reply_window().ok_or(IndexUnavailable)?;
        let mut query: Vec<u8> = vec![];
        for field in [
            reply_window.0 as usize as u32,
            REPLY as u32,
            0,
            0,
            limit as u32,
            REQUEST_FULL_PATH_AND_NAME,
            SORT_DATE_MODIFIED_DESCENDING,
        ] {
            query.extend(field.to_le_bytes());
        }
        query.extend(search.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
        let data =
            COPYDATASTRUCT { dwData: COPYDATA_QUERY2W, cbData: query.len() as u32, lpData: query.as_mut_ptr().cast() };
        REPLIED.with_borrow_mut(|replied| *replied = None);
        let mut accepted = 0;
        let sent = SendMessageTimeoutW(
            everything,
            WM_COPYDATA,
            WPARAM(reply_window.0 as usize),
            LPARAM(&data as *const COPYDATASTRUCT as isize),
            SMTO_NORMAL | SMTO_ABORTIFHUNG,
            WAIT_FOR_REPLY.as_millis() as u32,
            Some(&mut accepted),
        );
        let reply = if sent.0 != 0 && accepted != 0 { Ok(wait_for_reply()) } else { Err(IndexUnavailable) };
        let _ = DestroyWindow(reply_window);
        reply
    }
}

unsafe fn reply_window() -> Option<HWND> {
    static REGISTER: Once = Once::new();
    // SAFETY: the class is registered once with a procedure that outlives every window.
    unsafe {
        let instance = GetModuleHandleW(None).ok()?;
        REGISTER.call_once(|| {
            let class = WNDCLASSW {
                lpfnWndProc: Some(receive_reply),
                hInstance: instance.into(),
                lpszClassName: REPLY_WINDOW,
                ..Default::default()
            };
            RegisterClassW(&class);
        });
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            REPLY_WINDOW,
            PCWSTR::null(),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            Some(instance.into()),
            None,
        )
        .ok()
    }
}

unsafe fn wait_for_reply() -> Option<Vec<u8>> {
    let started = Instant::now();
    loop {
        // SAFETY: an ordinary message loop on the thread that owns the reply window.
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            if let Some(reply) = REPLIED.with_borrow_mut(Option::take) {
                return Some(reply);
            }
            let left = WAIT_FOR_REPLY.checked_sub(started.elapsed())?;
            MsgWaitForMultipleObjects(None, false, left.as_millis() as u32, QS_ALLINPUT);
        }
    }
}

unsafe extern "system" fn receive_reply(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: for WM_COPYDATA, `lparam` points to a COPYDATASTRUCT that is valid during this
    // call only, so its bytes are copied out.
    unsafe {
        if msg == WM_COPYDATA {
            let data = &*(lparam.0 as *const COPYDATASTRUCT);
            if data.dwData == REPLY {
                let bytes = std::slice::from_raw_parts(data.lpData as *const u8, data.cbData as usize).to_vec();
                REPLIED.with_borrow_mut(|replied| *replied = Some(bytes));
                return LRESULT(1);
            }
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}

// EVERYTHING_IPC_LIST2: five u32s (totitems, numitems, offset, request_flags, sort_type), then
// numitems pairs of u32 (flags, data_offset). Each item's data, at data_offset from the start,
// is a u32 length followed by that many UTF-16 units.
fn read_paths(reply: &[u8]) -> Vec<String> {
    let u32_at = |at: usize| reply.get(at..at + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
    let Some(count) = u32_at(4) else { return vec![] };
    (0..count as usize)
        .filter_map(|item| {
            let data = u32_at(20 + item * 8 + 4)? as usize;
            let len = u32_at(data)? as usize;
            let units = reply.get(data + 4..data + 4 + len * 2)?;
            let units: Vec<u16> = units.as_chunks::<2>().0.iter().map(|&u| u16::from_le_bytes(u)).collect();
            Some(String::from_utf16_lossy(&units))
        })
        .collect()
}

pub fn open_with(path: String) {
    std::thread::spawn(move || {
        let file = HSTRING::from(&path);
        let info = OPENASINFO {
            pcszFile: PCWSTR(file.as_ptr()),
            pcszClass: PCWSTR::null(),
            oaifInFlags: OAIF_ALLOW_REGISTRATION | OAIF_EXEC,
        };
        // SAFETY: `file` outlives the call.
        if let Err(e) = crate::apps::with_com(|| unsafe { SHOpenWithDialog(None, &info) }) {
            eprintln!("could not show Open With for {path}: {e}");
        }
    });
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn the_persons_text_cannot_swallow_the_exclusions() {
        assert!(everything_search(r#""report"#).starts_with(r#"<"report"> !C:\Windows\"#));
        assert!(everything_search("foo |").starts_with("<foo |> !"));
    }

    #[test]
    fn everything_finds_a_new_file_and_skips_node_modules() {
        if Everything.search("spotlight", 1).is_err() {
            eprintln!("skipped: Everything isn't running");
            return;
        }
        // Not under the temp folder: AppData is skipped.
        let name = format!("spotlight-adapter-test-{}", std::process::id());
        let folder = std::path::PathBuf::from(std::env::var("USERPROFILE").unwrap()).join(&name);
        let hidden = folder.join("node_modules");
        fs::create_dir_all(&hidden).unwrap();
        fs::write(folder.join(format!("{name}.txt")), "found").unwrap();
        fs::write(hidden.join(format!("{name}-hidden.txt")), "skipped").unwrap();
        std::thread::sleep(Duration::from_secs(2));

        let found = Everything.search(&name, 50);
        let _ = fs::remove_dir_all(&folder);

        let paths: Vec<String> = found.unwrap().into_iter().map(|f| f.path).collect();
        assert!(paths.iter().any(|p| p.ends_with(&format!("{name}.txt"))), "{paths:?}");
        assert!(!paths.iter().any(|p| p.contains("node_modules")), "{paths:?}");
    }
}
