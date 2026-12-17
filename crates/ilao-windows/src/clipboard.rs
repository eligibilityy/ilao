use std::{
    sync::{Mutex, MutexGuard, TryLockError},
    thread,
    time::{Duration, Instant},
};

use ilao_core::ClipboardContent;
use ilao_plugin_host::ClipboardBusy;
use windows::{
    Win32::{
        Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND, LPARAM, WPARAM},
        Graphics::Gdi::{BI_RGB, BITMAPINFOHEADER},
        System::{
            DataExchange::{
                CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData, GetClipboardOwner,
                IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
            },
            Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock},
        },
        UI::{
            Shell::DROPFILES,
            WindowsAndMessaging::{GetWindowThreadProcessId, IsWindow, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_NULL},
        },
    },
    core::{PCWSTR, w},
};

use crate::selected_text;

pub(crate) const CF_UNICODETEXT: u32 = 13;
pub(crate) const CF_DIB: u32 = 8;
pub(crate) const CF_HDROP: u32 = 15;
pub(crate) const READ_WITHIN: Duration = Duration::from_millis(500);
const WRITE_WITHIN: Duration = Duration::from_millis(50);

pub fn copy_text(ours: isize, text: &str) -> windows::core::Result<()> {
    put(ours, vec![(CF_UNICODETEXT, text_bytes(text))])
}

pub fn copy_content(ours: isize, content: &ClipboardContent) -> windows::core::Result<()> {
    let formats = match content {
        ClipboardContent::Text { text } => vec![(CF_UNICODETEXT, text_bytes(text))],
        ClipboardContent::Files { paths } => vec![(CF_HDROP, drop_files(paths))],
        ClipboardContent::Image { path } => {
            let png = std::fs::read(path).map_err(|e| failure(e.to_string()))?;
            let dib = dib_of_png(&png).ok_or_else(|| failure(format!("{path} is not a PNG")))?;
            // SAFETY: plain Win32 call with a static string.
            let png_format = unsafe { RegisterClipboardFormatW(w!("PNG")) };
            vec![(CF_DIB, dib), (png_format, png)]
        }
    };
    put(ours, formats)
}

static OURS: Mutex<()> = Mutex::new(());

pub fn current_text() -> Result<Option<String>, ClipboardBusy> {
    if !owner_answers() {
        return Err(ClipboardBusy);
    }
    let clipboard = OpenedClipboard::open(None, READ_WITHIN).map_err(|_| ClipboardBusy)?;
    let text = if clipboard.excluded() && !selected_text::marked_only_by_us() { None } else { clipboard.text() };
    Ok(text.filter(|text| !text.is_empty()))
}

const KEEP_FROM_MONITORS: PCWSTR = w!("ExcludeClipboardContentFromMonitorProcessing");
const KEEP_OUT_OF_HISTORY: PCWSTR = w!("CanIncludeInClipboardHistory");

pub(crate) struct Saved {
    formats: Vec<(u32, Vec<u8>)>,
    excluded: bool,
}

impl Saved {
    pub(crate) fn is_empty(&self) -> bool {
        self.formats.is_empty()
    }

    pub(crate) fn excluded(&self) -> bool {
        self.excluded
    }
}

pub(crate) fn save() -> Option<Saved> {
    if !owner_answers() {
        return None;
    }
    let clipboard = OpenedClipboard::open(None, READ_WITHIN).ok()?;
    let offered = clipboard.formats();
    let memory = offered.iter().filter(|&&format| !holds_a_handle(format));
    let formats: Vec<_> =
        memory.filter_map(|&format| Some((format, clipboard.with_bytes(format, <[u8]>::to_vec)?))).collect();
    (offered.is_empty() || !formats.is_empty())
        .then(|| Saved { formats, excluded: clipboard.excluded() && !selected_text::marked_only_by_us() })
}

pub(crate) fn put_back(ours: isize, saved: Saved) -> windows::core::Result<()> {
    let mut formats = saved.formats;
    if !formats.is_empty() {
        let mut mark = |name: PCWSTR| {
            // SAFETY: plain Win32 call with a static string.
            let mark = unsafe { RegisterClipboardFormatW(name) };
            formats.retain(|(format, _)| *format != mark);
            formats.push((mark, vec![0; 4]));
        };
        mark(KEEP_OUT_OF_HISTORY);
        if saved.excluded {
            mark(KEEP_FROM_MONITORS);
        }
    }
    put_within(ours, formats, READ_WITHIN)
}

fn holds_a_handle(format: u32) -> bool {
    const BITMAP: u32 = 2;
    const METAFILE: u32 = 3;
    const PALETTE: u32 = 9;
    const ENHANCED_METAFILE: u32 = 14;
    const OWNER_DRAWN_AND_DISPLAY: std::ops::RangeInclusive<u32> = 0x80..=0x8e;
    const PRIVATE_AND_GDI: std::ops::Range<u32> = 0x200..0x400;
    matches!(format, BITMAP | METAFILE | PALETTE | ENHANCED_METAFILE)
        || OWNER_DRAWN_AND_DISPLAY.contains(&format)
        || PRIVATE_AND_GDI.contains(&format)
}

pub(crate) fn owner_process() -> Option<u32> {
    // SAFETY: plain Win32 calls; a stale window handle leaves the process at 0.
    unsafe {
        let mut process = 0;
        GetWindowThreadProcessId(GetClipboardOwner().ok()?, Some(&mut process));
        (process != 0).then_some(process)
    }
}

fn owner_answers() -> bool {
    // SAFETY: plain Win32 calls; a stale window handle just makes the message fail.
    unsafe {
        let Ok(owner) = GetClipboardOwner() else { return true };
        let waited = READ_WITHIN.as_millis() as u32;
        let answer = SendMessageTimeoutW(owner, WM_NULL, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, waited, None);
        answer.0 != 0 || !IsWindow(Some(owner)).as_bool()
    }
}

pub(crate) struct OpenedClipboard {
    _turn: MutexGuard<'static, ()>,
}

impl OpenedClipboard {
    pub(crate) fn open(window: Option<HWND>, within: Duration) -> windows::core::Result<Self> {
        let started = Instant::now();
        loop {
            let turn = match OURS.try_lock() {
                Ok(turn) => Ok(turn),
                Err(TryLockError::Poisoned(turn)) => Ok(turn.into_inner()),
                Err(TryLockError::WouldBlock) => Err(failure("ilao is already using the clipboard".into())),
            };
            // SAFETY: plain Win32 call; a stale window handle just makes it fail. Closed
            // again on drop.
            let opened = turn.and_then(|turn| unsafe { OpenClipboard(window) }.map(|()| Self { _turn: turn }));
            if opened.is_ok() || started.elapsed() >= within {
                return opened;
            }
            thread::sleep(Duration::from_millis(10));
        }
    }

    fn formats(&self) -> Vec<u32> {
        // SAFETY: the clipboard is open. The list ends at 0.
        let next = |&format: &u32| unsafe { EnumClipboardFormats(format) };
        std::iter::successors(Some(0), |format| Some(next(format)).filter(|&format| format != 0)).skip(1).collect()
    }

    pub(crate) fn excluded(&self) -> bool {
        // SAFETY: plain Win32 calls on the open clipboard, with static strings.
        unsafe {
            let marked = |name: PCWSTR| IsClipboardFormatAvailable(RegisterClipboardFormatW(name)).is_ok();
            if marked(KEEP_FROM_MONITORS) || marked(w!("Clipboard Viewer Ignore")) {
                return true;
            }
            let history = RegisterClipboardFormatW(KEEP_OUT_OF_HISTORY);
            self.with_bytes(history, |bytes| bytes.get(..4) == Some(&[0, 0, 0, 0])).unwrap_or(false)
        }
    }

    pub(crate) fn text(&self) -> Option<String> {
        self.with_bytes(CF_UNICODETEXT, |bytes| {
            let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|&pair| u16::from_le_bytes(pair)).collect();
            String::from_utf16_lossy(units.split(|&u| u == 0).next().unwrap_or_default())
        })
    }

    pub(crate) fn with_bytes<T>(&self, format: u32, read: impl FnOnce(&[u8]) -> T) -> Option<T> {
        // SAFETY: the clipboard is open, and the block is read only within its size while
        // locked.
        unsafe {
            let block = HGLOBAL(GetClipboardData(format).ok()?.0);
            let start = GlobalLock(block) as *const u8;
            if start.is_null() {
                return None;
            }
            let result = read(std::slice::from_raw_parts(start, GlobalSize(block)));
            let _ = GlobalUnlock(block);
            Some(result)
        }
    }
}

impl Drop for OpenedClipboard {
    fn drop(&mut self) {
        // SAFETY: the clipboard is open, and only this guard closes it.
        unsafe {
            let _ = CloseClipboard();
        }
    }
}

fn put(ours: isize, formats: Vec<(u32, Vec<u8>)>) -> windows::core::Result<()> {
    put_within(ours, formats, WRITE_WITHIN)
}

fn put_within(ours: isize, formats: Vec<(u32, Vec<u8>)>, within: Duration) -> windows::core::Result<()> {
    let mut blocks = vec![];
    for (format, bytes) in formats {
        match block(&bytes) {
            Ok(block) => blocks.push((format, block)),
            Err(e) => {
                free(&blocks);
                return Err(e);
            }
        }
    }
    let clipboard = match OpenedClipboard::open(Some(HWND(ours as *mut _)), within) {
        Ok(clipboard) => clipboard,
        Err(e) => {
            free(&blocks);
            return Err(e);
        }
    };
    // SAFETY: the clipboard is open. Once SetClipboardData succeeds, Windows owns that
    // block; the ones it never took are still ours to free.
    let result = unsafe { EmptyClipboard() };
    let mut given = 0;
    if result.is_ok() {
        for (format, block) in &blocks {
            if unsafe { SetClipboardData(*format, Some(HANDLE(block.0))) }.is_err() {
                break;
            }
            given += 1;
        }
    }
    free(&blocks[given..]);
    let result = result.and(if given == blocks.len() { Ok(()) } else { Err(windows::core::Error::from_thread()) });
    drop(clipboard);
    result
}

fn free(blocks: &[(u32, HGLOBAL)]) {
    for (_, block) in blocks {
        // SAFETY: Windows never took these blocks.
        unsafe {
            let _ = GlobalFree(Some(*block));
        }
    }
}

fn block(bytes: &[u8]) -> windows::core::Result<HGLOBAL> {
    // SAFETY: the block is sized for `bytes` and written only while locked. It's freed
    // here if locking fails.
    unsafe {
        let block = GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1))?;
        let target = GlobalLock(block) as *mut u8;
        if target.is_null() {
            let error = windows::core::Error::from_thread();
            let _ = GlobalFree(Some(block));
            return Err(error);
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), target, bytes.len());
        let _ = GlobalUnlock(block);
        Ok(block)
    }
}

fn failure(message: String) -> windows::core::Error {
    windows::core::Error::new(windows::core::HRESULT(-1), message)
}

pub(crate) fn bytes_of<T: Copy>(plain: &T) -> Vec<u8> {
    // SAFETY: only used with Win32 header structs, which are plain data with no padding.
    unsafe { std::slice::from_raw_parts((&raw const *plain).cast::<u8>(), size_of::<T>()) }.to_vec()
}

fn text_bytes(text: &str) -> Vec<u8> {
    text.encode_utf16().chain(std::iter::once(0)).flat_map(u16::to_le_bytes).collect()
}

fn drop_files(paths: &[String]) -> Vec<u8> {
    let header = DROPFILES { pFiles: size_of::<DROPFILES>() as u32, fWide: true.into(), ..Default::default() };
    let mut bytes = bytes_of(&header);
    for path in paths {
        bytes.extend(text_bytes(path));
    }
    bytes.extend([0, 0]);
    bytes
}

pub(crate) fn dib_of_png(png: &[u8]) -> Option<Vec<u8>> {
    let (width, height, rgba) = decode_png(png)?;
    let header = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: width as i32,
        biHeight: height as i32,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        ..Default::default()
    };
    let mut dib = bytes_of(&header);
    for row in rgba.chunks_exact(width as usize * 4).rev() {
        dib.extend(row.as_chunks::<4>().0.iter().flat_map(|&[r, g, b, a]| [b, g, r, a]));
    }
    Some(dib)
}

fn decode_png(png: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let mut pixels = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut pixels).ok()?;
    let pixels = &pixels[..frame.buffer_size()];
    let rgba = match frame.color_type {
        png::ColorType::Rgba => pixels.to_vec(),
        png::ColorType::Rgb => pixels.as_chunks::<3>().0.iter().flat_map(|&[r, g, b]| [r, g, b, 255]).collect(),
        png::ColorType::GrayscaleAlpha => pixels.as_chunks::<2>().0.iter().flat_map(|&[g, a]| [g, g, g, a]).collect(),
        png::ColorType::Grayscale => pixels.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return None,
    };
    Some((frame.width, frame.height, rgba))
}
