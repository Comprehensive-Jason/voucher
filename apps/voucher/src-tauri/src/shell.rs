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
#[cfg(all(windows, test))]
pub use windows_shell::write_shortcut;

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
    /// its program set one. The value clears itself when dropped.
    pub fn model_id_of_window(window: isize) -> Option<String> {
        let _com = Com::enter(COINIT_MULTITHREADED);
        let store: IPropertyStore = unsafe { SHGetPropertyStoreForWindow(HWND(window as _)) }.ok()?;
        let id = unsafe { store.GetValue(&PKEY_AppUserModel_ID) }.ok()?.to_string();
        (!id.is_empty()).then_some(id)
    }

    /// Writes a shortcut to `target` with `args` and an icon file, as a
    /// browser writes one for a web app.
    #[cfg(test)]
    pub fn write_shortcut(path: &Path, target: &Path, args: &str, icon: &Path) -> windows::core::Result<()> {
        let _com = Com::enter(COINIT_MULTITHREADED);
        let link: IShellLinkW = unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }?;
        unsafe {
            link.SetPath(&HSTRING::from(target.as_os_str()))?;
            link.SetArguments(&HSTRING::from(args))?;
            link.SetIconLocation(&HSTRING::from(icon.as_os_str()), 0)?;
            link.cast::<IPersistFile>()?.Save(&HSTRING::from(path.as_os_str()), true)
        }
    }

    #[cfg(test)]
    mod tests {
        use windows::{
            Win32::{
                System::Com::StructuredStorage::PROPVARIANT,
                UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE, WS_OVERLAPPEDWINDOW},
            },
            core::w,
        };

        use super::*;

        const ID: &str = "ilhgkbbfojbpmbkpdlahhfmlnnmdgjgb";

        #[test]
        fn reads_back_a_web_app_shortcut() {
            let dir = std::env::temp_dir().join(format!("voucher-lnk-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let path = dir.join("Readwise Reader.lnk");
            let windows = PathBuf::from(std::env::var("WINDIR").unwrap());
            let (target, icon) = (windows.join(r"System32\cmd.exe"), windows.join("explorer.exe"));
            write_shortcut(&path, &target, &format!("--profile-directory=Default --app-id={ID}"), &icon).unwrap();

            let shortcut = read_shortcut(&path).expect("the shortcut reads back");
            assert!(shortcut.target.to_string_lossy().eq_ignore_ascii_case(&target.to_string_lossy()), "{shortcut:?}");
            assert_eq!(shortcut.icon.as_deref(), Some(icon.as_path()));
            let app = crate::webapps::from_shortcut(&path, &shortcut).expect("a web app");
            assert_eq!((app.member(), app.name.as_str()), (format!("pwa:{ID}"), "Readwise Reader"));
            std::fs::remove_dir_all(dir).unwrap();
        }

        #[test]
        fn reads_a_window_s_app_id_as_a_browser_sets_it() {
            let window = unsafe {
                CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("Voucher test"), WS_OVERLAPPEDWINDOW, 0, 0, 100, 100, None, None, None, None)
            }
            .unwrap();
            let model_id = format!("Brave._crx_{ID}");
            {
                let _com = Com::enter(COINIT_MULTITHREADED);
                let store: IPropertyStore = unsafe { SHGetPropertyStoreForWindow(window) }.unwrap();
                unsafe { store.SetValue(&PKEY_AppUserModel_ID, &PROPVARIANT::from(model_id.as_str())) }.unwrap();
            }
            assert_eq!(model_id_of_window(window.0 as isize).as_deref(), Some(model_id.as_str()));
            assert_eq!(crate::webapps::of_window(window.0 as isize).as_deref(), Some(ID));
            let _ = unsafe { DestroyWindow(window) };
        }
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
