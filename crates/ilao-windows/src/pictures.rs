use std::{
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
};

use ilao_plugin_host::NoText;
use windows::{
    Graphics::Imaging::{
        BitmapAlphaMode, BitmapDecoder, BitmapInterpolationMode, BitmapPixelFormat, BitmapTransform,
        ColorManagementMode, ExifOrientationMode, SoftwareBitmap,
    },
    Media::Ocr::OcrEngine,
    Storage::{
        FileAccessMode,
        Streams::{FileRandomAccessStream, IRandomAccessStream},
    },
    Win32::{
        Storage::FileSystem::{
            FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_RECALL_ON_OPEN,
        },
        UI::Shell::{FOLDERID_Screenshots, KF_FLAG_DONT_VERIFY, SHGetKnownFolderPath},
    },
    core::HSTRING,
};

use crate::apps::take_string;

pub fn screenshots_folder() -> Option<PathBuf> {
    // SAFETY: the returned string is freed by `take_string`.
    let path = unsafe { take_string(SHGetKnownFolderPath(&FOLDERID_Screenshots, KF_FLAG_DONT_VERIFY, None).ok()?) };
    path.map(PathBuf::from)
}

pub fn text_in(picture: &Path) -> Result<String, NoText> {
    let about = std::fs::metadata(picture).map_err(|_| NoText::NotNow)?;
    let elsewhere = FILE_ATTRIBUTE_OFFLINE | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS | FILE_ATTRIBUTE_RECALL_ON_OPEN;
    if about.file_attributes() & elsewhere.0 != 0 {
        return Err(NoText::NotNow);
    }
    let reader = OcrEngine::TryCreateFromUserProfileLanguages().map_err(|e| {
        log::warn!("Windows has no text recognition: {e}");
        NoText::NoReader
    })?;
    let logged = |because: NoText| {
        move |e: windows::core::Error| {
            log::warn!("could not read the text in {}: {e}", picture.display());
            because
        }
    };
    let file = opened(picture).map_err(logged(NoText::NotNow))?;
    let picture = decoded(&file).map_err(logged(NoText::Unreadable))?;
    recognized(&reader, &picture).map_err(logged(NoText::NotNow))
}

fn opened(picture: &Path) -> windows::core::Result<IRandomAccessStream> {
    let with_backslashes = HSTRING::from(std::path::absolute(picture)?.as_path());
    FileRandomAccessStream::OpenAsync(&with_backslashes, FileAccessMode::Read)?.join()
}

fn recognized(reader: &OcrEngine, picture: &SoftwareBitmap) -> windows::core::Result<String> {
    let lines = reader.RecognizeAsync(picture)?.join()?.Lines()?;
    let lines: Vec<String> =
        lines.into_iter().map(|line| Ok(line.Text()?.to_string_lossy())).collect::<windows::core::Result<_>>()?;
    Ok(lines.join("\n"))
}

fn decoded(file: &IRandomAccessStream) -> windows::core::Result<SoftwareBitmap> {
    let decoder = BitmapDecoder::CreateAsync(file)?.join()?;
    let (width, height) = (decoder.PixelWidth()?, decoder.PixelHeight()?);
    let shrink = (f64::from(OcrEngine::MaxImageDimension()?) / f64::from(width.max(height))).min(1.0);
    let shrunk = |side: u32| ((f64::from(side) * shrink) as u32).max(1);
    let size = BitmapTransform::new()?;
    size.SetScaledWidth(shrunk(width))?;
    size.SetScaledHeight(shrunk(height))?;
    size.SetInterpolationMode(BitmapInterpolationMode::Fant)?;
    decoder
        .GetSoftwareBitmapTransformedAsync(
            BitmapPixelFormat::Bgra8,
            BitmapAlphaMode::Premultiplied,
            &size,
            ExifOrientationMode::RespectExifOrientation,
            ColorManagementMode::DoNotColorManage,
        )?
        .join()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_is_not_a_picture_is_unreadable() {
        let path = std::env::temp_dir().join(format!("ilao-not-a-picture-{}.png", std::process::id()));
        std::fs::write(&path, "just text").unwrap();

        let read = text_in(&path);

        let _ = std::fs::remove_file(&path);
        assert!(matches!(read, Err(NoText::Unreadable | NoText::NoReader)), "{read:?}");
    }

    #[test]
    fn the_words_in_a_picture_are_read() {
        let path = std::env::temp_dir().join(format!("ilao-made-picture-{}.bmp", std::process::id()));
        std::fs::write(&path, crate::color_picker::bmp_of("Boarding pass for Friday")).unwrap();

        let read = text_in(&path);

        let _ = std::fs::remove_file(&path);
        assert!(
            matches!(&read, Ok(text) if text == "Boarding pass for Friday") || read == Err(NoText::NoReader),
            "{read:?}"
        );
    }

    #[test]
    fn a_picture_another_app_holds_is_left_for_later() {
        use std::os::windows::fs::OpenOptionsExt;
        let path = std::env::temp_dir().join(format!("ilao-held-picture-{}.bmp", std::process::id()));
        std::fs::write(&path, crate::color_picker::bmp_of("Held")).unwrap();
        let held = std::fs::File::options().read(true).share_mode(0).open(&path).unwrap();

        let read = text_in(&path);

        drop(held);
        let _ = std::fs::remove_file(&path);
        assert!(matches!(read, Err(NoText::NotNow | NoText::NoReader)), "{read:?}");
    }

    #[test]
    fn windows_says_where_screenshots_are_saved() {
        assert!(screenshots_folder().is_some_and(|folder| folder.is_absolute()));
    }
}
