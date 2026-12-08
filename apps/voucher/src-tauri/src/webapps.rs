//! Installed web apps (PWAs) on Windows: sites that Brave, Chrome, or Edge
//! installed as apps, such as Readwise Reader. Each runs inside its
//! browser's own process, so the process list only sees the browser.
//! Voucher tells them apart by the app id Chromium gives each one
//! (ADR 0021): its Start Menu shortcut starts the browser with
//! `--app-id=<id>`, and each of its windows is grouped on the taskbar under
//! an AppUserModelID holding `_crx_<id>`. A web app is the member `pwa:<id>`.

use std::{
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant},
};

use crate::shell::{self, Shortcut};

/// An installed web app, as its Start Menu shortcut describes it.
#[derive(Debug, Clone, PartialEq)]
pub struct WebApp {
    pub id: String,
    /// The shortcut's name, which is the app's.
    pub name: String,
    pub shortcut: PathBuf,
    /// The browser that runs it, and the arguments that open it.
    pub target: PathBuf,
    pub args: String,
    pub icon: Option<PathBuf>,
}

impl WebApp {
    pub fn member(&self) -> String {
        format!("pwa:{}", self.id)
    }

    /// The browser it runs in, by name ("Brave"), for the app picker.
    pub fn browser(&self) -> String {
        let file = self.target.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
        match file.as_str() {
            "brave" | "brave_proxy" => "Brave",
            "chrome" | "chrome_proxy" => "Chrome",
            "msedge" | "msedge_proxy" => "Edge",
            "vivaldi" | "vivaldi_proxy" => "Vivaldi",
            _ => "a browser",
        }
        .into()
    }
}

/// The Chromium app id right after `marker` in `text`: 32 letters, a to p.
fn app_id_after(text: &str, marker: &str) -> Option<String> {
    let start = text.find(marker)? + marker.len();
    let id: String = text[start..].chars().take(32).collect();
    (id.len() == 32 && id.chars().all(|c| ('a'..='p').contains(&c))).then_some(id)
}

/// The app a shortcut's arguments open (`--app-id=<id>`), if any.
pub fn app_id_in_args(args: &str) -> Option<String> {
    app_id_after(args, "--app-id=")
}

/// The app a window's AppUserModelID names (`Brave._crx_<id>`, with the
/// browser profile after it when it isn't the first), if any.
pub fn app_id_in_model_id(model_id: &str) -> Option<String> {
    app_id_after(model_id, "_crx_")
}

/// A shortcut as a web app, when it opens one.
pub fn from_shortcut(path: &Path, shortcut: Shortcut) -> Option<WebApp> {
    Some(WebApp {
        id: app_id_in_args(&shortcut.args)?,
        name: path.file_stem()?.to_str()?.to_string(),
        shortcut: path.to_path_buf(),
        target: shortcut.target,
        args: shortcut.args,
        icon: shortcut.icon,
    })
}

/// The web app whose window this is, by its id.
pub fn of_window(window: isize) -> Option<String> {
    app_id_in_model_id(&shell::model_id_of_window(window)?)
}

/// Every installed web app, found again at most every 30 seconds.
pub fn installed() -> Vec<WebApp> {
    static FOUND: Mutex<Option<(Instant, Vec<WebApp>)>> = Mutex::new(None);
    let mut found = FOUND.lock().unwrap();
    if found.as_ref().is_none_or(|(at, _)| at.elapsed() > Duration::from_secs(30)) {
        let mut apps: Vec<WebApp> = Vec::new();
        for folder in start_menus() {
            for path in shortcuts_in(&folder, 3) {
                if let Some(app) = shell::read_shortcut(&path).and_then(|s| from_shortcut(&path, s)) {
                    if !apps.iter().any(|a| a.id == app.id) {
                        apps.push(app);
                    }
                }
            }
        }
        *found = Some((Instant::now(), apps));
    }
    found.as_ref().map(|(_, apps)| apps.clone()).unwrap_or_default()
}

/// An installed web app by its id.
pub fn find(id: &str) -> Option<WebApp> {
    installed().into_iter().find(|a| a.id == id)
}

/// The Start Menu's program folders: the user's, where browsers put web
/// apps, then everyone's.
pub fn start_menus() -> Vec<PathBuf> {
    let mut folders = Vec::new();
    if let Some(roaming) = std::env::var_os("APPDATA") {
        folders.push(PathBuf::from(roaming).join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    if let Some(shared) = std::env::var_os("ProgramData") {
        folders.push(PathBuf::from(shared).join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    folders
}

/// The .lnk files in `folder` and its subfolders, `depth` levels down.
fn shortcuts_in(folder: &Path, depth: u32) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let Ok(entries) = std::fs::read_dir(folder) else { return found };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if depth > 0 {
                found.extend(shortcuts_in(&path, depth - 1));
            }
        } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) {
            found.push(path);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "ilhgkbbfojbpmbkpdlahhfmlnnmdgjgb";

    #[test]
    fn a_shortcut_names_its_app_after_app_id() {
        assert_eq!(app_id_in_args(&format!("--profile-directory=Default --app-id={ID}")).as_deref(), Some(ID));
        assert_eq!(app_id_in_args(&format!("--app-id={ID} --app-launch-source=4")).as_deref(), Some(ID));
        // A plain browser shortcut, or an id that isn't one.
        assert_eq!(app_id_in_args("--profile-directory=Default"), None);
        assert_eq!(app_id_in_args("--app-id=short"), None);
        assert_eq!(app_id_in_args("--app-id=ILHGKBBFOJBPMBKPDLAHHFMLNNMDGJGB"), None);
        assert_eq!(app_id_in_args("--app-id=zzzzkbbfojbpmbkpdlahhfmlnnmdgjgb"), None);
    }

    #[test]
    fn a_window_names_its_app_in_its_model_id() {
        assert_eq!(app_id_in_model_id(&format!("Brave._crx_{ID}")).as_deref(), Some(ID));
        assert_eq!(app_id_in_model_id(&format!("Chrome._crx_{ID}.Profile_1")).as_deref(), Some(ID));
        assert_eq!(app_id_in_model_id(&format!("MSEdge._crx_{ID}.UDD")).as_deref(), Some(ID));
        // The browser's own windows.
        assert_eq!(app_id_in_model_id("Brave.UDD"), None);
        assert_eq!(app_id_in_model_id("Chrome"), None);
    }

    #[test]
    fn a_web_app_shortcut_becomes_a_member_named_after_the_shortcut() {
        let path = PathBuf::from(r"C:\Users\me\AppData\Roaming\Microsoft\Windows\Start Menu\Programs\Brave Apps\Readwise Reader.lnk");
        let shortcut = Shortcut {
            target: PathBuf::from(r"C:\Program Files\BraveSoftware\Brave-Browser\Application\brave_proxy.exe"),
            args: format!("--profile-directory=Default --app-id={ID}"),
            icon: None,
        };
        let app = from_shortcut(&path, shortcut.clone()).unwrap();
        assert_eq!(app.member(), format!("pwa:{ID}"));
        assert_eq!(app.name, "Readwise Reader");
        assert_eq!(app.browser(), "Brave");
        // A program's shortcut isn't a web app.
        assert_eq!(from_shortcut(&path, Shortcut { args: String::new(), ..shortcut }), None);
    }

    #[test]
    fn shortcuts_are_found_in_subfolders() {
        let dir = std::env::temp_dir().join(format!("voucher-start-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Brave Apps")).unwrap();
        std::fs::write(dir.join("Brave Apps").join("Readwise Reader.lnk"), []).unwrap();
        std::fs::write(dir.join("notes.txt"), []).unwrap();
        let found = shortcuts_in(&dir, 3);
        assert_eq!(found, vec![dir.join("Brave Apps").join("Readwise Reader.lnk")]);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
