use std::{thread, time::Duration};

use spotlight_core::ClipboardContent;
use windows::{
    Win32::{
        Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND},
        Graphics::Gdi::{BI_RGB, BITMAPINFOHEADER},
        System::{
            DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData},
            Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
        },
        UI::Shell::DROPFILES,
    },
    core::w,
};

pub(crate) const CF_UNICODETEXT: u32 = 13;
pub(crate) const CF_DIB: u32 = 8;
pub(crate) const CF_HDROP: u32 = 15;

pub fn copy_text(ours: isize, text: &str) -> windows::core::Result<()> {
    put(ours, vec![(CF_UNICODETEXT, text_bytes(text))])
}

// An image goes on as a DIB, which every app reads, and as PNG, which keeps transparency
// for the apps that read it.
pub fn copy_content(ours: isize, content: &ClipboardContent) -> windows::core::Result<()> {
    let formats = match content {
        ClipboardContent::Text { text } => vec![(CF_UNICODETEXT, text_bytes(text))],
        ClipboardContent::Files { paths } => vec![(CF_HDROP, drop_files(paths))],
        ClipboardContent::Image { path } => {
            let png = std::fs::read(path)
                .map_err(|e| windows::core::Error::new(windows::core::HRESULT(-1), e.to_string()))?;
            let Some(dib) = dib_of_png(&png) else {
                return Err(windows::core::Error::new(windows::core::HRESULT(-1), format!("{path} is not a PNG")));
            };
            // SAFETY: plain Win32 call with a static string.
            let png_format = unsafe { RegisterClipboardFormatW(w!("PNG")) };
            vec![(CF_DIB, dib), (png_format, png)]
        }
    };
    put(ours, formats)
}

// Clipboard managers open the clipboard briefly after every copy, so a busy clipboard
// is retried. Windows may refuse contents if no window owns the clipboard.
fn put(ours: isize, formats: Vec<(u32, Vec<u8>)>) -> windows::core::Result<()> {
    // Prepared first, so a failure leaves the old contents alone.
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
        let _ = GlobalUnlock(block); // reports failure when the lock count reaches 0
        Ok(block)
    }
}

fn text_bytes(text: &str) -> Vec<u8> {
    text.encode_utf16().chain(std::iter::once(0)).flat_map(u16::to_le_bytes).collect()
}

// A DROPFILES header, then each path in UTF-16 ending in 0, then one more 0.
fn drop_files(paths: &[String]) -> Vec<u8> {
    let header = DROPFILES { pFiles: size_of::<DROPFILES>() as u32, fWide: true.into(), ..Default::default() };
    // SAFETY: DROPFILES is plain data, read as its bytes.
    let mut bytes =
        unsafe { std::slice::from_raw_parts((&raw const header).cast::<u8>(), size_of::<DROPFILES>()) }.to_vec();
    for path in paths {
        bytes.extend(path.encode_utf16().chain(std::iter::once(0)).flat_map(u16::to_le_bytes));
    }
    bytes.extend([0, 0]);
    bytes
}

// A bottom-up 32-bit DIB: the header, then rows of blue, green, red, alpha.
pub(crate) fn dib_of_png(png: &[u8]) -> Option<Vec<u8>> {
    let (width, height, rgba) = decode_png(png)?;
    let header = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: width as i32,
        biHeight: height as i32,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        biSizeImage: width * height * 4,
        ..Default::default()
    };
    // SAFETY: BITMAPINFOHEADER is plain data, read as its bytes.
    let mut dib =
        unsafe { std::slice::from_raw_parts((&raw const header).cast::<u8>(), size_of::<BITMAPINFOHEADER>()) }.to_vec();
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
    use windows::Win32::System::{DataExchange::GetClipboardData, Memory::GlobalSize};

    use super::*;

    fn clipboard_text() -> Option<String> {
        // SAFETY: the clipboard is open while its text block is read. The read stays
        // within the block's size from GlobalSize and stops at the first 0.
        unsafe {
            OpenClipboard(None).ok()?;
            let text = GetClipboardData(CF_UNICODETEXT).ok().and_then(|handle| {
                let block = HGLOBAL(handle.0);
                let start = GlobalLock(block) as *const u16;
                if start.is_null() {
                    return None;
                }
                let units = std::slice::from_raw_parts(start, GlobalSize(block) / size_of::<u16>());
                let text = String::from_utf16_lossy(units.split(|&u| u == 0).next().unwrap_or_default());
                let _ = GlobalUnlock(block);
                Some(text)
            });
            let _ = CloseClipboard();
            text
        }
    }

    #[test]
    #[ignore = "replaces what's on your clipboard; run with --ignored"]
    fn copied_text_can_be_pasted_back() {
        copy_text(0, "approx. 22.0462262185 lbs → ✓").unwrap();

        assert_eq!(clipboard_text().as_deref(), Some("approx. 22.0462262185 lbs → ✓"));
    }
}
