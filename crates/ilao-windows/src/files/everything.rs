use std::{
    cell::RefCell,
    collections::HashMap,
    sync::Once,
    time::{Duration, Instant, SystemTime},
};

use ilao_plugin_host::{FileScope, Fit, FoundFile, Words, best_first};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        System::{DataExchange::COPYDATASTRUCT, LibraryLoader::GetModuleHandleW},
        UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowW, HWND_MESSAGE, MSG,
            MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW, QS_ALLINPUT, RegisterClassW, SMTO_ABORTIFHUNG,
            SMTO_NORMAL, SendMessageTimeoutW, TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WM_COPYDATA, WM_USER,
            WNDCLASSW,
        },
    },
    core::{PCWSTR, w},
};

use super::reading::{is_hidden, seconds};

const EVERYTHING_WINDOW: PCWSTR = w!("EVERYTHING_TASKBAR_NOTIFICATION");
const COPYDATA_QUERY2W: usize = 18;
const IS_DB_LOADED: usize = 401;
const REQUEST_FULL_PATH_AND_NAME: u32 = 0x4;
const REQUEST_DATE_MODIFIED: u32 = 0x40;
const SORT_DATE_MODIFIED_DESCENDING: u32 = 14;
const UNITS_A_SECOND: u64 = 10_000_000;
const SECONDS_FROM_1601_TO_1970: u64 = 11_644_473_600;
const REPLY: usize = 0x5350_4c54;
const REPLY_WINDOW: PCWSTR = w!("IlaoEverythingReply");
const WAIT_FOR_REPLY: Duration = Duration::from_secs(2);
const WAIT_FOR_LOADED: u32 = 200;
const MOST_ASKED_FOR: usize = 1000;

thread_local! {
    static REPLIED: RefCell<Option<Vec<u8>>> = const { RefCell::new(None) };
}

pub fn window() -> Option<isize> {
    // SAFETY: plain Win32 calls. The message carries no pointers.
    unsafe {
        let window = FindWindowW(EVERYTHING_WINDOW, PCWSTR::null()).ok()?;
        let mut loaded = 1;
        let asked = (WM_USER, WPARAM(IS_DB_LOADED), LPARAM(0));
        SendMessageTimeoutW(window, asked.0, asked.1, asked.2, SMTO_ABORTIFHUNG, WAIT_FOR_LOADED, Some(&mut loaded));
        (loaded != 0).then_some(window.0 as isize)
    }
}

pub fn search(window: isize, words: &Words, scope: &FileScope, limit: usize) -> Option<Vec<FoundFile>> {
    let places = places(scope);
    let ask_for = |what: &str, within: &str| Some(files_in(&ask(window, &format!("{what} {within}"), MOST_ASKED_FOR)?));
    let best_of = |files: &[FoundFile]| {
        let covered = files.iter().filter(|file| !scope.skips(&file.path)).cloned().collect();
        shown(best_first(covered, words, usize::MAX), scope, limit)
    };
    let names = words.each().iter().map(|word| format!("\"{word}\"")).collect::<Vec<_>>().join(" ");
    let phrase = words.phrase();
    let (mut files, mut cut_off) = (vec![], vec![]);
    for within in &places {
        let newest = ask_for(&names, within)?;
        if newest.len() == MOST_ASKED_FOR {
            cut_off.push(within);
            for better in
                [format!("wfn:\"{phrase}\""), format!("startwith:\"{phrase}.\""), format!("startwith:\"{phrase}\"")]
            {
                files.extend(ask_for(&better, within)?);
            }
        }
        files.extend(newest);
    }
    let best = best_of(&files);
    let starts = |file: &FoundFile| words.fit(&file.name().to_lowercase()).is_some_and(|fit| fit <= Fit::StartOfName);
    if cut_off.is_empty() || best.len() == limit && best.iter().all(starts) {
        return Some(best);
    }
    for within in cut_off {
        files.extend(ask_for(&names, &format!("{within} {}", starting_words(words)))?);
    }
    Some(best_of(&files))
}

pub fn recently_changed(window: isize, scope: &FileScope, limit: usize) -> Option<Vec<FoundFile>> {
    let mut files = vec![];
    for within in places(scope) {
        files.extend(files_in(&ask(window, &format!("file: {within}"), MOST_ASKED_FOR)?));
    }
    let now = seconds(SystemTime::now());
    files.retain(|file| file.changed <= now && !scope.skips(&file.path));
    files.sort_by(|a, b| b.changed.cmp(&a.changed).then_with(|| a.path.cmp(&b.path)));
    files.dedup();
    Some(shown(files, scope, limit))
}

fn places(scope: &FileScope) -> Vec<String> {
    let inside = |folder: &String| format!("\"{folder}\\\"");
    let never: String = scope.never().iter().map(|folder| format!(" !{}", inside(folder))).collect();
    let anywhere = FileScope::skipped_anywhere().iter().map(|name| format!(r#" !"\{name}\""#));
    let at_top = FileScope::skipped_at_top().iter().map(|name| format!(r#" !":\{name}\""#));
    let skipped: String = anywhere.chain(at_top).collect();
    let usual = format!(r#"!"\."{skipped}{never}"#);
    std::iter::once(usual).chain(scope.also().iter().map(|folder| format!("{}{never}", inside(folder)))).collect()
}

fn starting_words(words: &Words) -> String {
    let starting = words.each().iter().filter(|word| word.starts_with(char::is_alphanumeric));
    let starts = starting.map(|word| format!(r#"regex:"(^|[^\p{{L}}\p{{N}}]){}""#, in_regex(word)));
    starts.collect::<Vec<_>>().join(" ")
}

fn in_regex(text: &str) -> String {
    let special = |c: char| c.is_ascii_punctuation();
    text.chars().flat_map(|c| special(c).then_some('\\').into_iter().chain([c])).collect()
}

fn shown(files: Vec<FoundFile>, scope: &FileScope, limit: usize) -> Vec<FoundFile> {
    let mut hidden: HashMap<String, bool> = HashMap::new();
    let is_shown = |file: &FoundFile| {
        let added = scope.added_folder_of(&file.path).map_or(2, str::len);
        let mut ends =
            file.path.match_indices('\\').map(|(at, _)| at).filter(|at| *at > added).chain([file.path.len()]);
        ends.all(|end| {
            let path = &file.path[..end];
            !*hidden
                .entry(path.to_string())
                .or_insert_with(|| std::fs::symlink_metadata(path).is_ok_and(|about| is_hidden(&about)))
        })
    };
    files.into_iter().filter(is_shown).take(limit).collect()
}

fn ask(window: isize, search: &str, limit: usize) -> Option<Vec<u8>> {
    // SAFETY: the reply window lives on this thread for the whole exchange and is destroyed
    // before returning. Everything reads the query only during SendMessageW, while `query`
    // and `data` are alive.
    unsafe {
        let reply_window = reply_window()?;
        let mut query: Vec<u8> = vec![];
        for field in [
            reply_window.0 as usize as u32,
            REPLY as u32,
            0,
            0,
            limit as u32,
            REQUEST_FULL_PATH_AND_NAME | REQUEST_DATE_MODIFIED,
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
            HWND(window as *mut _),
            WM_COPYDATA,
            WPARAM(reply_window.0 as usize),
            LPARAM(&data as *const COPYDATASTRUCT as isize),
            SMTO_NORMAL | SMTO_ABORTIFHUNG,
            WAIT_FOR_REPLY.as_millis() as u32,
            Some(&mut accepted),
        );
        let reply = if sent.0 != 0 && accepted != 0 { wait_for_reply() } else { None };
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

fn files_in(reply: &[u8]) -> Vec<FoundFile> {
    let u32_at = |at: usize| reply.get(at..at + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
    let Some(count) = u32_at(4) else { return vec![] };
    let file = |item: usize| {
        let data = u32_at(20 + item * 8 + 4)? as usize;
        let len = u32_at(data)? as usize;
        let units = reply.get(data + 4..data + 4 + len * 2)?;
        let units: Vec<u16> = units.as_chunks::<2>().0.iter().map(|&u| u16::from_le_bytes(u)).collect();
        let changed = data + 4 + (len + 1) * 2;
        let changed = u64::from(u32_at(changed)?) | u64::from(u32_at(changed + 4)?) << 32;
        let changed = (changed / UNITS_A_SECOND).saturating_sub(SECONDS_FROM_1601_TO_1970) as u32;
        Some(FoundFile { path: String::from_utf16_lossy(&units), changed })
    };
    (0..count as usize).filter_map(file).collect()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn what_is_typed_is_never_taken_as_a_search_operator() {
        assert_eq!(in_regex("a.b|c"), r"a\.b\|c");
        assert!(starting_words(&Words::typed("a+").unwrap()).ends_with(r#"a\+""#));
        assert_eq!(starting_words(&Words::typed(".pdf").unwrap()), "");
    }

    #[test]
    fn everything_finds_a_new_file_in_the_folders_that_are_covered() {
        let Some(window) = window() else {
            eprintln!("skipped: Everything isn't running");
            return;
        };
        let name = format!("ilao-adapter-test-{}", std::process::id());
        let folder = std::path::PathBuf::from(std::env::var("USERPROFILE").unwrap()).join(&name);
        for inside in ["", "node_modules", ".dot", "left out"] {
            fs::create_dir_all(folder.join(inside)).unwrap();
            fs::write(folder.join(inside).join(format!("{name} in {inside}.txt")), "x").unwrap();
        }
        std::thread::sleep(Duration::from_secs(2));
        let scope =
            FileScope::new(&folder.join(".dot").display().to_string(), &folder.join("left out").display().to_string());

        let found = search(window, &Words::typed(&name).unwrap(), &scope, 50);
        let recent = recently_changed(window, &scope, 50);
        let _ = fs::remove_dir_all(&folder);

        let mut names: Vec<String> = found.unwrap().iter().map(|f| f.name().to_string()).collect();
        names.sort();
        assert_eq!(names, [name.clone(), format!("{name} in .dot.txt"), format!("{name} in .txt")]);
        let recent = recent.unwrap();
        assert!(recent.iter().any(|file| file.name() == format!("{name} in .txt")), "{recent:?}");
    }

    #[test]
    fn a_common_letter_still_finds_the_whole_name_first() {
        let Some(window) = window() else {
            eprintln!("skipped: Everything isn't running");
            return;
        };
        let words = Words::typed("e").unwrap();

        let found = search(window, &words, &FileScope::default(), 50).unwrap();

        let fits: Vec<_> = found.iter().map(|file| words.fit(&file.name().to_lowercase())).collect();
        assert!(fits.is_sorted() && fits.len() == 50, "{fits:?}");
    }
}
