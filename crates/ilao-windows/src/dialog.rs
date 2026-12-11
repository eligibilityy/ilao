use windows::Win32::{
    Foundation::{ERROR_CANCELLED, HWND},
    System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
    UI::Shell::{
        FOS_ALLOWMULTISELECT, FOS_FILEMUSTEXIST, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH,
    },
};

use crate::apps::{take_string, with_com};

pub fn choose_files(owner: isize, multiple: bool, folders: bool) -> Vec<String> {
    match with_com(|| unsafe { show(owner, multiple, folders) }) {
        Ok(paths) => paths,
        Err(e) if e.code() == ERROR_CANCELLED.to_hresult() => vec![],
        Err(e) => {
            log::warn!("could not show the file dialog: {e}");
            vec![]
        }
    }
}

// SAFETY: called with COM initialised on this thread; every returned string is freed by
// `take_string`.
unsafe fn show(owner: isize, multiple: bool, folders: bool) -> windows::core::Result<Vec<String>> {
    unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
        let mut options = dialog.GetOptions()? | FOS_FILEMUSTEXIST;
        if multiple {
            options |= FOS_ALLOWMULTISELECT;
        }
        if folders {
            options |= FOS_PICKFOLDERS;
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
