//! Program icons for Windows app lists (Sources, Distractions, and the app
//! picker): each program's own icon, read from its .exe and handed to the
//! interface as a PNG data URL.
//!
//! A program is known only by its file name (`win:obsidian.exe`), so its
//! .exe is looked for among the programs running now, then in Windows' App
//! Paths list, where installers register their programs. An installed web
//! app (`pwa:<id>`) takes the icon its Start Menu shortcut names. Every icon
//! found is also kept on disk, so a program keeps its icon after it closes.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant},
};

use base64::Engine;

/// The icon size asked of Windows: lists show icons at 30 px, which is
/// about 38 px at 125% scaling, so 64 stays sharp.
const SIZE: u32 = 64;

/// An app's icon as a data URL. `pkg` is a `win:` member or a full path to
/// a program; `cache` is the folder that keeps icons already found.
pub fn icon(pkg: &str, cache: Option<&Path>) -> Option<String> {
    if let Some(id) = pkg.strip_prefix("pwa:") {
        return web_app_icon(id, cache);
    }
    let (name, path) = match pkg.strip_prefix("win:") {
        Some(name) => (name.to_lowercase(), None),
        None if pkg.contains('\\') => (pkg.rsplit('\\').next()?.to_lowercase(), Some(PathBuf::from(pkg))),
        None => return None,
    };
    if !name.ends_with(".exe") || name.contains(['/', '\\']) {
        return None;
    }
    let kept = cache.map(|dir| dir.join(format!("{}.png", name.trim_end_matches(".exe"))));
    let png = path
        .filter(|p| p.is_file())
        .or_else(|| running_path(&name))
        .or_else(|| app_path(&name))
        .and_then(|p| extract(&p));
    kept_or_found(png, kept.as_deref())
}

/// An installed web app's icon, from the file its shortcut names.
fn web_app_icon(id: &str, cache: Option<&Path>) -> Option<String> {
    if id.len() != 32 || !id.chars().all(|c| c.is_ascii_lowercase()) {
        return None;
    }
    let kept = cache.map(|dir| dir.join(format!("pwa-{id}.png")));
    let png = crate::webapps::find(id).and_then(|app| app.icon).filter(|p| p.is_file()).and_then(|p| extract(&p));
    kept_or_found(png, kept.as_deref())
}

/// A data URL of the icon `found`, which is also kept at `kept`; without
/// one, the icon kept there before.
fn kept_or_found(found: Option<Vec<u8>>, kept: Option<&Path>) -> Option<String> {
    let png = match (found, kept) {
        (Some(png), Some(kept)) => {
            let _ = std::fs::create_dir_all(kept.parent()?);
            let _ = std::fs::write(kept, &png);
            png
        }
        (Some(png), None) => png,
        (None, kept) => std::fs::read(kept?).ok()?,
    };
    Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png)))
}

/// Running programs' paths by lowercased file name, listed again at most
/// every 30 seconds, since a list asks for many icons at once.
static RUNNING: Mutex<Option<(Instant, HashMap<String, PathBuf>)>> = Mutex::new(None);

/// Full path of a running program by its lowercased file name.
pub fn running_path(name: &str) -> Option<PathBuf> {
    let mut running = RUNNING.lock().unwrap();
    if running.as_ref().is_none_or(|(at, _)| at.elapsed() > Duration::from_secs(30)) {
        let mut system = sysinfo::System::new();
        system.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        let paths = system
            .processes()
            .values()
            .filter_map(|p| {
                let path = p.exe()?;
                Some((path.file_name()?.to_str()?.to_lowercase(), path.to_path_buf()))
            })
            .collect();
        *running = Some((Instant::now(), paths));
    }
    running.as_ref()?.1.get(name).cloned()
}

/// Where an installer registered a program, under App Paths.
#[cfg(windows)]
fn app_path(name: &str) -> Option<PathBuf> {
    use windows::{
        Win32::{
            Foundation::ERROR_SUCCESS,
            System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW},
        },
        core::{HSTRING, PCWSTR},
    };
    let key = HSTRING::from(format!(r"Software\Microsoft\Windows\CurrentVersion\App Paths\{name}"));
    [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].into_iter().find_map(|root| {
        let mut buffer = [0u16; 1024];
        let mut bytes = (buffer.len() * 2) as u32;
        // RRF_RT_REG_SZ also takes REG_EXPAND_SZ values, expanded.
        let read = unsafe {
            RegGetValueW(root, &key, PCWSTR::null(), RRF_RT_REG_SZ, None, Some(buffer.as_mut_ptr().cast()), Some(&mut bytes))
        };
        if read != ERROR_SUCCESS {
            return None;
        }
        let text = String::from_utf16_lossy(&buffer[..(bytes as usize / 2).saturating_sub(1)]);
        Some(PathBuf::from(text.trim().trim_matches('"'))).filter(|p| p.is_file())
    })
}

#[cfg(not(windows))]
fn app_path(_name: &str) -> Option<PathBuf> {
    None
}

/// A program's first icon, as PNG bytes. None when the program has no
/// icon of its own, so the list shows its lettered tile instead of
/// Windows' blank program icon.
#[cfg(windows)]
fn extract(path: &Path) -> Option<Vec<u8>> {
    use windows::{
        Win32::{
            Foundation::S_OK,
            UI::{
                Shell::SHDefExtractIconW,
                WindowsAndMessaging::{DestroyIcon, HICON},
            },
        },
        core::HSTRING,
    };
    let mut icon = HICON::default();
    let found = unsafe { SHDefExtractIconW(&HSTRING::from(path.as_os_str()), 0, 0, Some(&mut icon), None, SIZE) };
    if found != S_OK || icon.is_invalid() {
        return None;
    }
    let pixels = pixels(icon);
    let _ = unsafe { DestroyIcon(icon) };
    let (width, height, rgba) = pixels?;
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().ok()?.write_image_data(&rgba).ok()?;
    Some(png)
}

#[cfg(not(windows))]
fn extract(_path: &Path) -> Option<Vec<u8>> {
    None
}

/// An icon's width, height, and RGBA pixels, top row first.
#[cfg(windows)]
fn pixels(icon: windows::Win32::UI::WindowsAndMessaging::HICON) -> Option<(u32, u32, Vec<u8>)> {
    use windows::Win32::{
        Graphics::Gdi::{
            BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits, GetObjectW, HBITMAP,
            ReleaseDC,
        },
        UI::WindowsAndMessaging::{GetIconInfo, ICONINFO},
    };
    let mut info = ICONINFO::default();
    unsafe { GetIconInfo(icon, &mut info) }.ok()?;
    let dc = unsafe { GetDC(None) };
    // Reads a bitmap as 32-bit BGRA, top row first.
    let read = |bitmap: HBITMAP| -> Option<(u32, u32, Vec<u8>)> {
        let mut size = BITMAP::default();
        let got = unsafe { GetObjectW(bitmap.into(), size_of::<BITMAP>() as i32, Some((&mut size as *mut BITMAP).cast())) };
        let (width, height) = (u32::try_from(size.bmWidth).ok()?, u32::try_from(size.bmHeight).ok()?);
        if got == 0 || width == 0 || height == 0 || width > 256 || height > 256 {
            return None;
        }
        let mut header = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width as i32,
                biHeight: -(height as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = vec![0u8; (width * height * 4) as usize];
        let lines = unsafe { GetDIBits(dc, bitmap, 0, height, Some(bits.as_mut_ptr().cast()), &mut header, DIB_RGB_COLORS) };
        (lines == height as i32).then_some((width, height, bits))
    };
    // A black-and-white icon has no colour bitmap; it gets the lettered tile.
    let color = (!info.hbmColor.is_invalid()).then(|| read(info.hbmColor)).flatten();
    let mask = color.as_ref().and_then(|_| read(info.hbmMask));
    unsafe {
        ReleaseDC(None, dc);
        let _ = DeleteObject(info.hbmColor.into());
        let _ = DeleteObject(info.hbmMask.into());
    }
    let (width, height, mut bits) = color?;
    // Old icons leave alpha empty and mark transparency in the mask instead,
    // where black is drawn and white is see-through.
    if bits.as_chunks::<4>().0.iter().all(|p| p[3] == 0) {
        let mask = mask.filter(|m| m.0 == width && m.1 == height)?.2;
        for (pixel, mask) in bits.as_chunks_mut::<4>().0.iter_mut().zip(mask.as_chunks::<4>().0) {
            pixel[3] = if mask[0] == 0 { 255 } else { 0 };
        }
    }
    for pixel in bits.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Some((width, height, bits))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_programs_have_icons() {
        assert_eq!(icon("com.discord", None), None);
        assert_eq!(icon("site:youtube.com", None), None);
        assert_eq!(icon("win:notes.txt", None), None);
        assert_eq!(icon("win:..\\evil.exe", None), None);
        assert_eq!(icon("pwa:..\\evil", None), None);
    }

    #[test]
    fn a_kept_icon_serves_a_closed_program() {
        let dir = std::env::temp_dir().join(format!("voucher-icons-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("nowhere-to-be-found.png"), [1, 2, 3]).unwrap();
        assert_eq!(icon("win:Nowhere-To-Be-Found.exe", Some(&dir)).as_deref(), Some("data:image/png;base64,AQID"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_kept_icon_serves_a_web_app_whose_shortcut_is_gone() {
        let dir = std::env::temp_dir().join(format!("voucher-pwa-icons-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let id = "ilhgkbbfojbpmbkpdlahhfmlnnmdgjgb";
        std::fs::write(dir.join(format!("pwa-{id}.png")), [1, 2, 3]).unwrap();
        assert_eq!(icon(&format!("pwa:{id}"), Some(&dir)).as_deref(), Some("data:image/png;base64,AQID"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn finds_a_running_program() {
        let me = std::env::current_exe().unwrap();
        let name = me.file_name().unwrap().to_str().unwrap().to_lowercase();
        assert!(running_path(&name).is_some());
    }

    /// Reads Explorer's icon: a sharp, partly see-through 64 px picture.
    #[cfg(windows)]
    #[test]
    fn reads_a_real_program_icon() {
        let explorer = PathBuf::from(std::env::var("WINDIR").unwrap()).join("explorer.exe");
        let png = extract(&explorer).expect("Explorer has an icon");
        let mut reader = png::Decoder::new(std::io::Cursor::new(png)).read_info().unwrap();
        let mut rgba = vec![0; reader.output_buffer_size().unwrap()];
        let frame = reader.next_frame(&mut rgba).unwrap();
        assert_eq!((frame.width, frame.height), (SIZE, SIZE));
        let alpha: Vec<u8> = rgba[..frame.buffer_size()].as_chunks::<4>().0.iter().map(|p| p[3]).collect();
        assert!(alpha.contains(&0) && alpha.contains(&255));
    }
}
