//! Native Windows file and folder pickers, drawn by the system so Núcleo keeps
//! its small size and uses the normal Explorer dialog.

use std::ffi::c_void;
use std::path::PathBuf;

use webview2_com::take_pwstr;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_NOCHANGEDIR, FOS_PATHMUSTEXIST, FOS_PICKFOLDERS,
    FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH,
};
use windows::core::{HSTRING, PCWSTR};

fn init_com() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
}

fn parent_hwnd(parent: Option<isize>) -> Option<HWND> {
    parent.filter(|value| *value != 0).map(|value| HWND(value as *mut c_void))
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn show_dialog(
    parent: Option<isize>,
    title: &str,
    filter: Option<(&str, &str)>,
    folder: bool,
) -> Option<PathBuf> {
    init_com();
    unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let title_text = HSTRING::from(title);
        let _ = dialog.SetTitle(&title_text);
        let name_wide;
        let spec_wide;
        if let Some((name, spec)) = filter {
            name_wide = wide(name);
            spec_wide = wide(spec);
            let filters = [COMDLG_FILTERSPEC {
                pszName: PCWSTR(name_wide.as_ptr()),
                pszSpec: PCWSTR(spec_wide.as_ptr()),
            }];
            let _ = dialog.SetFileTypes(&filters);
        }
        let mut options = FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_NOCHANGEDIR;
        if folder {
            options |= FOS_PICKFOLDERS;
        } else {
            options |= FOS_FILEMUSTEXIST;
        }
        let _ = dialog.SetOptions(options);
        dialog.Show(parent_hwnd(parent)).ok()?;
        let item = dialog.GetResult().ok()?;
        let path = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        Some(PathBuf::from(take_pwstr(path)))
    }
}

pub fn pick_file(
    parent: Option<isize>,
    title: &str,
    filter_name: &str,
    filter_spec: &str,
) -> Option<PathBuf> {
    show_dialog(parent, title, Some((filter_name, filter_spec)), false)
}

pub fn pick_folder(parent: Option<isize>, title: &str) -> Option<PathBuf> {
    show_dialog(parent, title, None, true)
}
