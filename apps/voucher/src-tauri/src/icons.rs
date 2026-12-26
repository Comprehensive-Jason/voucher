//! Program icons for Windows app lists (Sources, Distractions, and the app
//! picker): each program's own icon, read from its executable and handed to the
//! interface as a PNG data URL. For Store apps without an icon in the
//! .exe, the package manifest names the app's logo.
//!
//! A program is known only by its file name (`win:obsidian.exe`), so its
//! file is looked for among the programs running now, then for .exe files
//! in Windows' App Paths list, where installers register them. An installed web
//! app (`pwa:<id>`) takes the icon its Start Menu shortcut names. Every icon
//! found is also kept on disk, so a program keeps its icon after it closes.

use std::{
    collections::HashMap,
    fs,
    path::{Component, Path, PathBuf},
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
    if matches!(name.as_str(), "" | "." | "..") || name.contains(['/', '\\', ':', '\0']) {
        return None;
    }
    let (program, kept) = match name.strip_suffix(".exe") {
        Some(stem) => (
            path.filter(|p| p.is_file()).or_else(|| running_path(&name)).or_else(|| app_path(&name)),
            cache.map(|dir| dir.join(format!("{stem}.png"))),
        ),
        // Keep soffice.bin separate from both soffice.exe and soffice.bin.exe.
        None => (running_path(&name), cache.map(|dir| dir.join("owners").join(format!("{name}.png")))),
    };
    let png = program.and_then(|p| extract(&p).or_else(|| package_logo(&p)));
    kept_or_found(png, kept.as_deref())
}

/// A Store app's list icon. The manifest names a base PNG, but the package
/// often ships only versions for particular sizes and backgrounds.
fn package_logo(exe: &Path) -> Option<Vec<u8>> {
    let root = exe.parent()?.ancestors().take(8).find(|dir| dir.join("AppxManifest.xml").is_file())?;
    let manifest = fs::read_to_string(root.join("AppxManifest.xml")).ok()?;
    let relative = exe.strip_prefix(root).ok()?.to_str()?.replace('\\', "/").to_lowercase();
    let logo = manifest_logo(&manifest, &relative)?;
    if !logo.components().all(|part| matches!(part, Component::Normal(_))) {
        return None;
    }
    let stem = logo.file_stem()?.to_str()?.to_lowercase();
    let (_, path) = fs::read_dir(root.join(logo.parent()?)).ok()?
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_str()?.to_lowercase();
            // Qualifiers follow one dot, so `Logo.Badge.png` is another asset.
            let qualifiers = match name.strip_suffix(".png")?.strip_prefix(&stem)? {
                "" => "",
                rest => rest.strip_prefix('.')?,
            };
            if qualifiers.contains('.') || qualifiers.contains("contrast-") {
                return None;
            }
            let info = entry.metadata().ok()?;
            if !info.is_file() || info.len() > 1024 * 1024 {
                return None;
            }
            Some((logo_rank(qualifiers), entry.path()))
        })
        .min()?;
    fs::read(path).ok()
}

/// Extensions can name other executables. Only the opening tag names this app.
fn manifest_logo(manifest: &str, relative: &str) -> Option<PathBuf> {
    for app in manifest.split("<Application").skip(1).filter(|s| s.starts_with(char::is_whitespace)) {
        let Some((tag, body)) = app.split_once('>') else { continue };
        // A self-closing entry has no logo, and its body would be the next app's.
        if tag.trim_end().ends_with('/') {
            continue;
        }
        let Some(exe) = attribute(tag, "Executable") else { continue };
        if exe.replace('\\', "/").to_lowercase() != relative {
            continue;
        }
        // An entry without a logo may be followed by one that has it.
        if let Some(logo) = body.split_once("</Application>").and_then(|(inner, _)| attribute(inner, "Square44x44Logo")) {
            return Some(PathBuf::from(logo.replace('\\', "/")));
        }
    }
    None
}

/// A double-quoted manifest attribute, including spaces in a file name.
fn attribute(text: &str, name: &str) -> Option<String> {
    text.match_indices(name).find_map(|(start, _)| {
        if !text[..start].ends_with(char::is_whitespace) {
            return None;
        }
        let value = text[start + name.len()..].trim_start().strip_prefix('=')?.trim_start().strip_prefix('"')?;
        Some(value.split_once('"')?.0.replace("&amp;", "&"))
    })
}

/// Prefer icons drawn without an accent plate, then ones made for no
/// particular language or theme, then the smallest that won't need
/// enlarging, or the largest available if all are too small.
fn logo_rank(qualifiers: &str) -> (u8, usize, bool, u32) {
    let form = if qualifiers.contains("altform-unplated") {
        0
    } else if qualifiers.contains("altform-lightunplated") {
        1
    } else {
        2
    };
    let parts = || qualifiers.split('_').filter(|part| !part.is_empty());
    let other = parts().filter(|part| !["targetsize-", "scale-", "altform-"].iter().any(|kind| part.starts_with(kind))).count();
    let size = parts().find_map(|part| {
        if let Some(px) = part.strip_prefix("targetsize-") {
            return px.parse::<u32>().ok();
        }
        let scale = part.strip_prefix("scale-")?.parse::<u32>().ok()?;
        Some(44u32.checked_mul(scale)? / 100)
    }).unwrap_or(44);
    (form, other, size < SIZE, size.abs_diff(SIZE))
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
/// one, the icon kept there before. Either is shrunk to `SIZE` if larger.
fn kept_or_found(found: Option<Vec<u8>>, kept: Option<&Path>) -> Option<String> {
    let png = match (found.map(fitted), kept) {
        (Some(png), Some(kept)) => {
            let _ = std::fs::create_dir_all(kept.parent()?);
            let _ = std::fs::write(kept, &png);
            png
        }
        (Some(png), None) => png,
        // Kept by an older Voucher, it may still be full size.
        (None, kept) => fitted(std::fs::read(kept?).ok()?),
    };
    Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png)))
}

/// A PNG no larger than `SIZE` either way. Store apps ship logos of up to
/// 1 MB. One that already fits, or can't be read, comes back unchanged.
fn fitted(png: Vec<u8>) -> Vec<u8> {
    #[cfg(windows)]
    if let Some(small) = shrunk_png(&png) {
        return small;
    }
    png
}

/// The PNG shrunk to `SIZE`, or None if it already fits or can't be read.
#[cfg(windows)]
fn shrunk_png(png: &[u8]) -> Option<Vec<u8>> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png));
    decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().ok()?;
    if reader.info().width.max(reader.info().height) <= SIZE {
        return None;
    }
    let mut pixels = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut pixels).ok()?;
    pixels.truncate(frame.buffer_size());
    let rgba = match frame.color_type {
        png::ColorType::Rgba => pixels,
        png::ColorType::GrayscaleAlpha => pixels.as_chunks::<2>().0.iter().flat_map(|&[gray, alpha]| [gray, gray, gray, alpha]).collect(),
        _ => return None,
    };
    let (width, height, rgba) = shrink(frame.width, frame.height, &rgba);
    encode(width, height, &rgba)
}

/// RGBA pixels as a PNG.
#[cfg(windows)]
fn encode(width: u32, height: u32, rgba: &[u8]) -> Option<Vec<u8>> {
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().ok()?.write_image_data(rgba).ok()?;
    Some(png)
}

/// RGBA pixels shrunk so the longer side is `SIZE`, keeping the shape. Each
/// new pixel averages all the old ones it covers, so thin lines survive.
/// Colors count by their alpha, so see-through pixels don't darken an edge.
#[cfg(any(windows, test))]
fn shrink(width: u32, height: u32, rgba: &[u8]) -> (u32, u32, Vec<u8>) {
    let longer = width.max(height);
    let fit = |side: u32| ((side as f64 * SIZE as f64 / longer as f64).round() as u32).max(1);
    let (columns, rows) = (covered(width, fit(width)), covered(height, fit(height)));
    let mut small = Vec::with_capacity(columns.len() * rows.len() * 4);
    for row in &rows {
        for column in &columns {
            let (mut color, mut alpha, mut area) = ([0.0; 3], 0.0, 0.0);
            for &(y, tall) in row {
                for &(x, wide) in column {
                    let at = (y * width as usize + x) * 4;
                    let share = tall * wide;
                    let weight = share * rgba[at + 3] as f64;
                    for (sum, &value) in color.iter_mut().zip(&rgba[at..at + 3]) {
                        *sum += weight * value as f64;
                    }
                    alpha += weight;
                    area += share;
                }
            }
            small.extend(color.map(|sum| if alpha > 0.0 { (sum / alpha).round() as u8 } else { 0 }));
            small.push((alpha / area).round() as u8);
        }
    }
    (columns.len() as u32, rows.len() as u32, small)
}

/// For each of `to` new pixels along a side, the old ones it covers and how
/// much of each.
#[cfg(any(windows, test))]
fn covered(from: u32, to: u32) -> Vec<Vec<(usize, f64)>> {
    let step = from as f64 / to as f64;
    (0..to)
        .map(|i| {
            let (start, end) = (i as f64 * step, ((i + 1) as f64 * step).min(from as f64));
            (start as usize..end.ceil() as usize)
                .map(|old| (old, end.min(old as f64 + 1.0) - start.max(old as f64)))
                .collect()
        })
        .collect()
}

/// Running programs' paths by lowercased file name, shared across a list of icons.
static RUNNING: Mutex<Option<(Instant, HashMap<String, PathBuf>)>> = Mutex::new(None);

/// Full path of a running program by its lowercased file name.
pub fn running_path(name: &str) -> Option<PathBuf> {
    let mut running = RUNNING.lock().unwrap();
    // Reuse paths for 30 seconds, but check sooner on a miss because
    // the program may have just started.
    if running.as_ref().is_none_or(|(at, paths)| {
        let age = at.elapsed();
        age > Duration::from_secs(30) || (age > Duration::from_secs(2) && !paths.contains_key(name))
    }) {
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
    encode(width, height, &rgba)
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
    fn store_logo_belongs_to_the_application_that_names_the_program() {
        let dir = std::env::temp_dir().join(format!("voucher-package-{}", std::process::id()));
        let assets = dir.join("Assets");
        std::fs::create_dir_all(&assets).unwrap();
        std::fs::write(
            dir.join("AppxManifest.xml"),
            r#"<Package><Applications>
                <Application Id="Headless" Executable="Bin\Second.exe"/>
                <Application Id="First" Executable="First.exe">
                    <uap:VisualElements Square44x44Logo="Assets\First.png"/>
                    <Extensions><Extension Executable="Helper.exe"/></Extensions>
                </Application>
                <Application Id="Second" Executable="Bin\Second.exe">
                    <uap3:VisualElements Square44x44Logo="Assets\Second.png"/>
                </Application>
            </Applications></Package>"#,
        ).unwrap();
        std::fs::write(assets.join("First.png"), [1]).unwrap();
        std::fs::write(assets.join("Second.targetsize-64.png"), [2]).unwrap();
        std::fs::write(assets.join("SECOND.targetsize-64_altform-unplated.PNG"), [3]).unwrap();
        std::fs::write(assets.join("Second.targetsize-256_altform-unplated.png"), [4]).unwrap();
        std::fs::write(assets.join("First.targetsize-64_contrast-black.png"), [5]).unwrap();
        assert_eq!(package_logo(&dir.join("bin/second.exe")), Some(vec![3]));
        assert_eq!(package_logo(&dir.join("First.exe")), Some(vec![1]));
        assert_eq!(package_logo(&dir.join("Helper.exe")), None);
        assert_eq!(package_logo(&dir.join("Second.exe")), None);

        std::fs::write(assets.join("First.scale-200.png"), [6]).unwrap();
        std::fs::write(assets.join("First.targetsize-96.png"), [7]).unwrap();
        std::fs::write(assets.join("First.targetsize-64.png"), vec![0; 1024 * 1024 + 1]).unwrap();
        assert_eq!(package_logo(&dir.join("First.exe")), Some(vec![6]));
        std::fs::write(assets.join("First.targetsize-48_altform-lightunplated.png"), [8]).unwrap();
        std::fs::write(assets.join("First.targetsize-32_altform-lightunplated.png"), [9]).unwrap();
        assert_eq!(package_logo(&dir.join("First.exe")), Some(vec![8]));
        // Another asset named like the logo, and a version for one language, lose.
        std::fs::write(assets.join("First.Badge.targetsize-64_altform-unplated.png"), [10]).unwrap();
        std::fs::write(assets.join("First.lang-ar_targetsize-64_altform-unplated.png"), [11]).unwrap();
        std::fs::write(assets.join("First.targetsize-64_altform-unplated.png"), [12]).unwrap();
        assert_eq!(package_logo(&dir.join("First.exe")), Some(vec![12]));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_large_logo_shrinks_to_fit() {
        let clear = [0, 0, 0, 0];
        let red = [200, 40, 20, 255];
        // Twice as wide as tall, its left half see-through.
        let wide: Vec<u8> = (0..256 * 128).flat_map(|i| if i % 256 < 130 { clear } else { red }).collect();
        let (width, height, small) = shrink(256, 128, &wide);
        assert_eq!((width, height, small.len()), (64, 32, 64 * 32 * 4));
        let pixel = |x: usize| &small[x * 4..x * 4 + 4];
        assert_eq!(pixel(31), clear);
        assert_eq!(pixel(33), red);
        // Half covered: half as solid, and the same red rather than a darker one.
        assert_eq!(pixel(32), [200, 40, 20, 128]);

        // Sides that don't divide evenly, and one too thin to keep a whole pixel.
        let solid = |pixels: usize| red.repeat(pixels);
        assert_eq!(shrink(75, 100, &solid(7500)), (48, 64, solid(48 * 64)));
        assert_eq!(shrink(1000, 3, &solid(3000)), (64, 1, solid(64)));
    }

    #[cfg(windows)]
    #[test]
    fn a_kept_logo_is_sent_no_larger_than_lists_need() {
        let size = |png: &[u8]| {
            let reader = png::Decoder::new(std::io::Cursor::new(png)).read_info().unwrap();
            (reader.info().width, reader.info().height)
        };
        let large = encode(300, 150, &[9, 90, 200, 255].repeat(300 * 150)).unwrap();
        assert_eq!(size(&fitted(large)), (64, 32));
        let mut gray = Vec::new();
        let mut encoder = png::Encoder::new(&mut gray, 128, 128);
        encoder.set_color(png::ColorType::Grayscale);
        encoder.write_header().unwrap().write_image_data(&[7; 128 * 128]).unwrap();
        assert_eq!(size(&fitted(gray)), (64, 64));
        // One that fits, or isn't a picture, is left alone.
        let small = encode(64, 64, &[1; 64 * 64 * 4]).unwrap();
        assert_eq!(fitted(small.clone()), small);
        assert_eq!(fitted(vec![1, 2, 3]), [1, 2, 3]);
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
    fn a_window_owner_keeps_its_own_icon_apart_from_executables_with_similar_names() {
        let dir = std::env::temp_dir().join(format!("voucher-owner-icons-{}", std::process::id()));
        fs::create_dir_all(dir.join("owners")).unwrap();
        fs::write(dir.join("missing.png"), [1]).unwrap();
        fs::write(dir.join("missing.bin.png"), [2]).unwrap();
        fs::write(dir.join("owners/missing.bin.png"), [3]).unwrap();
        let cached = |pkg| icon(pkg, Some(&dir));
        assert_eq!(cached("win:Missing.bin").as_deref(), Some("data:image/png;base64,Aw=="));
        assert_eq!(cached("win:missing.exe").as_deref(), Some("data:image/png;base64,AQ=="));
        assert_eq!(cached("win:missing.bin.exe").as_deref(), Some("data:image/png;base64,Ag=="));
        assert_eq!(cached("win:../missing.bin"), None);
        assert_eq!(cached(r"win:..\missing.bin"), None);
        fs::remove_dir_all(dir).unwrap();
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
