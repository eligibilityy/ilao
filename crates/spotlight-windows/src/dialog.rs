use windows::Win32::{
    Foundation::{ERROR_CANCELLED, HWND},
    System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
    UI::Shell::{FOS_ALLOWMULTISELECT, FOS_FILEMUSTEXIST, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH},
};

use crate::apps::{take_string, with_com};

/// Asks for files in the Windows file dialog, owned by `owner` so it stays above it. Answers
/// the chosen paths, or none if the user cancelled.
pub fn choose_files(owner: isize, multiple: bool) -> Vec<String> {
    match with_com(|| unsafe { show(owner, multiple) }) {
        Ok(paths) => paths,
        Err(e) if e.code() == ERROR_CANCELLED.to_hresult() => vec![],
        Err(e) => {
            eprintln!("could not show the file dialog: {e}");
            vec![]
        }
    }
}

// SAFETY: called with COM initialised on this thread; every returned string is freed by
// `take_string`.
unsafe fn show(owner: isize, multiple: bool) -> windows::core::Result<Vec<String>> {
    unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        let mut options = dialog.GetOptions()? | FOS_FILEMUSTEXIST;
        if multiple {
            options |= FOS_ALLOWMULTISELECT;
        }
        dialog.SetOptions(options)?;
        dialog.Show(Some(HWND(owner as *mut _)))?;
        let items = dialog.GetResults()?;
        let mut paths = vec![];
        for i in 0..items.GetCount()? {
            if let Some(path) = take_string(items.GetItemAt(i)?.GetDisplayName(SIGDN_FILESYSPATH)?) {
                paths.push(path);
            }
        }
        Ok(paths)
    }
}
