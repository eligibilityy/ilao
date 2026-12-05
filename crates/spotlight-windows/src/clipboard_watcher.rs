use std::{cell::RefCell, thread, time::Duration};

use spotlight_core::Copied;
use windows::{
    Win32::{
        Foundation::{HGLOBAL, HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Gdi::{BI_BITFIELDS, BI_RGB, BITMAPINFOHEADER},
        System::{
            DataExchange::{
                AddClipboardFormatListener, CloseClipboard, GetClipboardData, IsClipboardFormatAvailable,
                OpenClipboard, RegisterClipboardFormatW,
            },
            LibraryLoader::GetModuleHandleW,
            Memory::{GlobalLock, GlobalSize, GlobalUnlock},
        },
        UI::{
            Shell::{DragQueryFileW, HDROP},
            WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, HWND_MESSAGE, MSG, RegisterClassW,
                WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLIPBOARDUPDATE, WNDCLASSW,
            },
        },
    },
    core::{PCWSTR, w},
};

use crate::clipboard::{CF_DIB, CF_HDROP, CF_UNICODETEXT};

type OnCopy = Box<dyn Fn(Copied)>;

thread_local! {
    static ON_COPY: RefCell<Option<OnCopy>> = const { RefCell::new(None) };
}

// `on_copy` runs on the watcher's own thread.
pub fn watch(on_copy: impl Fn(Copied) + Send + 'static) {
    thread::Builder::new()
        .name("clipboard watcher".into())
        .spawn(move || {
            ON_COPY.with(|slot| *slot.borrow_mut() = Some(Box::new(on_copy)));
            if let Err(e) = listen() {
                eprintln!("could not watch the clipboard: {e}");
            }
        })
        .expect("the clipboard watcher thread starts");
}

fn listen() -> windows::core::Result<()> {
    // SAFETY: a message-only window owned by this thread, whose messages it pumps until
    // the app exits.
    unsafe {
        let instance = GetModuleHandleW(None)?.into();
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: w!("SpotlightClipboardWatcher"),
            ..Default::default()
        };
        RegisterClassW(&class);
        let window = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("SpotlightClipboardWatcher"),
            PCWSTR::null(),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            Some(instance),
            None,
        )?;
        AddClipboardFormatListener(window)?;
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            DispatchMessageW(&message);
        }
    }
    Ok(())
}

unsafe extern "system" fn window_proc(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if message == WM_CLIPBOARDUPDATE {
        if let Some(copied) = read(window) {
            ON_COPY.with(|slot| {
                if let Some(on_copy) = slot.borrow().as_ref() {
                    on_copy(copied);
                }
            });
        }
        return LRESULT(0);
    }
    // SAFETY: the default handling for every other message.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

fn read(window: HWND) -> Option<Copied> {
    // The app that just copied may still hold the clipboard for a moment.
    let mut attempts_left = 5;
    // SAFETY: plain Win32 call; closed again below.
    while unsafe { OpenClipboard(Some(window)) }.is_err() {
        if attempts_left == 0 {
            return None;
        }
        attempts_left -= 1;
        thread::sleep(Duration::from_millis(20));
    }
    let copied = if excluded() { None } else { files().or_else(text).or_else(image) };
    // SAFETY: the clipboard is open.
    unsafe {
        let _ = CloseClipboard();
    }
    copied
}

// The formats password managers and other apps set to keep content out of clipboard
// history (Windows' own included).
fn excluded() -> bool {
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

fn with_bytes<T>(format: u32, read: impl FnOnce(&[u8]) -> T) -> Option<T> {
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

fn files() -> Option<Copied> {
    // SAFETY: the clipboard is open; the drop handle stays valid until it closes.
    unsafe {
        let drop = HDROP(GetClipboardData(CF_HDROP).ok()?.0);
        let count = DragQueryFileW(drop, u32::MAX, None);
        let paths: Vec<String> = (0..count)
            .filter_map(|i| {
                let mut buffer = vec![0u16; DragQueryFileW(drop, i, None) as usize + 1];
                let length = DragQueryFileW(drop, i, Some(&mut buffer)) as usize;
                (length > 0).then(|| String::from_utf16_lossy(&buffer[..length]))
            })
            .collect();
        (!paths.is_empty()).then_some(Copied::Files { paths })
    }
}

fn text() -> Option<Copied> {
    let text = with_bytes(CF_UNICODETEXT, |bytes| {
        let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|&pair| u16::from_le_bytes(pair)).collect();
        String::from_utf16_lossy(units.split(|&u| u == 0).next().unwrap_or_default())
    })?;
    (!text.trim().is_empty()).then_some(Copied::Text { text })
}

fn image() -> Option<Copied> {
    with_bytes(CF_DIB, png_of_dib).flatten()
}

// Reads 24- and 32-bit DIBs, which is what screenshots and apps copying images give.
fn png_of_dib(dib: &[u8]) -> Option<Copied> {
    let header_size = size_of::<BITMAPINFOHEADER>();
    if dib.len() < header_size {
        return None;
    }
    // SAFETY: the bytes hold at least a header, read unaligned.
    let header: BITMAPINFOHEADER = unsafe { std::ptr::read_unaligned(dib.as_ptr().cast()) };
    let (width, height) = (header.biWidth, header.biHeight);
    let bits = usize::from(header.biBitCount);
    let compression = header.biCompression;
    if width <= 0
        || height == 0
        || !matches!(bits, 24 | 32)
        || !(compression == BI_RGB.0 || compression == BI_BITFIELDS.0)
    {
        return None;
    }
    // The masks sit right after the 40-byte header, whether they follow it or belong to a
    // larger header. Only the usual BGRA order is read; others are rare enough to skip.
    if compression == BI_BITFIELDS.0 {
        let masks = dib.get(header_size..header_size + 12)?;
        if bits != 32 || masks != [0, 0, 0xFF, 0, 0, 0xFF, 0, 0, 0xFF, 0, 0, 0] {
            return None;
        }
    }
    let masks = if compression == BI_BITFIELDS.0 && header.biSize as usize == header_size { 12 } else { 0 };
    let offset = header.biSize as usize + masks + header.biClrUsed as usize * 4;
    let (width, rows) = (width as usize, height.unsigned_abs() as usize);
    // Checked, as a panic here would abort the app from inside the window procedure.
    let stride = width.checked_mul(bits)?.div_ceil(32) * 4;
    let pixels = dib.get(offset..offset.checked_add(stride.checked_mul(rows)?)?)?;
    let mut rgba = Vec::with_capacity(width * rows * 4);
    for row in 0..rows {
        // A positive height means the rows run bottom-up.
        let source = if height > 0 { rows - 1 - row } else { row };
        let line = &pixels[source * stride..source * stride + width * bits / 8];
        for p in line.chunks_exact(bits / 8) {
            rgba.extend([p[2], p[1], p[0], if bits == 32 { p[3] } else { 255 }]);
        }
    }
    // Many apps leave alpha at 0 in 32-bit DIBs, meaning opaque.
    if bits == 32 && rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 0) {
        rgba.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p[3] = 255);
    }
    let mut png = vec![];
    let mut encoder = png::Encoder::new(&mut png, width as u32, rows as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().ok()?.write_image_data(&rgba).ok()?;
    Some(Copied::Image { png, width: width as u32, height: rows as u32 })
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    #[test]
    #[ignore = "replaces what's on your clipboard; run with --ignored"]
    fn reports_copied_text() {
        let (seen, copies) = mpsc::channel();
        watch(move |copied| {
            let _ = seen.send(copied);
        });
        thread::sleep(Duration::from_millis(200));

        crate::clipboard::copy_text(0, "watched ✓").unwrap();

        let copied = copies.recv_timeout(Duration::from_secs(2)).expect("the watcher saw the copy");
        assert_eq!(copied, Copied::Text { text: "watched ✓".into() });
    }

    #[test]
    fn an_image_put_on_the_clipboard_reads_back_the_same() {
        let original = png_of_dib(&dib(32, &[10, 20, 30, 128, 40, 50, 60, 255])).unwrap();
        let Copied::Image { png, .. } = &original else { panic!("an image") };

        let dib = crate::clipboard::dib_of_png(png).expect("a DIB");

        assert_eq!(png_of_dib(&dib), Some(original));
    }

    fn dib(bits: u16, pixels: &[u8]) -> Vec<u8> {
        let header = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: 2,
            biHeight: 1,
            biPlanes: 1,
            biBitCount: bits,
            biCompression: BI_RGB.0,
            ..Default::default()
        };
        let mut dib = crate::clipboard::bytes_of(&header);
        dib.extend(pixels);
        dib
    }

    #[test]
    fn a_dib_claiming_more_pixels_than_it_holds_is_skipped() {
        let mut huge = dib(32, &[0; 8]);
        huge[4..8].copy_from_slice(&i32::MAX.to_le_bytes());
        huge[8..12].copy_from_slice(&i32::MIN.to_le_bytes());

        assert_eq!(png_of_dib(&huge), None);
    }

    #[test]
    fn reads_bitfields_in_the_usual_order_and_skips_others() {
        let with_masks = |masks: [u32; 3]| {
            let mut dib = dib(32, &[]);
            dib[16..20].copy_from_slice(&BI_BITFIELDS.0.to_le_bytes());
            dib.extend(masks.iter().flat_map(|m| m.to_le_bytes()));
            dib.extend([10, 20, 30, 255, 40, 50, 60, 255]);
            dib
        };

        assert!(png_of_dib(&with_masks([0xFF_0000, 0xFF00, 0xFF])).is_some());
        assert_eq!(png_of_dib(&with_masks([0xFF, 0xFF00, 0xFF_0000])), None);
    }

    #[test]
    fn reads_a_bottom_up_24_bit_dib() {
        let dib = dib(24, &[0, 0, 255, 255, 0, 0, 0, 0]);

        let Some(Copied::Image { png, width, height }) = png_of_dib(&dib) else { panic!("a PNG") };

        assert_eq!((width, height), (2, 1));
        let mut reader = png::Decoder::new(std::io::Cursor::new(png)).read_info().unwrap();
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        reader.next_frame(&mut pixels).unwrap();
        assert_eq!(pixels, [255, 0, 0, 255, 0, 0, 255, 255]);
    }
}
