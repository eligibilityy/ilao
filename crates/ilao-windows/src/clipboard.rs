use std::{thread, time::Duration};

use ilao_core::ClipboardContent;
use windows::{
    Win32::{
        Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND},
        Graphics::Gdi::{BI_RGB, BITMAPINFOHEADER},
        System::{
            DataExchange::{
                CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
                RegisterClipboardFormatW, SetClipboardData,
            },
            Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock},
        },
        UI::Shell::DROPFILES,
    },
    core::{PCWSTR, w},
};

pub(crate) const CF_UNICODETEXT: u32 = 13;
pub(crate) const CF_DIB: u32 = 8;
pub(crate) const CF_HDROP: u32 = 15;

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

pub fn current_text() -> Option<String> {
    while_open(None, || if excluded() { None } else { text() }).flatten().filter(|text| !text.is_empty())
}

pub(crate) fn while_open<T>(window: Option<HWND>, read: impl FnOnce() -> T) -> Option<T> {
    let mut attempts_left = 5;
    // SAFETY: plain Win32 call; closed again below.
    while unsafe { OpenClipboard(window) }.is_err() {
        if attempts_left == 0 {
            return None;
        }
        attempts_left -= 1;
        thread::sleep(Duration::from_millis(20));
    }
    let result = read();
    // SAFETY: the clipboard is open.
    unsafe {
        let _ = CloseClipboard();
    }
    Some(result)
}

pub(crate) fn excluded() -> bool {
    // SAFETY: plain Win32 calls on the open clipboard, with static strings.
    unsafe {
        let marked = |name: PCWSTR| IsClipboardFormatAvailable(RegisterClipboardFormatW(name)).is_ok();
        if marked(w!("ExcludeClipboardContentFromMonitorProcessing")) || marked(w!("Clipboard Viewer Ignore")) {
            return true;
        }
        let history = RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory"));
        with_bytes(history, |bytes| bytes.get(..4) == Some(&[0, 0, 0, 0])).unwrap_or(false)
    }
}

pub(crate) fn with_bytes<T>(format: u32, read: impl FnOnce(&[u8]) -> T) -> Option<T> {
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

pub(crate) fn text() -> Option<String> {
    with_bytes(CF_UNICODETEXT, |bytes| {
        let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|&pair| u16::from_le_bytes(pair)).collect();
        String::from_utf16_lossy(units.split(|&u| u == 0).next().unwrap_or_default())
    })
}

fn put(ours: isize, formats: Vec<(u32, Vec<u8>)>) -> windows::core::Result<()> {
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
    let mut attempts_left = 5;
    loop {
        // SAFETY: plain Win32 call; a stale window handle just makes it fail. Closed
        // again below.
        match unsafe { OpenClipboard(Some(HWND(ours as *mut _))) } {
            Ok(()) => break,
            Err(_) if attempts_left > 0 => {
                attempts_left -= 1;
                thread::sleep(Duration::from_millis(10));
            }
            Err(e) => {
                free(&blocks);
                return Err(e);
            }
        }
    }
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
    unsafe {
        let _ = CloseClipboard();
    }
    result.and(if given == blocks.len() { Ok(()) } else { Err(windows::core::Error::from_thread()) })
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "replaces what's on your clipboard; run with --ignored"]
    fn copied_text_can_be_pasted_back() {
        copy_text(0, "approx. 22.0462262185 lbs → ✓").unwrap();

        assert_eq!(current_text().as_deref(), Some("approx. 22.0462262185 lbs → ✓"));
    }
}
