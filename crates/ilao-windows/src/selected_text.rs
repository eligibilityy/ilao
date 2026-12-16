use std::{
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use windows::{
    Win32::{
        Foundation::{CloseHandle, HWND},
        System::{
            Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize},
            DataExchange::{GetClipboardSequenceNumber, RegisterClipboardFormatW},
            Threading::{
                OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
            },
        },
        UI::{
            Accessibility::{
                CUIAutomation8, IUIAutomation, IUIAutomation2, IUIAutomationElement, IUIAutomationTextPattern,
                UIA_TextPatternId,
            },
            Input::KeyboardAndMouse::{
                VK_C, VK_CONTROL, VK_LBUTTON, VK_LWIN, VK_MENU, VK_RBUTTON, VK_RETURN, VK_RWIN, VK_SHIFT,
            },
            WindowsAndMessaging::{GetClassNameW, GetWindowThreadProcessId},
        },
    },
    core::{Interface, PWSTR, w},
};

use crate::{
    clipboard::{self, OpenedClipboard, READ_WITHIN, Saved},
    focus::{self, WAIT_FOR_FOCUS},
    keys::{WAIT_FOR_KEYS, held, press_with_ctrl},
};

const WAIT_FOR_COPY: Duration = Duration::from_millis(400);
const COPY_SETTLES_IN: Duration = Duration::from_millis(15);
const WATCH_FOR_LATE_COPY: Duration = Duration::from_secs(3);
const APP_TAKES_FOCUS_IN: Duration = Duration::from_millis(30);
const ASK_AGAIN_AFTER: Duration = Duration::from_millis(150);
const ANSWER_WITHIN: Duration = Duration::from_millis(1000);
const MOST_PARENTS: usize = 12;
const MOST_TEXT: i32 = 100_000;
const EMBEDDED_OBJECT: char = '\u{fffc}';

const TERMINAL_WINDOWS: &[&str] = &["ConsoleWindowClass", "CASCADIA_HOSTING_WINDOW_CLASS", "PseudoConsoleWindow"];
const TERMINALS: &[&str] = &[
    "alacritty.exe",
    "conhost.exe",
    "ghostty.exe",
    "hyper.exe",
    "kitty.exe",
    "mintty.exe",
    "openconsole.exe",
    "putty.exe",
    "tabby.exe",
    "warp.exe",
    "wezterm-gui.exe",
    "windowsterminal.exe",
];
const EDITORS_WITH_A_TERMINAL: &[&str] = &[
    "antigravity.exe",
    "clion64.exe",
    "code - insiders.exe",
    "code.exe",
    "cursor.exe",
    "datagrip64.exe",
    "dataspell64.exe",
    "devenv.exe",
    "fleet.exe",
    "goland64.exe",
    "idea64.exe",
    "kiro.exe",
    "phpstorm64.exe",
    "positron.exe",
    "pycharm64.exe",
    "rider64.exe",
    "rubymine64.exe",
    "rustrover64.exe",
    "studio64.exe",
    "trae.exe",
    "vscodium.exe",
    "webstorm64.exe",
    "windsurf.exe",
    "zed.exe",
];
const CODE_EDITOR_CLASSES: &[&str] = &["native-edit-context", "inputarea"];
const TERMINAL_CLASS: &str = "xterm";

#[derive(Debug, Clone, PartialEq)]
enum Told {
    Text(String),
    Nothing,
    MaybePassword,
    Unsupported,
}

#[derive(Debug, Clone, Default, PartialEq)]
struct Place {
    exe: String,
    window_class: String,
    focused_class: String,
}

impl Place {
    fn is_terminal(&self) -> bool {
        TERMINAL_WINDOWS.contains(&self.window_class.as_str())
            || TERMINALS.contains(&self.exe.as_str())
            || self.focused_class.contains(TERMINAL_CLASS)
    }

    fn is_code_editor(&self) -> bool {
        CODE_EDITOR_CLASSES.iter().any(|class| self.focused_class.contains(class))
    }

    fn may_press_ctrl_c(&self, told: &Told) -> bool {
        if self.is_terminal() {
            return false;
        }
        match told {
            Told::Nothing => self.is_code_editor(),
            Told::Unsupported => self.is_code_editor() || !EDITORS_WITH_A_TERMINAL.contains(&self.exe.as_str()),
            Told::Text(_) | Told::MaybePassword => false,
        }
    }
}

pub fn read(ours: isize) -> Option<String> {
    let _turn = turn();
    wait_until(WAIT_FOR_FOCUS, || focus::foreground_other_than(ours).is_some());
    read_from(ours, focus::foreground_other_than(ours)?)
}

pub fn read_behind(ours: isize, app: Option<isize>, still_shown: impl Fn() -> bool) -> Option<String> {
    let _turn = turn();
    let app = app?;
    if !wait_until(WAIT_FOR_KEYS, || !held(&[VK_RETURN])) || focus::foreground() != ours {
        return None;
    }
    focus::give_focus_to(app);
    let text = wait_until(WAIT_FOR_FOCUS, || focus::foreground() == app).then(|| {
        thread::sleep(APP_TAKES_FOCUS_IN);
        read_from(ours, app)
    });
    if still_shown() && [app, 0].contains(&focus::foreground()) {
        focus::take_focus_back(ours);
    }
    text.flatten()
}

fn turn() -> impl Drop {
    static READING: Mutex<()> = Mutex::new(());
    READING.lock().unwrap_or_else(PoisonError::into_inner)
}

fn wait_until(within: Duration, mut done: impl FnMut() -> bool) -> bool {
    let started = Instant::now();
    loop {
        if done() {
            return true;
        }
        if started.elapsed() >= within {
            return false;
        }
        thread::sleep(Duration::from_millis(5));
    }
}

fn read_from(ours: isize, app: isize) -> Option<String> {
    let (told, place) = ask(app);
    match told {
        Told::Text(text) => Some(text),
        told if place.may_press_ctrl_c(&told) => copy_from(ours, app),
        _ => None,
    }
}

fn ask(app: isize) -> (Told, Place) {
    let mut place = Place { exe: exe_of(app), window_class: window_class_of(app), ..Place::default() };
    let until = Instant::now() + ANSWER_WITHIN;
    let Some(accessibility) = Accessibility::start() else { return (Told::MaybePassword, place) };
    let mut told = accessibility.ask(&mut place, until);
    if told == Told::Unsupported && Instant::now() + ASK_AGAIN_AFTER < until {
        thread::sleep(ASK_AGAIN_AFTER);
        told = accessibility.ask(&mut place, until);
    }
    (told, place)
}

struct ComTurn;

impl Drop for ComTurn {
    fn drop(&mut self) {
        // SAFETY: only made after CoInitializeEx succeeded on this thread.
        unsafe { CoUninitialize() };
    }
}

struct Accessibility {
    automation: IUIAutomation,
    _com: ComTurn,
}

impl Accessibility {
    fn start() -> Option<Self> {
        // SAFETY: plain COM calls on this thread. The guard is dropped after every COM object.
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok().ok()?;
            let com = ComTurn;
            let automation: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).ok()?;
            if let Ok(patient) = automation.cast::<IUIAutomation2>() {
                let wait = ANSWER_WITHIN.as_millis() as u32 / 2;
                let _ = patient.SetTransactionTimeout(wait);
                let _ = patient.SetConnectionTimeout(wait);
            }
            Some(Self { automation, _com: com })
        }
    }

    fn ask(&self, place: &mut Place, until: Instant) -> Told {
        // SAFETY: plain COM calls on live objects.
        unsafe {
            let Ok(focused) = self.automation.GetFocusedElement() else { return Told::MaybePassword };
            place.focused_class =
                focused.CurrentClassName().map(|class| String::from_utf16_lossy(&class)).unwrap_or_default();
            match focused.CurrentIsPassword() {
                Ok(is_password) if !is_password.as_bool() => {}
                _ => return Told::MaybePassword,
            }
            let Ok(walker) = self.automation.ControlViewWalker() else { return Told::Unsupported };
            let mut told = Told::Unsupported;
            let mut at = focused;
            for _ in 0..MOST_PARENTS {
                match selected_text_in(&at) {
                    Told::Text(text) => return Told::Text(text),
                    other if told == Told::Unsupported => told = other,
                    _ => {}
                }
                if Instant::now() >= until {
                    break;
                }
                let Ok(parent) = walker.GetParentElement(&at) else { break };
                at = parent;
            }
            told
        }
    }
}

fn selected_text_in(element: &IUIAutomationElement) -> Told {
    // SAFETY: plain COM calls on live objects.
    unsafe {
        let Ok(pattern) = element.GetCurrentPattern(UIA_TextPatternId) else { return Told::Unsupported };
        let Ok(pattern) = pattern.cast::<IUIAutomationTextPattern>() else { return Told::Unsupported };
        let ranges = match pattern.GetSelection() {
            Ok(ranges) => ranges,
            Err(e) if e.code().is_ok() => return Told::Nothing,
            Err(_) => return Told::Unsupported,
        };
        let parts =
            (0..ranges.Length().unwrap_or(0)).filter_map(|at| ranges.GetElement(at).ok()?.GetText(MOST_TEXT).ok());
        let text: String = parts.map(|part| String::from_utf16_lossy(&part).replace(EMBEDDED_OBJECT, "")).collect();
        if text.is_empty() { Told::Nothing } else { Told::Text(text) }
    }
}

fn process_of(window: isize) -> u32 {
    let mut process = 0;
    // SAFETY: plain Win32 call; a stale window handle leaves the process at 0.
    unsafe { GetWindowThreadProcessId(HWND(window as *mut _), Some(&mut process)) };
    process
}

fn exe_of(window: isize) -> String {
    // SAFETY: plain Win32 calls; the buffer's length is given, and the process handle is
    // closed.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process_of(window));
        let Ok(process) = process else { return String::new() };
        let mut buffer = [0u16; 1024];
        let mut length = buffer.len() as u32;
        let named = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buffer.as_mut_ptr()), &mut length);
        let _ = CloseHandle(process);
        if named.is_err() {
            return String::new();
        }
        let path = String::from_utf16_lossy(&buffer[..length as usize]);
        path.rsplit('\\').next().unwrap_or_default().to_lowercase()
    }
}

fn window_class_of(window: isize) -> String {
    let mut buffer = [0u16; 256];
    // SAFETY: plain Win32 call that writes at most the buffer's length.
    let length = unsafe { GetClassNameW(HWND(window as *mut _), &mut buffer) };
    String::from_utf16_lossy(&buffer[..length as usize])
}

static BORROWED: AtomicBool = AtomicBool::new(false);
static LATE_FROM: AtomicU32 = AtomicU32::new(0);
static COPIES: AtomicU32 = AtomicU32::new(0);
static PUT_BACK: AtomicU32 = AtomicU32::new(0);
static PUT_BACK_FOR_ANYONE: AtomicBool = AtomicBool::new(false);

pub(crate) fn changed_the_clipboard() -> bool {
    let late_from = LATE_FROM.load(Ordering::Acquire);
    BORROWED.load(Ordering::Acquire)
        || PUT_BACK.load(Ordering::Acquire) == sequence()
        || (late_from != 0 && clipboard::owner_process() == Some(late_from))
}

pub(crate) fn marked_only_by_us() -> bool {
    PUT_BACK_FOR_ANYONE.load(Ordering::Acquire) && PUT_BACK.load(Ordering::Acquire) == sequence()
}

fn sequence() -> u32 {
    // SAFETY: plain Win32 call.
    unsafe { GetClipboardSequenceNumber() }
}

struct Borrowed;

impl Borrowed {
    fn start() -> Self {
        BORROWED.store(true, Ordering::Release);
        Self
    }
}

impl Drop for Borrowed {
    fn drop(&mut self) {
        BORROWED.store(false, Ordering::Release);
    }
}

fn copy_from(ours: isize, app: isize) -> Option<String> {
    if !wait_until(WAIT_FOR_KEYS, || !held(&[VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN])) {
        return None;
    }
    let saved = clipboard::save()?;
    if focus::foreground() != app {
        return None;
    }
    let copy = COPIES.fetch_add(1, Ordering::AcqRel).wrapping_add(1);
    LATE_FROM.store(0, Ordering::Release);
    let borrowed = Borrowed::start();
    let before = sequence();
    press_with_ctrl(VK_C);
    if !wait_until(WAIT_FOR_COPY, || sequence() != before) {
        LATE_FROM.store(process_of(app), Ordering::Release);
        drop(borrowed);
        thread::spawn(move || undo_late_copy(ours, saved, before, copy));
        return None;
    }
    thread::sleep(COPY_SETTLES_IN);
    let text = copied();
    put_back(ours, saved);
    text
}

fn undo_late_copy(ours: isize, saved: Saved, before: u32, copy: u32) {
    let app = LATE_FROM.load(Ordering::Acquire);
    let superseded = || COPIES.load(Ordering::Acquire) != copy;
    let user_may_copy = || held(&[VK_CONTROL, VK_LBUTTON, VK_RBUTTON]);
    wait_until(WATCH_FOR_LATE_COPY, || superseded() || user_may_copy() || sequence() != before);
    if !superseded() && sequence() != before && app != 0 && clipboard::owner_process() == Some(app) {
        thread::sleep(COPY_SETTLES_IN);
        put_back(ours, saved);
    }
    if !superseded() {
        LATE_FROM.store(0, Ordering::Release);
    }
}

fn put_back(ours: isize, saved: Saved) {
    let marks = !saved.is_empty() && !saved.excluded();
    match clipboard::put_back(ours, saved) {
        Ok(()) => {
            PUT_BACK_FOR_ANYONE.store(marks, Ordering::Release);
            PUT_BACK.store(sequence(), Ordering::Release);
        }
        Err(e) => log::warn!("could not put the clipboard back after reading the Selected Text: {e}"),
    }
}

fn copied() -> Option<String> {
    let clipboard = OpenedClipboard::open(None, READ_WITHIN).ok()?;
    if clipboard.excluded() {
        return None;
    }
    // SAFETY: plain Win32 call with a static string.
    let custom = unsafe { RegisterClipboardFormatW(w!("Chromium Web Custom MIME Data Format")) };
    let from_nothing = clipboard.with_bytes(custom, made_with_nothing_selected).flatten();
    clipboard.text().filter(|text| was_selected(text, from_nothing))
}

fn made_with_nothing_selected(custom: &[u8]) -> Option<bool> {
    let holds = |wanted: &str| {
        let wanted: Vec<u8> = wanted.encode_utf16().flat_map(u16::to_le_bytes).collect();
        custom.windows(wanted.len()).any(|bytes| bytes == wanted)
    };
    if holds("\"isFromEmptySelection\":true") {
        return Some(true);
    }
    holds("\"isFromEmptySelection\":false").then_some(false)
}

fn was_selected(text: &str, from_nothing: Option<bool>) -> bool {
    let is_a_whole_line = || text.strip_suffix('\n').is_some_and(|line| !line.contains('\n'));
    !from_nothing.unwrap_or_else(is_a_whole_line)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(exe: &str, window_class: &str, focused_class: &str) -> Place {
        Place { exe: exe.into(), window_class: window_class.into(), focused_class: focused_class.into() }
    }

    #[test]
    fn terminals_never_get_a_ctrl_c() {
        for terminal in [
            place("windowsterminal.exe", "CASCADIA_HOSTING_WINDOW_CLASS", "TermControl"),
            place("pwsh.exe", "ConsoleWindowClass", ""),
            place("code.exe", "Chrome_WidgetWin_1", "xterm-helper-textarea"),
            place("chrome.exe", "Chrome_WidgetWin_1", "xterm-helper-textarea"),
        ] {
            for told in [Told::Nothing, Told::Unsupported] {
                assert!(!terminal.may_press_ctrl_c(&told), "{terminal:?} {told:?}");
            }
        }
    }

    #[test]
    fn nothing_selected_is_believed_except_in_code_editors() {
        assert!(!place("notepad.exe", "Notepad", "RichEditD2DPT").may_press_ctrl_c(&Told::Nothing));
        assert!(place("code.exe", "Chrome_WidgetWin_1", "native-edit-context").may_press_ctrl_c(&Told::Nothing));
        let older = place("cursor.exe", "Chrome_WidgetWin_1", "inputarea monaco-mouse-cursor-text");
        assert!(older.may_press_ctrl_c(&Told::Nothing));
    }

    #[test]
    fn an_app_that_cannot_say_gets_a_ctrl_c_unless_it_may_be_an_editors_terminal() {
        assert!(place("vesktop.exe", "Chrome_WidgetWin_1", "View").may_press_ctrl_c(&Told::Unsupported));
        assert!(!place("code.exe", "Chrome_WidgetWin_1", "View").may_press_ctrl_c(&Told::Unsupported));
        assert!(!place("idea64.exe", "SunAwtFrame", "").may_press_ctrl_c(&Told::Unsupported));
    }

    #[test]
    fn password_boxes_never_get_a_ctrl_c() {
        assert!(!place("code.exe", "Chrome_WidgetWin_1", "native-edit-context").may_press_ctrl_c(&Told::MaybePassword));
        assert!(!place("vesktop.exe", "Chrome_WidgetWin_1", "View").may_press_ctrl_c(&Told::MaybePassword));
    }

    #[test]
    fn a_line_copied_with_nothing_selected_does_not_count() {
        assert!(!was_selected("let a = 1;\r\n", None));
        assert!(!was_selected("\n", None));
        assert!(was_selected("let a", None));
        assert!(was_selected("one\ntwo\n", None));
        assert!(was_selected("let a = 1;\n", Some(false)));
        assert!(!was_selected("let a = 1;", Some(true)));
    }

    #[test]
    fn a_code_editors_own_mark_is_found_in_what_it_copied() {
        let custom = |json: &str| {
            let mut bytes = vec![9, 0, 0, 0];
            bytes.extend(format!("vscode-editor-data{json}").encode_utf16().flat_map(u16::to_le_bytes));
            bytes
        };
        let marked = |empty| custom(&format!(r#"{{"version":1,"isFromEmptySelection":{empty},"mode":"rust"}}"#));
        assert_eq!(made_with_nothing_selected(&marked(true)), Some(true));
        assert_eq!(made_with_nothing_selected(&marked(false)), Some(false));
        assert_eq!(made_with_nothing_selected(&custom("{}")), None);
    }
}
