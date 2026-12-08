//! Small pieces of the Windows shell: reading a shortcut (.lnk), the
//! open-file dialog for picking a program, and the app id Windows groups a
//! window under on the taskbar. Elsewhere each answers None.

use std::path::PathBuf;

/// What a shortcut starts.
#[derive(Debug, Clone, PartialEq)]
pub struct Shortcut {
    pub target: PathBuf,
    pub args: String,
    /// The file its icon comes from, when it names one.
    pub icon: Option<PathBuf>,
}

#[cfg(windows)]
pub use windows_shell::{model_id_of_window, pick_program, read_shortcut};

#[cfg(not(windows))]
pub fn read_shortcut(_path: &std::path::Path) -> Option<Shortcut> {
    None
}

#[cfg(not(windows))]
pub fn pick_program(_owner: Option<isize>, _start: Option<&std::path::Path>) -> Option<PathBuf> {
    None
}

#[cfg(not(windows))]
pub fn model_id_of_window(_window: isize) -> Option<String> {
    None
}

/// The text in a wide-character buffer, up to its first NUL.
#[cfg_attr(not(windows), allow(dead_code))]
fn text(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}

#[cfg(windows)]
mod windows_shell {
    use std::path::{Path, PathBuf};

    use windows::{
        Win32::{
            Foundation::HWND,
            Storage::EnhancedStorage::PKEY_AppUserModel_ID,
            System::Com::{
                CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
                CoTaskMemFree, CoUninitialize, IPersistFile, STGM_READ,
                StructuredStorage::{PropVariantClear, PropVariantToStringAlloc},
            },
            UI::Shell::{
                Common::COMDLG_FILTERSPEC, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_NODEREFERENCELINKS, FileOpenDialog,
                IFileOpenDialog, IShellItem, IShellLinkW, PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow},
                SHCreateItemFromParsingName, SIGDN_FILESYSPATH, ShellLink,
            },
        },
        core::{HSTRING, Interface, w},
    };

    use super::{Shortcut, text};

    /// COM for the length of a call, on whatever thread makes it. A thread
    /// already in another apartment keeps it, and COM still works there.
    struct Com(bool);

    impl Com {
        fn enter(apartment: windows::Win32::System::Com::COINIT) -> Com {
            Com(unsafe { CoInitializeEx(None, apartment) }.is_ok())
        }
    }

    impl Drop for Com {
        fn drop(&mut self) {
            if self.0 {
                unsafe { CoUninitialize() };
            }
        }
    }

    pub fn read_shortcut(path: &Path) -> Option<Shortcut> {
        let _com = Com::enter(COINIT_MULTITHREADED);
        let link: IShellLinkW = unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }.ok()?;
        unsafe { link.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(path.as_os_str()), STGM_READ) }.ok()?;
        let mut buffer = [0u16; 1024];
        unsafe { link.GetPath(&mut buffer, std::ptr::null_mut(), 0) }.ok()?;
        let target = PathBuf::from(text(&buffer));
        let mut args = [0u16; 2048];
        let _ = unsafe { link.GetArguments(&mut args) };
        let mut icon = [0u16; 1024];
        let mut index = 0;
        let _ = unsafe { link.GetIconLocation(&mut icon, &mut index) };
        let icon = Some(PathBuf::from(text(&icon))).filter(|p| !p.as_os_str().is_empty());
        Some(Shortcut { target, args: text(&args), icon })
    }

    /// Windows' open-file dialog for a program or a shortcut to one, over
    /// `owner`, opening in `start`. Shortcuts come back as themselves, not
    /// what they point to, so a web app's shortcut keeps its app id. Runs
    /// on a thread of its own, as the dialog needs a single-threaded
    /// apartment.
    pub fn pick_program(owner: Option<isize>, start: Option<&Path>) -> Option<PathBuf> {
        let start = start.map(Path::to_path_buf);
        std::thread::spawn(move || {
            let _com = Com::enter(COINIT_APARTMENTTHREADED);
            let dialog: IFileOpenDialog = unsafe { CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER) }.ok()?;
            let types = [
                COMDLG_FILTERSPEC { pszName: w!("Programs and shortcuts"), pszSpec: w!("*.exe;*.lnk") },
                COMDLG_FILTERSPEC { pszName: w!("All files"), pszSpec: w!("*.*") },
            ];
            unsafe {
                dialog.SetFileTypes(&types).ok()?;
                dialog.SetOptions(dialog.GetOptions().ok()? | FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM | FOS_NODEREFERENCELINKS).ok()?;
                dialog.SetTitle(w!("Add a program")).ok()?;
                if let Some(start) = &start {
                    if let Ok(folder) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(start.as_os_str()), None) {
                        let _ = dialog.SetDefaultFolder(&folder);
                    }
                }
                // Cancelling is an error here, and so is a closed owner.
                dialog.Show(owner.map(|w| HWND(w as _))).ok()?;
                let chosen = dialog.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
                let path = chosen.to_string().ok();
                CoTaskMemFree(Some(chosen.0 as _));
                path.map(PathBuf::from)
            }
        })
        .join()
        .ok()
        .flatten()
    }

    /// The app id Windows groups a window under (its AppUserModelID), when
    /// its program set one.
    pub fn model_id_of_window(window: isize) -> Option<String> {
        let _com = Com::enter(COINIT_MULTITHREADED);
        let store: IPropertyStore = unsafe { SHGetPropertyStoreForWindow(HWND(window as _)) }.ok()?;
        let mut value = unsafe { store.GetValue(&PKEY_AppUserModel_ID) }.ok()?;
        let found = unsafe { PropVariantToStringAlloc(&value) };
        let _ = unsafe { PropVariantClear(&mut value) };
        let found = found.ok()?;
        let id = unsafe { found.to_string() }.ok();
        unsafe { CoTaskMemFree(Some(found.0 as _)) };
        id.filter(|id| !id.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::text;

    #[test]
    fn text_stops_at_the_first_nul() {
        let buffer: Vec<u16> = "brave.exe\0junk".encode_utf16().collect();
        assert_eq!(text(&buffer), "brave.exe");
        assert_eq!(text(&[]), "");
    }
}
