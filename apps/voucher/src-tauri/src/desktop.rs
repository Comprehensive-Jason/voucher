//! The Windows side of the app. Blocking itself is the voucher-guard
//! service's job; this part is what the user sees and what only a user
//! session can do:
//! - the tray icon and its pop-up,
//! - the "Steam is paused" window, opened when the guard closes a program
//!   or a browser shows a blocked site,
//! - closing blocked installed web apps, which run inside the browser's
//!   process where the guard can't tell them apart (`webapps`),
//! - Focused time, measured from the program in front and a browser's
//!   address bar (`sites`), reported to the Ledger with the focus stretches
//!   in it (`stretches`),
//! - the `device` commands the interface also asks of the phone.

use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
    sync::{LazyLock, Mutex},
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use tauri::{
    AppHandle, Manager,
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

use crate::{apps, covers, obsidian, relock::{Open, Relock}, screens, shell, sites, stretches, webapps};

const GUARD: &str = "http://127.0.0.1:8790";

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(3)))
        .build()
        .into()
}

/// One for the guard, asked every second, so each ask reuses the last one's connection.
static TO_GUARD: LazyLock<ureq::Agent> = LazyLock::new(agent);

fn get_text(url: &str) -> Option<String> {
    TO_GUARD.get(url).call().ok()?.body_mut().read_to_string().ok()
}

/// What the guard reports at `GET /state`, or null if it isn't running.
pub fn guard_state() -> Option<Value> {
    serde_json::from_str(&get_text(&format!("{GUARD}/state"))?).ok()
}

/// Asks the guard to read the Ledger now, so a tear opens things in about a
/// second rather than at its next pass, up to five seconds away. A guard
/// from before `POST /pass` answers 404 and keeps its own pace.
fn hurry_guard() -> bool {
    TO_GUARD.post(format!("{GUARD}/pass")).send_empty().is_ok()
}

/// Waits, up to `limit`, until the guard says Distractions are allowed: by
/// then it has stopped closing programs and cleared the browsers' blocklist.
fn wait_until_allowed(limit: Duration) -> bool {
    let began = Instant::now();
    loop {
        if guard_state().is_some_and(|g| g["decision"]["allowed"] == true) {
            return true;
        }
        if began.elapsed() >= limit {
            return false;
        }
        thread::sleep(Duration::from_millis(250));
    }
}

/// Points the guard at the Ledger by running `voucher-guard connect` through
/// Windows' administrator prompt, then waits until the guard reports it. The
/// guard's folder is open only to administrators, so a standard account
/// can't change the guard's Ledger on its own. Elsewhere there is no service
/// to connect; a guard run in a console is connected with the same command.
#[cfg(windows)]
pub fn connect_guard(app: &AppHandle, url: &str, key: &str, code: Option<&str>) -> Result<(), String> {
    use windows::{
        Win32::{
            Foundation::{CloseHandle, ERROR_CANCELLED, HWND},
            System::{
                Com::{COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize},
                Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject},
            },
            UI::{
                Shell::{SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW},
                WindowsAndMessaging::SW_HIDE,
            },
        },
        core::{HSTRING, PCWSTR, w},
    };
    // One prompt at a time, however often Connect is pressed.
    static CONNECTING: Mutex<()> = Mutex::new(());
    let Ok(_one) = CONNECTING.try_lock() else {
        return Err("Voucher is already waiting for an administrator.".into());
    };
    let guard = std::env::current_exe()
        .map_err(|e| e.to_string())?
        .with_file_name("voucher-guard.exe");
    let file = HSTRING::from(guard.as_path());
    let params = HSTRING::from(
        ["connect", url, key, code.unwrap_or("")]
            .map(quote_argument)
            .join(" "),
    );
    // The prompt opens in front of Voucher's window rather than behind it.
    let owner = app
        .get_webview_window("main")
        .and_then(|w| w.hwnd().ok())
        .map(|h| HWND(h.0 as _))
        .unwrap_or_default();
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        hwnd: owner,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(params.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    // ShellExecuteEx wants COM on the calling thread, as on any background thread.
    let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }.is_ok();
    let started = unsafe { ShellExecuteExW(&mut info) };
    if com {
        unsafe { CoUninitialize() };
    }
    started.map_err(|e| {
        if e.code() == ERROR_CANCELLED.to_hresult() {
            "An administrator didn't approve connecting the guard.".to_string()
        } else {
            format!("The guard couldn't be connected ({e}).")
        }
    })?;
    if info.hProcess.is_invalid() {
        return Err("The guard couldn't be connected.".into());
    }
    let mut exit = 1;
    unsafe {
        WaitForSingleObject(info.hProcess, INFINITE);
        let _ = GetExitCodeProcess(info.hProcess, &mut exit);
        let _ = CloseHandle(info.hProcess);
    }
    if exit != 0 {
        return Err("The guard didn't take the connection.".into());
    }
    // The guard reads its connection on its next pass, every five seconds.
    // Not running, it will read it when it starts. Reconnecting a guard that
    // was already connected but out of touch, wait until it has reached the
    // Ledger again (the new one, when it was on another), or the page
    // reloads still offering Connect.
    // 12 s: an unreachable old address costs a pass its 4 s timeout on top
    // of the 5 s between passes.
    let deadline = std::time::Instant::now() + Duration::from_secs(12);
    while std::time::Instant::now() < deadline {
        match guard_state() {
            Some(g)
                if g["connected"] == true
                    && !on_another_ledger(&g, key)
                    && !out_of_touch(g["ledger_seen"].as_i64(), jiff::Timestamp::now().as_second()) =>
            {
                break
            }
            Some(_) => thread::sleep(Duration::from_millis(500)),
            None => break,
        }
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn connect_guard(_app: &AppHandle, _url: &str, _key: &str, _code: Option<&str>) -> Result<(), String> {
    Ok(())
}

/// One argument as Windows splits a command line: quoted, with backslashes
/// before a quote doubled and the quote escaped.
#[cfg(windows)]
fn quote_argument(argument: &str) -> String {
    let mut quoted = String::from('"');
    let mut backslashes = 0;
    for c in argument.chars() {
        match c {
            '\\' => backslashes += 1,
            '"' => {
                quoted.push_str(&"\\".repeat(backslashes * 2 + 1));
                backslashes = 0;
            }
            _ => {
                quoted.push_str(&"\\".repeat(backslashes));
                backslashes = 0;
            }
        }
        if c != '\\' {
            quoted.push(c);
        }
    }
    quoted.push_str(&"\\".repeat(backslashes * 2));
    quoted.push('"');
    quoted
}

fn install_update() -> Result<Value, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(600)))
        .http_status_as_error(false)
        .build()
        .into();
    let mut reply = agent
        .post(format!("{GUARD}/update"))
        .send_empty()
        .map_err(|_| "The guard isn't running, so it can't install the update.".to_string())?;
    let body = reply.body_mut().read_to_string().unwrap_or_default();
    match reply.status().as_u16() {
        200 => Ok(Value::Null),
        _ => Err(serde_json::from_str::<String>(&body)
            .map(|reason| format!("The update didn't install: {reason}."))
            .unwrap_or_else(|_| "The update didn't install.".into())),
    }
}

/// Has the guard look for a newer release now rather than at its hourly
/// check: `{ current, update }`, where `update` is the newer version or null.
fn check_update() -> Result<Value, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(45)))
        .http_status_as_error(false)
        .build()
        .into();
    let mut reply = agent
        .post(format!("{GUARD}/check"))
        .send_empty()
        .map_err(|_| "The guard isn't running, so it can't look for an update.".to_string())?;
    let body = reply.body_mut().read_to_string().unwrap_or_default();
    match reply.status().as_u16() {
        200 => serde_json::from_str(&body).map_err(|_| "The guard's answer couldn't be read.".to_string()),
        // A guard from before `POST /check`: what its hourly check found.
        404 => Ok(json!({ "current": null, "update": guard_state().map(|g| g["update"].clone()).unwrap_or(Value::Null) })),
        _ => Err(serde_json::from_str::<String>(&body)
            .map(|reason| format!("Couldn't look for an update: {reason}."))
            .unwrap_or_else(|_| "Couldn't look for an update.".into())),
    }
}

/// A GET or POST to the Ledger, with its access code when it has one.
fn ledger_request(c: &crate::connection::Connection, method: &str, path: &str, body: Option<Value>) -> Option<Value> {
    let url = format!("{}{path}", c.url);
    let auth = c.code.as_ref().map(|code| format!("Bearer {code}"));
    let reply = if method == "GET" {
        let mut r = agent().get(&url);
        if let Some(a) = &auth { r = r.header("Authorization", a); }
        r.call()
    } else {
        let mut r = agent().post(&url).header("Content-Type", "application/json");
        if let Some(a) = &auth { r = r.header("Authorization", a); }
        r.send(body.unwrap_or(Value::Null).to_string())
    };
    let text = reply.ok()?.body_mut().read_to_string().ok()?;
    serde_json::from_str(&text).ok()
}

/// Everything the app keeps on Windows is in one folder per user,
/// `%LOCALAPPDATA%\Voucher` (`appDirectoriesOverride`): the Ledger
/// connection, site times, and the window's WebView2 data. Version 0.1.0
/// split it between two folders named after the app's identifier, in Local
/// and Roaming; this moves what they hold into the new one, before the
/// window opens. Anything already in the new folder wins.
#[cfg(windows)]
pub fn move_old_data() {
    use std::{fs, path::PathBuf};
    const OLD: &str = "io.github.comprehensivejason.voucher";
    let (Some(local), Some(roaming)) = (std::env::var_os("LOCALAPPDATA"), std::env::var_os("APPDATA")) else {
        return;
    };
    let new = PathBuf::from(&local).join("Voucher");
    for old in [PathBuf::from(&local).join(OLD), PathBuf::from(&roaming).join(OLD)] {
        let Ok(entries) = fs::read_dir(&old) else { continue };
        let _ = fs::create_dir_all(&new);
        for entry in entries.flatten() {
            let target = new.join(entry.file_name());
            if !target.exists() {
                let _ = fs::rename(entry.path(), target);
            }
        }
        // Only once empty, so nothing that failed to move is lost; the
        // uninstaller removes any leftover.
        let _ = fs::remove_dir(&old);
    }
}

pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    screens::start(app.clone());
    // Started at login with --tray: stay in the tray until asked.
    if !std::env::args().any(|a| a == "--tray") {
        screens::show_main(None);
    }
    TrayIconBuilder::with_id("voucher")
        .icon(app.default_window_icon().cloned().expect("the app has an icon"))
        .tooltip("Voucher")
        .on_tray_icon_event(|_tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, rect, .. } = event {
                screens::toggle_tray(rect.position.to_physical::<f64>(1.0));
            }
        })
        .build(app)?;
    thread::spawn(watch_blocks);
    covers::start(app.path().app_data_dir().ok().map(|dir| dir.join("muted.json")));
    // The saved tally first, so the first report doesn't send an empty Day.
    sites::start(app.path().app_data_dir().ok().map(|dir| dir.join("sites.json")));
    let handle = app.clone();
    thread::spawn(move || report_focus_forever(handle));
    crate::hotkey::start(app.clone());
    Ok(())
}

/// The program or site most recently blocked, for the blocked window.
static LAST_BLOCK: Mutex<Option<Value>> = Mutex::new(None);

/// Watches for blocks to explain: programs the guard closed, and browser
/// windows showing a blocked site's "blocked by your organization" page.
/// Also reloads tabs still on a blocked site when an Unlock ends (`relock`),
/// closes Obsidian web viewers on one (`obsidian`), and says which to cover
/// in other programs (`covers`).
fn watch_blocks() {
    let mut seen_close: i64 = 0;
    let mut seen_site: Option<String> = None;
    // The guard's last answer, read again only when it changes.
    let (mut last, mut state) = (String::new(), Value::Null);
    let (mut blocked, mut allowed): (Vec<String>, Vec<String>) = Default::default();
    let (mut tabs, mut relock) = (sites::Tabs::new(), Relock::default());
    let (mut viewers, mut seen_viewer) = (obsidian::WebViewers::new(), None);
    loop {
        thread::sleep(Duration::from_secs(1));
        let Some(text) = get_text(&format!("{GUARD}/state")) else { continue };
        if text != last {
            let Ok(changed) = serde_json::from_str(&text) else { continue };
            (last, state) = (text, changed);
            let domains = |field: &str| -> Vec<String> {
                state["decision"][field].as_array().into_iter().flatten().filter_map(|s| sites::domain(s.as_str()?)).collect()
            };
            (blocked, allowed) = (domains("sites"), domains("allowed_sites"));
        }
        let decision = &state["decision"];
        covers::set(decision["allowed"].as_bool() == Some(false), &blocked, &allowed);
        if let Some(closed) = state["last_closed"].as_object() {
            let at = closed.get("at").and_then(Value::as_i64).unwrap_or(0);
            if at > seen_close {
                let first = seen_close == 0 && at < jiff::Timestamp::now().as_second() - 10;
                seen_close = at;
                // Don't replay an old close when Voucher itself starts.
                if !first {
                    let label = closed.get("label").and_then(Value::as_str).unwrap_or("This program");
                    let path = closed.get("path").and_then(Value::as_str).unwrap_or("");
                    *LAST_BLOCK.lock().unwrap() = Some(json!({ "label": label, "path": path }));
                    screens::show_blocked(format!("label={}&path={}", encode(label), encode(path)));
                }
            }
        }
        if decision["allowed"].as_bool() == Some(false) {
            // First, since a tab beside Voucher's own window counts too.
            if let Some(tabs) = &mut tabs {
                let open = tabs.showing().into_iter().filter_map(|(window, shown)| {
                    let site = sites::blocking(&shown.host, &blocked, &allowed)?;
                    // Already on the browser's blocked page.
                    let shut = window_title(window).is_some_and(|title| site_in_title(&title, &blocked, &allowed).is_some());
                    (!shut).then_some(Open { window, site, typing: shown.typing })
                });
                for window in relock.due(Instant::now(), open.collect()) {
                    reload_window(window);
                }
            }
            // Obsidian reads no browser policy, so nothing else blocks these.
            // Closing one can take a few passes: explain it once.
            let viewer = viewers.close(|host| sites::blocking(host, &blocked, &allowed));
            if let Some(site) = viewer.as_ref().filter(|_| viewer != seen_viewer) {
                explain_site(site);
            }
            seen_viewer = viewer;
            // Voucher's own window in front (the blocked window itself) says
            // nothing about the browser: keep what was seen, or closing that
            // window, or tearing in it while the guard catches up, would find
            // the blocked page again and reopen it.
            if voucher_in_front() {
                continue;
            }
            if let Some((window, id)) = blocked_web_app_in_front(decision) {
                close_window(window);
                let label = webapps::find(&id).map(|a| a.name).unwrap_or_else(|| "This web app".into());
                let member = format!("pwa:{id}");
                *LAST_BLOCK.lock().unwrap() = Some(json!({ "label": label, "path": member }));
                screens::show_blocked(format!("label={}&path={}", encode(&label), encode(&member)));
                continue;
            }
            // Only a browser's title: a note or file named "youtube.com" isn't the site.
            let browser = foreground_window().filter(|&window| sites::program_of_window(window).is_some_and(|p| sites::BROWSERS.contains(&p.as_str())));
            let site = browser.and_then(window_title).and_then(|title| site_in_title(&title, &blocked, &allowed));
            if site.is_some() && site != seen_site {
                let s = site.clone().unwrap();
                *LAST_BLOCK.lock().unwrap() = Some(json!({ "label": s, "site": true, "window": browser }));
                screens::show_blocked(format!("label={}&site=1", encode(&s)));
            }
            seen_site = site;
        } else {
            // Unlocked: a tab still on the site is blocked again when it ends.
            seen_site = None;
            seen_viewer = None;
            relock.allowed();
        }
    }
}

/// Shows the blocked window about a site that no browser tab waits on.
pub fn explain_site(site: &str) {
    *LAST_BLOCK.lock().unwrap() = Some(json!({ "label": site, "path": "" }));
    screens::show_blocked(format!("label={}", encode(site)));
}

/// The blocked site a browser's window title shows, if any. On a blocked
/// page the tab's title is the host alone: "www.youtube.com - Google
/// Chrome", or "m.youtube.com and 2 more pages - Personal - Microsoft Edge".
/// The tab's part must be a bare host, so a page about the site ("youtube.com
/// and online privacy") or another program showing an address
/// ("support@youtube.com - Notepad") isn't one. The last part is always the
/// browser's own name (Yandex Browser's is "Yandex"). Only Edge puts a part
/// between them, its profile, so any other middle part is the page's own
/// (a search: "youtube.com - Google-Suche - Google Chrome"), and Edge's
/// isn't a profile when it names a search engine ("Buscar con Google"). An
/// Edge profile whose own name holds " - " can't be told from a page's part,
/// so its tabs are missed: the browser still blocks them, without Voucher's
/// window to explain; so are those of a profile named like a search engine
/// ("Google Workspace"). An Allowed site inside a blocked one
/// (music.youtube.com) isn't blocked.
fn site_in_title(title: &str, sites: &[String], allowed: &[String]) -> Option<String> {
    const SEARCH: [&str; 13] = ["search", "suche", "recherche", "google", "bing", "ecosia", "duckduckgo", "startpage", "yahoo", "kagi", "qwant", "yandex", "baidu"];
    let title = title.replace(" \u{2014} ", " - ");
    let parts: Vec<&str> = title.split(" - ").collect();
    let mut tab = *parts.first()?;
    // Edge: "m.youtube.com and 2 more pages".
    if let Some((head, tail)) = tab.split_once(" and ") {
        let mut words = tail.split(' ');
        let counted = words.next().is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
        if counted && words.next() == Some("more") && words.next().is_some_and(|w| w == "page" || w == "pages") && words.next().is_none() {
            tab = head;
        }
    }
    if tab.is_empty() || !tab.chars().all(|c| c.is_alphanumeric() || c == '.' || c == '-') {
        return None;
    }
    if parts.len() > 2 {
        let edge = parts[parts.len() - 1].replace('\u{200b}', "").to_lowercase().contains("microsoft edge");
        let middle = parts[1].to_lowercase();
        if parts.len() > 3 || !edge || SEARCH.iter().any(|engine| middle.contains(engine)) {
            return None;
        }
    }
    let host = sites::host_of(tab)?;
    sites::blocking(&host, sites, allowed)
}

fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// The title of the window in front: a browser on a blocked site shows the
/// site's domain as its title ("youtube.com - Google Chrome").
fn foreground_title() -> Option<String> {
    window_title(foreground_window()?)
}

#[cfg(windows)]
fn window_title(window: isize) -> Option<String> {
    use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::GetWindowTextW};
    let mut buffer = [0u16; 512];
    let len = unsafe { GetWindowTextW(HWND(window as _), &mut buffer) };
    (len > 0).then(|| String::from_utf16_lossy(&buffer[..len as usize]))
}

#[cfg(not(windows))]
fn window_title(_window: isize) -> Option<String> {
    None
}

/// The window in front, as a number, to tell one browser window from another.
#[cfg(windows)]
pub fn foreground_window() -> Option<isize> {
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    let window = unsafe { GetForegroundWindow() }.0 as isize;
    (window != 0).then_some(window)
}

#[cfg(not(windows))]
pub fn foreground_window() -> Option<isize> {
    None
}

/// Whether one of Voucher's own windows is in front. Asked of Windows, not
/// of the window: once WebView2 holds the keyboard, Tauri's `is_focused`
/// says false for a window that is in front.
#[cfg(windows)]
fn voucher_in_front() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid)) };
    pid == std::process::id()
}

#[cfg(not(windows))]
fn voucher_in_front() -> bool {
    false
}

/// Whether the window in front is a browser showing the site last blocked,
/// by the same reading of its title that opened the blocked window.
fn blocked_tab_in_front() -> bool {
    let last = LAST_BLOCK.lock().unwrap().clone();
    let Some(site) = last.as_ref().filter(|b| b["site"] == true).and_then(|b| b["label"].as_str()) else {
        return false;
    };
    // The same browser window it was blocked in, still on the site: another
    // window whose title names the site is left alone, and so is a window
    // that isn't a browser's ("youtube.com - Notepad").
    let window = last.as_ref().and_then(|b| b["window"].as_i64());
    window.is_some()
        && foreground_window().map(|w| w as i64) == window
        && window.and_then(|w| sites::program_of_window(w as isize)).is_some_and(|p| sites::BROWSERS.contains(&p.as_str()))
        && foreground_title().is_some_and(|title| site_in_title(&title, &[site.to_string()], &[]).is_some())
}

/// After a tear over a blocked site: reloads its tab until the site shows,
/// so nobody has to. The guard clears the blocklist first; the browser then
/// takes a few seconds more to read it again, and nothing says when, so the
/// tab is reloaded each second while it still shows the blocked page, for
/// up to 20 seconds. Moving to another tab or window stops it. Firefox reads
/// its policy only as it starts, so its tabs are left alone.
fn reload_blocked_tab() {
    const LIMIT: Duration = Duration::from_secs(20);
    let began = Instant::now();
    if !wait_until_allowed(LIMIT) {
        return;
    }
    while began.elapsed() < LIMIT {
        thread::sleep(Duration::from_secs(1));
        let firefox = foreground_window().and_then(sites::program_of_window).is_some_and(|p| p == "firefox.exe");
        if firefox || !blocked_tab_in_front() {
            return;
        }
        reload_front_tab();
    }
}

/// The window in front and its web app's id, when it is an installed web
/// app the guard's `decision` blocks.
fn blocked_web_app_in_front(decision: &Value) -> Option<(isize, String)> {
    let blocked = decision["web_apps"].as_array().filter(|a| !a.is_empty())?;
    let window = foreground_window()?;
    let id = webapps::of_window(window)?;
    blocked.iter().any(|b| b.as_str() == Some(&id)).then_some((window, id))
}

/// Asks a window to close, as its own close button would.
#[cfg(windows)]
fn close_window(window: isize) {
    use windows::Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE},
    };
    let _ = unsafe { PostMessageW(Some(HWND(window as _)), WM_CLOSE, WPARAM(0), LPARAM(0)) };
}

#[cfg(not(windows))]
fn close_window(_window: isize) {}

/// Reloads a browser window's front tab by sending the window the Refresh
/// command some keyboards have a key for. Unlike F5, it works behind other
/// windows, and it doesn't touch the keyboard.
#[cfg(windows)]
fn reload_window(window: isize) {
    use windows::Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        UI::WindowsAndMessaging::{PostMessageW, WM_APPCOMMAND},
    };
    const APPCOMMAND_BROWSER_REFRESH: isize = 3;
    let command = LPARAM(APPCOMMAND_BROWSER_REFRESH << 16);
    let _ = unsafe { PostMessageW(Some(HWND(window as _)), WM_APPCOMMAND, WPARAM(window as _), command) };
}

#[cfg(not(windows))]
fn reload_window(_window: isize) {}

/// Presses keys together in the window in front, as the user would: each
/// down in order, then each up in reverse.
#[cfg(windows)]
fn press(keys: &[windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY]) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY,
    };
    let key = |vk: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
    };
    let inputs: Vec<INPUT> = keys
        .iter()
        .map(|&vk| key(vk, KEYBD_EVENT_FLAGS(0)))
        .chain(keys.iter().rev().map(|&vk| key(vk, KEYEVENTF_KEYUP)))
        .collect();
    unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
}

/// Closes the browser tab in front (Ctrl+W), for "Close this tab".
#[cfg(windows)]
fn close_front_tab() {
    use windows::Win32::UI::Input::KeyboardAndMouse::{VIRTUAL_KEY, VK_CONTROL};
    press(&[VK_CONTROL, VIRTUAL_KEY(b'W' as u16)]);
}

#[cfg(not(windows))]
fn close_front_tab() {}

/// Reloads the browser tab in front (F5).
#[cfg(windows)]
fn reload_front_tab() {
    press(&[windows::Win32::UI::Input::KeyboardAndMouse::VK_F5]);
}

#[cfg(not(windows))]
fn reload_front_tab() {}

/// Focused time: minutes each program was in front while the user was
/// present, since the Day began, reported per source every two minutes. A
/// source's `site:` members add the time its sites were in front. The first
/// report is at once, which also teaches the sampler when the Day begins.
fn report_focus_forever(app: AppHandle) {
    let mut current = ActivitySent::default();
    let mut previous = ActivitySent::default();
    loop {
        let _ = report_focus(&app, &mut current, &mut previous);
        thread::sleep(Duration::from_secs(120));
    }
}

fn report_focus(app: &AppHandle, current: &mut ActivitySent, previous: &mut ActivitySent) -> Option<()> {
    let connection = crate::connection::load(app)?;
    let status = ledger_request(&connection, "GET", "/status", None)?;
    let settings = &status["settings"];
    let day = status["today"]["day"].as_str()?.to_string();
    let today: jiff::civil::Date = day.parse().ok()?;
    sites::remember_day_start(&status);
    let device = device_id();
    let post = |path: &str, body| ledger_request(&connection, "POST", path, Some(body)).is_some();
    report_focus_on(&connection, settings, today, &device);
    if let Some(activity) = sites::activity(today) {
        current.send(activity, settings, &device, false, post);
    }
    // The Day that ended, once: its last minutes may not have been sent
    // before it turned, or this PC was away from the Ledger then. Counted by
    // the sources it ended with, not today's.
    if let Ok(yesterday) = today.yesterday() {
        let ended_with = {
            let mut seen = SETTINGS_SEEN.lock().unwrap();
            seen.retain(|d, _| *d >= yesterday);
            seen.insert(today, settings.clone());
            seen.get(&yesterday).cloned()
        };
        // Sent again each pass until the tally has moved on: a few minutes of
        // samples can still be confirmed into yesterday after it ends.
        let settled = sites::moved_past(yesterday);
        let rules = ended_with.as_ref().unwrap_or(settings);
        if previous.finished != Some(yesterday)
            && let Some(activity) = sites::activity(yesterday)
            && previous.send(activity, rules, &device, true, post)
            && settled
        {
            *previous = ActivitySent { finished: Some(yesterday), ..Default::default() };
        }
        if *YESTERDAY_SENT.lock().unwrap() != Some(yesterday)
            && report_focus_on(&connection, rules, yesterday, &device)
            && settled
        {
            *YESTERDAY_SENT.lock().unwrap() = Some(yesterday);
        }
    }
    Some(())
}

/// The Ledger's settings as last seen on each of the last two Days.
static SETTINGS_SEEN: Mutex<BTreeMap<jiff::civil::Date, Value>> = Mutex::new(BTreeMap::new());
/// The Day whose final Focused minutes were last sent after it ended.
static YESTERDAY_SENT: Mutex<Option<jiff::civil::Date>> = Mutex::new(None);

/// Sends `day`'s Focused minutes for each focus source in `settings`, and
/// whether every send reached the Ledger. A smaller total than one already
/// sent changes nothing: the Ledger keeps each device's highest.
fn report_focus_on(
    connection: &crate::connection::Connection,
    settings: &Value,
    day: jiff::civil::Date,
    device: &str,
) -> bool {
    let seconds_by_app = sites::seconds_by_program(day);
    let focus = || {
        settings["sources"]
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(_, source)| source["kind"] == "focus" && source["on"] == true)
    };
    let site_members = |source: &Value| -> Vec<String> {
        source["packages"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|p| sites::site_member(p.as_str()?))
            .collect()
    };
    // A site earns only for the source holding its longest matching domain.
    let all_domains: Vec<String> = focus().flat_map(|(_, source)| site_members(source)).collect();
    let mut all_sent = true;
    for (id, source) in focus() {
        let programs: Vec<String> = source["packages"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|p| sites::program_member(p.as_str()?))
            .collect();
        let domains = site_members(source);
        if programs.is_empty() && domains.is_empty() {
            continue;
        }
        // A browser that is itself a member counts whole; its sites aren't added again.
        let seconds: f64 = seconds_by_app.iter().filter(|(app, _)| programs.contains(app)).map(|(_, s)| s).sum::<f64>()
            + sites::seconds_on(day, &domains, &all_domains, &programs);
        let minutes = (seconds / 60.0).floor() as u32;
        if minutes > 0 {
            let body = json!({ "source": id, "day": day.to_string(), "minutes": minutes, "device": device });
            all_sent &= ledger_request(connection, "POST", "/report", Some(body)).is_some();
        }
    }
    all_sent
}

/// Cached program labels and game flags, by tally entry; misses aren't kept.
static APP_INFO: Mutex<Option<HashMap<String, apps::Info>>> = Mutex::new(None);

/// Looks up one tally entry's display name and game flag, caching hits only.
fn describe_program(program: &str) -> Option<apps::Info> {
    if let Some(info) = APP_INFO.lock().unwrap().as_ref().and_then(|c| c.get(program).cloned()) {
        return Some(info);
    }
    let info = if let Some(id) = program.strip_prefix("pwa:") {
        let name = webapps::find(id)?.name;
        (!name.is_empty()).then_some(apps::Info { label: name, game: false })?
    } else {
        let path = crate::icons::running_path(program)?;
        apps::describe_path(&path.to_string_lossy(), shell::file_description(&path))?
    };
    APP_INFO.lock().unwrap().get_or_insert_with(HashMap::new).insert(program.to_string(), info.clone());
    Some(info)
}

/// Separate receipts for today and yesterday. The bodies include the Day
/// and device, and only a successful POST replaces a receipt.
#[derive(Default)]
struct ActivitySent {
    apps: String,
    stretches: String,
    finished: Option<jiff::civil::Date>,
}

impl ActivitySent {
    fn send(
        &mut self,
        activity: sites::Activity,
        settings: &Value,
        device: &str,
        final_report: bool,
        mut post: impl FnMut(&str, Value) -> bool,
    ) -> bool {
        let mut sent = true;
        if let Some(body) = stretch_report(settings, activity.day, device, &activity.spans) {
            let text = body.to_string();
            if self.stretches != text {
                if post("/usage", body) {
                    self.stretches = text;
                } else {
                    sent = false;
                }
            }
        }
        if let Some(mut body) = apps::build_report(device, activity.day, &activity.hours, describe_program) {
            // During the Day only changed minutes matter. The final timeline
            // can still grow after wake-up without changing rounded minutes.
            let minutes = (!final_report).then(|| body.to_string());
            if minutes.as_ref() == Some(&self.apps) {
                return sent;
            }
            if !activity.timeline.front.is_empty() {
                body["timeline"] = apps::timeline_of(activity.timeline);
            }
            let text = minutes.unwrap_or_else(|| body.to_string());
            if self.apps != text {
                if post("/apps", body) {
                    self.apps = text;
                } else {
                    sent = false;
                }
            }
        }
        sent
    }
}

/// Builds this Day's focus stretches, each with when it started and its
/// source, as the phone does: programs and sites in front, joined by the
/// phone's rule (`stretches`). This PC measures
/// no Distraction time for the Ledger, so the report leaves `apps` out.
fn stretch_report(settings: &Value, day: jiff::civil::Date, device: &str, spans: &[sites::Span]) -> Option<Value> {
    let mut programs: Vec<(String, String)> = Vec::new();
    let mut domains: Vec<(String, String)> = Vec::new();
    for (id, source) in settings["sources"].as_object()? {
        if source["kind"] != "focus" || source["on"] != true {
            continue;
        }
        for member in source["packages"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            if let Some(program) = sites::program_member(member) {
                programs.push((program, id.clone()));
            } else if let Some(domain) = sites::site_member(member) {
                domains.push((domain, id.clone()));
            }
        }
    }
    if programs.is_empty() && domains.is_empty() {
        return None;
    }
    let found = stretches::join(stretches::focus_spans(spans, &programs, &domains));
    let body = json!({
        "device": device,
        "day": day.to_string(),
        "stretches": found.iter().map(|f| f.minutes).collect::<Vec<_>>(),
        "timed_stretches": found.iter().filter_map(|f| {
            let start = jiff::Timestamp::from_millisecond(f.start).ok()?;
            Some(json!({ "start": start, "minutes": f.minutes, "source": f.source }))
        }).collect::<Vec<_>>(),
    });
    Some(body)
}

/// How long the guard may go without hearing from the Ledger, while this
/// app can reach it, before it counts as needing connecting again. It asks
/// every few seconds.
const GUARD_OUT_OF_TOUCH_SECS: i64 = 120;

/// Whether the guard, which is running, needs connecting: it has no Ledger,
/// it has another Ledger than this app's, or it hasn't heard from the Ledger
/// for minutes while this app can. The last is what a new access code leaves
/// when its administrator prompt was cancelled: the guard keeps the old code,
/// which the Ledger refuses.
fn guard_needs_connecting(app: &AppHandle, guard: &Value) -> bool {
    if guard["connected"] != true {
        return true;
    }
    // Pointed at another Ledger than this app's, as when Voucher reconnects
    // to a new one and the administrator prompt was cancelled.
    let mine = crate::connection::load(app);
    if mine.as_ref().is_some_and(|c| on_another_ledger(guard, &c.key)) {
        return true;
    }
    let seen = guard["ledger_seen"].as_i64();
    out_of_touch(seen, jiff::Timestamp::now().as_second())
        && mine.and_then(|c| ledger_request(&c, "GET", "/status", None)).is_some()
}

/// Whether the guard says it's pointed at a Ledger other than the one whose
/// public key is `mine`. A guard too old to say is taken at its word.
fn on_another_ledger(guard: &Value, mine: &str) -> bool {
    guard["ledger_key"].as_str().is_some_and(|theirs| theirs.trim() != mine.trim())
}

/// Whether a guard last hearing from the Ledger at `seen` (Unix seconds,
/// None if never since it started) is out of touch at `now`.
fn out_of_touch(seen: Option<i64>, now: i64) -> bool {
    seen.is_none_or(|seen| now - seen > GUARD_OUT_OF_TOUCH_SECS)
}

pub fn device_id() -> String {
    std::env::var("COMPUTERNAME").unwrap_or_else(|_| "windows".into())
}

/// A CSV as Excel reads it right: behind a UTF-8 byte order mark. Without
/// one, a double-clicked file opens in the PC's older code page, which
/// garbles every letter outside plain English.
fn for_excel(csv: &str) -> String {
    format!("\u{feff}{csv}")
}

/// The interface's `device` commands, answered on Windows.
pub fn device(app: &AppHandle, command: &str, args: &Value) -> Result<Value, String> {
    Ok(match command {
        // Windows' one protection part: the guard service. Usage access is
        // Voucher's own sampler, and device admin and battery optimization
        // are Android's, so all three are always on here.
        "protection" => {
            let guard = guard_state();
            let unconnected = guard.as_ref().is_some_and(|g| guard_needs_connecting(app, g));
            json!({
                "blocking": guard.is_some() && !unconnected,
                // Running, but only an administrator can connect it.
                "unconnected": unconnected,
                // Browsers whose site blocklist the guard couldn't change; null from an older guard.
                "unwritten": guard.as_ref().map(|g| g["unwritten"].clone()),
                "admin": true,
                "usageAccess": true,
                "battery": true,
            })
        }
        "deviceId" => json!(device_id()),
        "usage" => usage(app),
        "apps" => running_programs(),
        "pendingRoute" => Value::Null,
        // The guard runs but has no working Ledger connection: connect it,
        // through the administrator prompt.
        "openSettings"
            if args["part"] == "blocking"
                && guard_state().is_some_and(|g| guard_needs_connecting(app, &g)) =>
        {
            let c = crate::connection::load(app).ok_or("Connect Voucher to your Ledger first.")?;
            connect_guard(app, &c.url, &c.key, c.code.as_deref())?;
            Value::Null
        }
        "openSettings" => {
            let target = "https://github.com/Comprehensive-Jason/voucher#installing-on-windows";
            let _ = std::process::Command::new("cmd").args(["/C", "start", "", target]).spawn();
            Value::Null
        }
        "openApp" => {
            // After a tear, start it again for the user once the guard has
            // stopped closing it: about a second, or up to six with a guard
            // from before `POST /pass`.
            if let Some(path) = args["pkg"].as_str().filter(|p| !p.is_empty()) {
                // A web app opens through its shortcut, which starts its browser.
                let shortcut = path.strip_prefix("pwa:").map(|id| webapps::find(id).map(|a| a.shortcut));
                let path = path.to_string();
                thread::spawn(move || {
                    wait_until_allowed(Duration::from_secs(6));
                    let _ = match shortcut {
                        Some(Some(shortcut)) => std::process::Command::new("explorer.exe").arg(shortcut).spawn(),
                        Some(None) => return,
                        None => std::process::Command::new(path).spawn(),
                    };
                });
            }
            Value::Null
        }
        "goHome" => {
            screens::dismiss(app, "blocked");
            if args["closeTab"] == true {
                thread::sleep(Duration::from_millis(250));
                // Only into the blocked page: with this window gone, whatever
                // came to the front gets the keys, and Ctrl+W closes things
                // in other programs too.
                if blocked_tab_in_front() {
                    close_front_tab();
                }
            }
            if args["reload"] == true {
                thread::spawn(reload_blocked_tab);
            }
            Value::Null
        }
        "showMain" => {
            screens::dismiss(app, "tray");
            screens::show_main(args["route"].as_str());
            Value::Null
        }
        // A newer release the guard found, and having it install that. The
        // guard downloads and checks it before answering, then closes this
        // app to install it and opens it again afterwards.
        "update" => match guard_state().and_then(|g| g["update"].as_str().map(String::from)) {
            Some(version) => json!({ "version": version }),
            None => Value::Null,
        },
        "installUpdate" => return install_update(),
        "checkUpdate" => return check_update(),
        // Torn: the guard reads the Ledger now, not at its next pass.
        "refresh" => json!(hurry_guard()),
        "pickProgram" => {
            #[cfg(windows)]
            let owner = app.get_webview_window("main").and_then(|w| w.hwnd().ok()).map(|h| h.0 as isize);
            #[cfg(not(windows))]
            let owner = None;
            let start = std::env::var_os("ProgramData").map(|d| PathBuf::from(d).join(r"Microsoft\Windows\Start Menu\Programs"));
            match shell::pick_program(owner, start.as_deref()) {
                Some(path) => {
                    let cache = app.path().app_data_dir().ok().map(|dir| dir.join("icons"));
                    picked_program(&path, cache.as_deref())?
                }
                None => Value::Null,
            }
        }
        // An export (every Day as CSV) saved where the user picks in
        // Windows' save dialog: the path it went to, or null when cancelled.
        "saveCsv" => {
            #[cfg(windows)]
            let owner = app.get_webview_window("main").and_then(|w| w.hwnd().ok()).map(|h| h.0 as isize);
            #[cfg(not(windows))]
            let owner = None;
            let name = args["name"].as_str().ok_or("No file name given.")?;
            let text = args["text"].as_str().ok_or("Nothing to save.")?;
            match shell::pick_save_path(owner, name)? {
                Some(path) => {
                    std::fs::write(&path, for_excel(text)).map_err(|e| format!("{} couldn't be saved: {e}", path.display()))?;
                    json!(path.to_string_lossy())
                }
                None => Value::Null,
            }
        }
        // The shortcut that opens Voucher from anywhere: its keys and
        // whether it's on, and changing them.
        "openShortcut" => crate::hotkey::state(app),
        "setOpenShortcut" => {
            let keys = args["keys"].as_str().ok_or("No keys given.")?;
            return crate::hotkey::set(app, keys, args["on"] == true);
        }
        "appIcon" => {
            let cache = app.path().app_data_dir().ok().map(|dir| dir.join("icons"));
            json!(crate::icons::icon(args["pkg"].as_str().unwrap_or(""), cache.as_deref()))
        }
        // What only Android has (health, location, calendars): the interface
        // falls back to "no" on its own.
        other => return Err(format!("{other} isn't available on Windows")),
    })
}

/// Today's Distraction minutes, from the programs and sites in front
/// (sites labelled by domain), and how often the guard closed each program.
fn usage(app: &AppHandle) -> Value {
    let guard = guard_state().unwrap_or(Value::Null);
    let mut attempts: Vec<(String, u64)> = guard["closes"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(label, n)| (label.clone(), n.as_u64().unwrap_or(0)))
        .collect();
    attempts.sort_by_key(|a| std::cmp::Reverse(a.1));
    let opens: u64 = attempts.iter().map(|(_, n)| n).sum();
    // Blocked programs as the tally names them: file names, then web apps.
    let programs: Vec<String> = guard["decision"]["programs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| p.as_str().map(String::from))
        .chain(
            guard["decision"]["web_apps"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|id| Some(format!("pwa:{}", id.as_str()?))),
        )
        .collect();
    let domains = |field: &str| -> Vec<String> {
        guard["decision"][field].as_array().into_iter().flatten().filter_map(|s| sites::domain(s.as_str()?)).collect()
    };
    let (blocked_sites, allowed_sites) = (domains("sites"), domains("allowed_sites"));
    let status = crate::connection::load(app).and_then(|c| ledger_request(&c, "GET", "/status", None));
    if let Some(status) = &status {
        sites::remember_day_start(status);
    }
    let today = status.as_ref().and_then(|s| s["today"]["day"].as_str()?.parse::<jiff::civil::Date>().ok());
    let distraction = today
        .map(|today| sites::distraction(today, &programs, &blocked_sites, &allowed_sites))
        .unwrap_or_default();
    let mut apps: Vec<(String, u32)> = distraction
        .programs
        .into_iter()
        .map(|(app, seconds)| (program_label(&app), seconds))
        .chain(distraction.sites)
        .map(|(label, seconds)| (label, (seconds / 60.0) as u32))
        .filter(|(_, m)| *m > 0)
        .collect();
    apps.sort_by_key(|a| std::cmp::Reverse(a.1));
    json!({
        "measured": true,
        "apps": apps.into_iter().map(|(label, minutes)| json!({ "label": label, "minutes": minutes })).collect::<Vec<_>>(),
        "blockedOpens": opens,
        "closedWithoutTearing": 0,
        "attempts": attempts.into_iter().map(|(label, count)| json!({ "label": label, "count": count })).collect::<Vec<_>>(),
    })
}

/// A tally's program as Distraction time names it: a program by its file
/// name without ".exe", a web app by its shortcut's name.
fn program_label(program: &str) -> String {
    match program.strip_prefix("pwa:") {
        Some(id) => webapps::find(id).map(|a| a.name).unwrap_or_else(|| "Web app".into()),
        None => program.trim_end_matches(".exe").to_string(),
    }
}

/// The member a picked file stands for: a program, a shortcut to one (named
/// as the shortcut is), or an installed web app's shortcut. Keeps the
/// program's icon, since it may be neither running nor registered where
/// icons are looked for later.
fn picked_program(path: &Path, cache: Option<&Path>) -> Result<Value, String> {
    let is_shortcut = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk"));
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
    let program = if is_shortcut {
        let shortcut = shell::read_shortcut(path).ok_or("Voucher couldn't read that shortcut.")?;
        if let Some(app) = webapps::from_shortcut(path, &shortcut) {
            return Ok(web_app_entry(&app));
        }
        shortcut.target
    } else {
        path.to_path_buf()
    };
    let name = program
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| n.to_lowercase().ends_with(".exe"))
        .ok_or("That isn't a program. Pick an .exe file, or a shortcut to one.")?;
    let _ = crate::icons::icon(&program.to_string_lossy(), cache);
    Ok(json!({ "package": format!("win:{name}"), "label": stem }))
}

fn web_app_entry(app: &webapps::WebApp) -> Value {
    json!({ "package": app.member(), "label": app.name, "note": format!("Web app in {}", app.browser()) })
}

/// Programs running now, then every installed web app, for adding to a
/// blocklist or a source.
fn running_programs() -> Value {
    let mut system = sysinfo::System::new();
    system.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let processes = system
        .processes()
        .values()
        .filter_map(|p| p.exe()?.file_name()?.to_str().map(String::from));
    let mut entries = program_entries(processes, sites::visible_programs());
    entries.extend(webapps::installed(true).iter().map(web_app_entry));
    Value::Array(entries)
}

/// Keep background executables, but also offer any program that can earn
/// time in front, even when its window belongs to a file like soffice.bin.
fn program_entries(processes: impl IntoIterator<Item = String>, owners: impl IntoIterator<Item = String>) -> Vec<Value> {
    fn exe_stem(name: &str) -> Option<&str> {
        let (stem, extension) = name.rsplit_once('.')?;
        extension.eq_ignore_ascii_case("exe").then_some(stem)
    }

    let mut names: Vec<_> = processes.into_iter().filter(|n| exe_stem(n).is_some()).chain(owners).collect();
    names.sort_by_key(|n| n.to_lowercase());
    names.dedup_by_key(|n| n.to_lowercase());
    names
        .into_iter()
        .map(|n| json!({ "package": format!("win:{n}"), "label": exe_stem(&n).unwrap_or(&n) }))
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn final_activity_retries_only_failed_or_changed_reports() {
        use super::{ActivitySent, sites};
        use serde_json::json;

        let rules = json!({"sources": {"study": {"kind": "focus", "on": true, "packages": ["win:editor.exe"]}}});
        let activity = |end: i64| {
            let mut hours = [0.0; 24];
            hours[22] = (end - 100) as f64;
            sites::Activity {
                day: "2026-10-09".parse().unwrap(),
                hours: [("editor.exe".into(), hours)].into(),
                timeline: sites::Timeline {
                    front: [("editor.exe".into(), vec![(100, end)])].into(),
                    touched: vec![(100, 130)],
                },
                spans: vec![sites::Span { program: "editor.exe".into(), host: None, from: 100, to: end, watched: false }],
            }
        };
        let mut previous = ActivitySent::default();
        let mut calls = Vec::new();
        assert!(!previous.send(activity(220), &rules, "pc", true, |path, body| {
            assert_eq!(body["day"], "2026-10-09");
            calls.push(path.to_string());
            if path == "/usage" {
                assert_eq!(body["stretches"], json!([2]));
                assert_eq!(body["timed_stretches"][0]["source"], "study");
                return false;
            }
            assert_eq!(body["minutes"]["win:editor.exe"][22], 2);
            true
        }));
        assert!(previous.send(activity(220), &rules, "pc", true, |path, _| {
            calls.push(path.to_string());
            true
        }));
        // A late sample changes only the exact timeline, not rounded minutes.
        assert!(previous.send(activity(225), &rules, "pc", true, |path, body| {
            calls.push(path.to_string());
            assert_eq!(body["timeline"]["front"]["win:editor.exe"], json!([[100, 225]]));
            true
        }));
        assert_eq!(calls, ["/usage", "/apps", "/usage", "/apps"]);
    }

    use super::{on_another_ledger, out_of_touch, site_in_title};

    #[test]
    fn a_saved_csv_starts_with_the_mark_excel_looks_for() {
        let bytes = super::for_excel("day,reasons\n2026-10-07,Café 学习\n").into_bytes();
        assert_eq!(bytes[..3], [0xEF, 0xBB, 0xBF]);
        assert_eq!(&bytes[3..], "day,reasons\n2026-10-07,Café 学习\n".as_bytes());
    }

    #[test]
    fn the_picker_lists_both_the_launcher_and_the_program_that_owns_the_window() {
        let entries = super::program_entries(
            ["soffice.exe", "background.bin"].map(String::from),
            ["soffice.bin"].map(String::from),
        );
        assert_eq!(entries, vec![
            serde_json::json!({ "package": "win:soffice.bin", "label": "soffice.bin" }),
            serde_json::json!({ "package": "win:soffice.exe", "label": "soffice" }),
        ]);
    }

    #[test]
    fn the_picker_lists_a_program_once_across_processes_and_windows_regardless_of_case() {
        let entries = super::program_entries(
            ["Writer.EXE"].map(String::from),
            ["writer.exe", "editor.bin", "EDITOR.BIN"].map(String::from),
        );
        assert_eq!(entries, vec![
            serde_json::json!({ "package": "win:editor.bin", "label": "editor.bin" }),
            serde_json::json!({ "package": "win:Writer.EXE", "label": "Writer" }),
        ]);
    }

    #[test]
    fn the_picker_includes_the_store_app_the_tracker_found_inside_its_frame() {
        let entries = super::program_entries(
            ["ApplicationFrameHost.exe"].map(String::from),
            ["calculatorapp.exe"].map(String::from),
        );
        assert_eq!(entries, vec![
            serde_json::json!({ "package": "win:ApplicationFrameHost.exe", "label": "ApplicationFrameHost" }),
            serde_json::json!({ "package": "win:calculatorapp.exe", "label": "calculatorapp" }),
        ]);
    }

    #[test]
    fn a_blocked_page_is_found_by_its_host_in_the_title() {
        let sites = vec!["youtube.com".to_string(), "reddit.com".to_string()];
        let found = |title: &str| site_in_title(title, &sites, &[]);
        assert_eq!(found("youtube.com - Google Chrome").as_deref(), Some("youtube.com"));
        assert_eq!(found("www.youtube.com - Google Chrome").as_deref(), Some("youtube.com"));
        assert_eq!(found("m.youtube.com - Brave").as_deref(), Some("youtube.com"));
        assert_eq!(found("old.reddit.com and 2 more pages - Personal - Microsoft\u{200b} Edge").as_deref(), Some("reddit.com"));
        assert_eq!(found("www.reddit.com \u{2014} Mozilla Firefox").as_deref(), Some("reddit.com"));
        assert_eq!(found("youtube.com").as_deref(), Some("youtube.com"));
        // The browser's own name last, even one named like a search engine.
        assert_eq!(found("www.youtube.com - Yandex").as_deref(), Some("youtube.com"));
        assert_eq!(found("youtube.com - Ecosia").as_deref(), Some("youtube.com"));
        // An Allowed site inside a blocked one isn't its blocked page.
        let allowed = vec!["music.youtube.com".to_string()];
        assert_eq!(site_in_title("music.youtube.com - Brave", &sites, &allowed), None);
        assert_eq!(site_in_title("www.youtube.com - Brave", &sites, &allowed).as_deref(), Some("youtube.com"));
        // Searching for the site, other sites, and pages about it are not its blocked page.
        assert_eq!(found("youtube.com - Google Search - Google Chrome"), None);
        assert_eq!(found("youtube.com - Search - Microsoft\u{200b} Edge"), None);
        assert_eq!(found("youtube.com - Bing - Microsoft\u{200b} Edge"), None);
        assert_eq!(found("youtube.com - Ecosia - Brave"), None);
        assert_eq!(found("youtube.com - Startpage - Mozilla Firefox"), None);
        assert_eq!(found("www.youtube.com - Google-Suche - Google Chrome"), None);
        assert_eq!(found("www.youtube.com - Google-Suche - Microsoft\u{200b} Edge"), None);
        assert_eq!(found("www.youtube.com and online privacy - Google Chrome"), None);
        assert_eq!(found("support@youtube.com - Notepad"), None);
        assert_eq!(found("www.youtube.com - Buscar con Google - Microsoft\u{200b} Edge"), None);
        assert_eq!(found("www.youtube.com and 2 more pageviews - Google Chrome"), None);
        assert_eq!(found("youtube.com at DuckDuckGo - Brave"), None);
        assert_eq!(found("notyoutube.com - Google Chrome"), None);
        assert_eq!(found("How to download from youtube.com - Google Chrome"), None);
    }

    #[test]
    fn a_guard_pointed_at_another_ledger_needs_connecting() {
        let guard = |key: Option<&str>| serde_json::json!({ "connected": true, "ledger_key": key });
        assert!(!on_another_ledger(&guard(Some("KEY-A")), "KEY-A"));
        assert!(!on_another_ledger(&guard(Some("KEY-A")), " KEY-A\n"));
        assert!(on_another_ledger(&guard(Some("KEY-B")), "KEY-A"));
        // A guard too old to say which Ledger it has.
        assert!(!on_another_ledger(&guard(None), "KEY-A"));
    }

    #[test]
    fn a_guard_that_stopped_hearing_from_the_ledger_is_out_of_touch() {
        assert!(!out_of_touch(Some(1_000), 1_005));
        assert!(!out_of_touch(Some(1_000), 1_120));
        assert!(out_of_touch(Some(1_000), 1_121));
        // Never heard from it since starting.
        assert!(out_of_touch(None, 1_000));
    }

    /// A program picked as its shortcut takes the shortcut's name; picked as
    /// its .exe, the file's; a web app's shortcut adds the web app.
    #[cfg(windows)]
    #[test]
    fn a_picked_file_becomes_a_program_or_web_app_entry() {
        use std::path::PathBuf;

        use super::picked_program;
        use crate::shell::write_shortcut;

        let dir = std::env::temp_dir().join(format!("voucher-pick-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let windows = PathBuf::from(std::env::var("WINDIR").unwrap());
        let cmd = windows.join(r"System32\cmd.exe");
        let explorer = windows.join("explorer.exe");

        let program = dir.join("Command Prompt.lnk");
        write_shortcut(&program, &cmd, "", &explorer).unwrap();
        let picked = picked_program(&program, Some(&dir)).unwrap();
        assert_eq!(picked["package"].as_str().map(str::to_lowercase).as_deref(), Some("win:cmd.exe"));
        assert_eq!(picked["label"], "Command Prompt");
        // Its icon is kept, as it may not be running later.
        assert!(dir.join("cmd.png").is_file());

        let picked = picked_program(&explorer, Some(&dir)).unwrap();
        assert_eq!((picked["package"].as_str(), picked["label"].as_str()), (Some("win:explorer.exe"), Some("explorer")));

        let web = dir.join("Readwise Reader.lnk");
        write_shortcut(&web, &cmd, "--profile-directory=Default --app-id=ilhgkbbfojbpmbkpdlahhfmlnnmdgjgb", &explorer).unwrap();
        let picked = picked_program(&web, Some(&dir)).unwrap();
        assert_eq!(picked["package"], "pwa:ilhgkbbfojbpmbkpdlahhfmlnnmdgjgb");
        assert_eq!(picked["label"], "Readwise Reader");

        let note = dir.join("notes.txt");
        std::fs::write(&note, "x").unwrap();
        assert!(picked_program(&note, Some(&dir)).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
