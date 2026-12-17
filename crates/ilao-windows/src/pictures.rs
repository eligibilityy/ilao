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
    Storage::{FileAccessMode, Streams::FileRandomAccessStream},
    Win32::{
        Storage::FileSystem::{
            FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS, FILE_ATTRIBUTE_RECALL_ON_OPEN,
        },
        System::Com::CoTaskMemFree,
        UI::Shell::{FOLDERID_Screenshots, KF_FLAG_DONT_VERIFY, SHGetKnownFolderPath},
    },
    core::HSTRING,
};

pub fn screenshots_folder() -> Option<PathBuf> {
    // SAFETY: Windows allocates the path, which is copied before it's freed.
    unsafe {
        let path = SHGetKnownFolderPath(&FOLDERID_Screenshots, KF_FLAG_DONT_VERIFY, None).ok()?;
        let folder = path.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(path.0.cast()));
        folder
    }
}

pub fn text_in(picture: &Path) -> Result<String, NoText> {
    let about = std::fs::metadata(picture).map_err(|_| NoText::Unreadable)?;
    let elsewhere = FILE_ATTRIBUTE_OFFLINE | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS | FILE_ATTRIBUTE_RECALL_ON_OPEN;
    if about.file_attributes() & elsewhere.0 != 0 {
        return Err(NoText::NotOnThisPc);
    }
    let reader = OcrEngine::TryCreateFromUserProfileLanguages().map_err(|e| {
        log::warn!("Windows has no text recognition: {e}");
        NoText::NoReader
    })?;
    read(&reader, picture).map_err(|e| {
        log::warn!("could not read the text in {}: {e}", picture.display());
        NoText::Unreadable
    })
}

fn read(reader: &OcrEngine, picture: &Path) -> windows::core::Result<String> {
    let lines = reader.RecognizeAsync(&opened(picture)?)?.join()?.Lines()?;
    let lines: Vec<String> =
        lines.into_iter().map(|line| Ok(line.Text()?.to_string_lossy())).collect::<windows::core::Result<_>>()?;
    Ok(lines.join("\n"))
}

fn opened(picture: &Path) -> windows::core::Result<SoftwareBitmap> {
    let with_backslashes = HSTRING::from(std::path::absolute(picture)?.as_path());
    let file = FileRandomAccessStream::OpenAsync(&with_backslashes, FileAccessMode::Read)?.join()?;
    let decoder = BitmapDecoder::CreateAsync(&file)?.join()?;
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
    fn windows_says_where_screenshots_are_saved() {
        assert!(screenshots_folder().is_some_and(|folder| folder.is_absolute()));
    }
}
