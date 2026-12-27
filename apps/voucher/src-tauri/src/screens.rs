//! Voucher's windows: the main one, the tray pop-up, and the "Steam is
//! paused" one. Each is a WebView2. A window is made when it's first asked
//! for, so until then Voucher in the tray runs no browser at all. Dismissed,
//! it is hidden and kept: making it again takes about two seconds, so it isn't
//! destroyed to save the 20 MB or so it keeps. A window that is hidden or
//! minimized has its page suspended, and gives most of its memory back.
//!
//! One thread makes and shows them all, in the order asked. The event loop
//! and the interface's commands only ask, so they never wait for a window
//! (which on Windows would lock up the event loop, since it is what makes them).

use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant},
};

use serde_json::json;
use tauri::{
    AppHandle, Manager, PhysicalPosition, PhysicalRect, PhysicalSize, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent,
    utils::config::Color,
};

/// How long a hidden or minimized window's page runs on before it is
/// suspended. A change can take two requests to the Ledger (cancel, then add
/// again), and one suspended between them would lose the second. It also
/// means a window put away for a moment comes back with nothing to wake.
const SETTLE: Duration = Duration::from_secs(10);

/// What every window passes WebView2. They share one browser, so a window
/// passing anything else would fail to open. Giving any replaces wry's own,
/// so the first part repeats those; the rest has the windows share renderers.
const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --renderer-process-limit=2";

enum Ask {
    /// The main window, at a route if given.
    Main(Option<String>),
    /// The tray pop-up, shown or hidden by a click on the icon.
    Tray { icon: PhysicalPosition<f64>, clicked: Instant },
    /// The blocked window, about this program or site.
    Blocked { query: String },
    /// A window was hidden.
    Dismissed(&'static str),
    /// The main window was minimized.
    Minimized,
    /// The main window is back from being minimized.
    Restored,
    /// A window's page died with the browser process it ran in.
    Died(&'static str),
}

static ASKS: OnceLock<Sender<Ask>> = OnceLock::new();

fn ask(ask: Ask) {
    if let Some(asks) = ASKS.get() {
        let _ = asks.send(ask);
    }
}

/// Opens the main window, at a route if given.
pub fn show_main(route: Option<&str>) {
    ask(Ask::Main(route.map(String::from)));
}

/// Shows the tray pop-up just above the tray icon, or hides it.
pub fn toggle_tray(icon: PhysicalPosition<f64>) {
    ask(Ask::Tray { icon, clicked: Instant::now() });
}

/// Opens the blocked window at `/pc-blocked?<query>`.
pub fn show_blocked(query: String) {
    ask(Ask::Blocked { query });
}

/// Hides a window now; its page is suspended soon after unless it's shown again.
pub fn dismiss(app: &AppHandle, label: &'static str) {
    if let Some(window) = app.get_webview_window(label) {
        if label == "main" {
            plainly(&window, false);
        } else {
            let _ = window.hide();
        }
        ask(Ask::Dismissed(label));
    }
}

/// Starts the windows' thread. Until then, asking for one does nothing.
pub fn start(app: AppHandle) {
    let (asks, asked) = mpsc::channel();
    if ASKS.set(asks).is_ok() {
        let screens = Screens { app, away: HashMap::new(), dead: HashSet::new(), tray_shown: None, #[cfg(windows)] resting: None };
        thread::spawn(move || screens.run(asked));
    }
}

/// When the tray pop-up last hid for losing focus. Clicking the tray icon
/// takes focus from it before the click arrives, so a click just after is
/// the one that closed it, and leaves it closed.
static TRAY_HIDDEN_AT: Mutex<Option<Instant>> = Mutex::new(None);

struct Screens {
    app: AppHandle,
    /// The hidden or minimized windows still to be suspended, and when to.
    away: HashMap<&'static str, Instant>,
    /// The windows whose page died, to be made again when next asked for.
    dead: HashSet<&'static str>,
    /// When the tray pop-up last appeared.
    tray_shown: Option<Instant>,
    /// Held while Voucher is only in the tray (see `resting`).
    #[cfg(windows)]
    resting: Option<std::os::windows::io::OwnedHandle>,
}

impl Screens {
    fn run(mut self, asked: Receiver<Ask>) {
        loop {
            let ask = match self.away.values().min().copied() {
                Some(at) => match asked.recv_timeout(at.saturating_duration_since(Instant::now())) {
                    Ok(ask) => ask,
                    Err(RecvTimeoutError::Timeout) => {
                        self.suspend_settled();
                        self.note_resting();
                        continue;
                    }
                    Err(RecvTimeoutError::Disconnected) => return,
                },
                None => match asked.recv() {
                    Ok(ask) => ask,
                    Err(_) => return,
                },
            };
            self.note_in_use();
            let shown = match ask {
                Ask::Main(route) => self.main(route),
                Ask::Tray { icon, clicked } => self.tray(icon, clicked),
                Ask::Blocked { query } => self.blocked(&query),
                Ask::Dismissed(label) => {
                    self.put_away(label);
                    Ok(())
                }
                Ask::Minimized => {
                    // Unless it was opened again before this was read.
                    if self.app.get_webview_window("main").is_some_and(|main| main.is_minimized().unwrap_or(false)) {
                        self.away.insert("main", Instant::now() + SETTLE);
                    }
                    Ok(())
                }
                Ask::Restored => {
                    self.away.remove("main");
                    // The taskbar brought back a window with nothing to draw.
                    if self.dead.contains("main") { self.main(None) } else { Ok(()) }
                }
                Ask::Died(label) => {
                    self.dead.insert(label);
                    Ok(())
                }
            };
            if let Err(e) = shown {
                eprintln!("voucher: couldn't show a window: {e}");
            }
            self.note_resting();
        }
    }

    /// Tells the guard, once no window is on screen and every page has had
    /// its time to settle, that Voucher is only in the tray and an update may
    /// close it. The guard can't see windows, only that a browser is running.
    #[cfg(windows)]
    fn note_resting(&mut self) {
        let shown = |label: &&str| self.app.get_webview_window(label).is_some_and(|window| window.is_visible().unwrap_or(true));
        if self.resting.is_none() && self.away.is_empty() && !["main", "tray", "blocked"].iter().any(shown) {
            self.resting = resting();
        }
    }

    /// Until noted otherwise, a window may be open.
    #[cfg(windows)]
    fn note_in_use(&mut self) {
        self.resting = None;
    }

    #[cfg(not(windows))]
    fn note_resting(&mut self) {}
    #[cfg(not(windows))]
    fn note_in_use(&mut self) {}

    /// Notes that a window was hidden.
    fn put_away(&mut self, label: &'static str) {
        self.away.insert(label, Instant::now() + SETTLE);
    }

    /// A window about to be shown again, its page running. Before anything
    /// else is asked of it, a new route included. None if it has to be made:
    /// one whose page died would stay blank for good, so it's destroyed here.
    fn bring_back(&mut self, label: &'static str) -> Option<WebviewWindow> {
        self.away.remove(label);
        let window = self.app.get_webview_window(label)?;
        if self.dead.remove(label) {
            let _ = window.destroy();
            // The event loop does it; until then the name is still taken.
            let asked = Instant::now();
            while self.app.get_webview_window(label).is_some() && asked.elapsed() < Duration::from_secs(5) {
                thread::sleep(Duration::from_millis(10));
            }
            return None;
        }
        memory::wake(&window);
        Some(window)
    }

    fn main(&mut self, route: Option<String>) -> tauri::Result<()> {
        let main = match self.bring_back("main") {
            Some(main) => {
                if let Some(route) = route {
                    let _ = main.eval(format!("window.location.assign({})", json!(route)));
                }
                plainly(&main, true);
                main
            }
            None => {
                let main = self.make_main(route)?;
                main.show()?;
                main
            }
        };
        main.unminimize()?;
        self.keep_on_a_screen(&main)?;
        main.set_focus()
    }

    /// Moves a window closed on a screen that has since been unplugged.
    fn keep_on_a_screen(&self, window: &WebviewWindow) -> tauri::Result<()> {
        if self.on_a_screen(window) {
            return Ok(());
        }
        let maximized = window.is_maximized().unwrap_or(false);
        if maximized {
            window.unmaximize()?;
        }
        fit(window);
        if maximized {
            window.maximize()?;
        }
        Ok(())
    }

    fn make_main(&mut self, route: Option<String>) -> tauri::Result<WebviewWindow> {
        let mut config = self.app.config().app.windows[0].clone();
        config.visible = false;
        if let Some(route) = route {
            config.url = app_url(route);
        }
        let main = WebviewWindowBuilder::from_config(&self.app, &config)?.additional_browser_args(BROWSER_ARGS).build()?;
        self.made("main", &main);
        // Closing it keeps Voucher running in the tray.
        let app = self.app.clone();
        let minimized = AtomicBool::new(false);
        main.on_window_event(move |event| match event {
            WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                dismiss(&app, "main");
            }
            // Minimized, or back from it: the taskbar restores the window
            // without asking here, so its page is woken at once.
            WindowEvent::Resized(_) | WindowEvent::Focused(true) => {
                let Some(main) = app.get_webview_window("main") else { return };
                let now = main.is_minimized().unwrap_or(false);
                let was = minimized.swap(now, Ordering::Relaxed);
                // Hidden, it can still be resized, by a change of scaling.
                if !now && main.is_visible().unwrap_or(true) {
                    memory::wake(&main);
                }
                // Asked once each way, not on every step of a resize.
                if now != was {
                    ask(if now { Ask::Minimized } else { Ask::Restored });
                }
            }
            _ => {}
        });
        fit(&main);
        Ok(main)
    }

    /// Whether any of a window can be seen on the screens there are now.
    fn on_a_screen(&self, window: &WebviewWindow) -> bool {
        let (Ok(position), Ok(size), Ok(screens)) = (window.outer_position(), window.outer_size(), self.app.available_monitors()) else {
            return true;
        };
        screens.iter().any(|screen| overlaps(screen.work_area(), position, size))
    }

    fn tray(&mut self, icon: PhysicalPosition<f64>, clicked: Instant) -> tauri::Result<()> {
        const WIDTH: f64 = 380.0;
        const HEIGHT: f64 = 480.0;
        // Clicked again while it was still opening: that isn't asking to close it.
        if self.tray_shown.is_some_and(|shown| clicked < shown) {
            return Ok(());
        }
        if let Some(tray) = self.app.get_webview_window("tray").filter(|tray| tray.is_visible().unwrap_or(false)) {
            tray.hide()?;
            self.put_away("tray");
            return Ok(());
        }
        // Taken, so only the click that closed it is swallowed, not a quick reopen after.
        let hidden = TRAY_HIDDEN_AT.lock().unwrap().take();
        if hidden.is_some_and(|at| clicked.saturating_duration_since(at) < Duration::from_millis(500)) {
            return Ok(());
        }
        let tray = match self.bring_back("tray") {
            Some(tray) => tray,
            None => {
                let tray = WebviewWindowBuilder::new(&self.app, "tray", app_url("/tray".into()))
                    .title("Voucher")
                    .inner_size(WIDTH, HEIGHT)
                    .decorations(false)
                    .resizable(false)
                    .skip_taskbar(true)
                    .always_on_top(true)
                    .visible(false)
                    .background_color(self.background())
                    .additional_browser_args(BROWSER_ARGS)
                    .build()?;
                self.made("tray", &tray);
                let app = self.app.clone();
                let own = own_window(&tray);
                tray.on_window_event(move |event| {
                    if let WindowEvent::Focused(false) = event {
                        // WebView2 also says so while a new pop-up settles, still in front.
                        // It only says so again once it has the keyboard back.
                        if own.is_some() && crate::desktop::foreground_window() == own {
                            if let Some(tray) = app.get_webview_window("tray") {
                                let webview: &tauri::Webview = tray.as_ref();
                                let _ = webview.set_focus();
                            }
                            return;
                        }
                        dismiss(&app, "tray");
                        *TRAY_HIDDEN_AT.lock().unwrap() = Some(Instant::now());
                    }
                });
                tray
            }
        };
        let scale = tray.scale_factor().unwrap_or(1.0);
        let x = (icon.x - WIDTH * scale + 40.0 * scale).max(0.0);
        let y = (icon.y - HEIGHT * scale - 12.0 * scale).max(0.0);
        tray.set_position(PhysicalPosition::new(x, y))?;
        tray.show()?;
        self.tray_shown = Some(Instant::now());
        tray.set_focus()
    }

    fn blocked(&mut self, query: &str) -> tauri::Result<()> {
        let route = format!("/pc-blocked?{query}");
        if let Some(blocked) = self.bring_back("blocked") {
            let _ = blocked.eval(format!("window.location.assign({})", json!(route)));
            blocked.show()?;
            self.keep_on_a_screen(&blocked)?;
            return blocked.set_focus();
        }
        let blocked = WebviewWindowBuilder::new(&self.app, "blocked", app_url(route))
            .title("Voucher")
            .inner_size(440.0, 460.0)
            .resizable(false)
            .always_on_top(true)
            .center()
            .focused(true)
            .background_color(self.background())
            .additional_browser_args(BROWSER_ARGS)
            .build()?;
        self.made("blocked", &blocked);
        let app = self.app.clone();
        blocked.on_window_event(move |event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                dismiss(&app, "blocked");
            }
        });
        Ok(())
    }

    /// A window was made, its page alive: from now on, notes if it dies.
    fn made(&mut self, label: &'static str, window: &WebviewWindow) {
        self.dead.remove(label);
        memory::on_death(window, move || ask(Ask::Died(label)));
    }

    /// Suspends every hidden or minimized window that is due.
    fn suspend_settled(&mut self) {
        for label in take_due(&mut self.away, Instant::now()) {
            if let Some(window) = self.app.get_webview_window(label) {
                memory::suspend(&window);
            }
        }
    }

    /// Shown until the page is drawn.
    fn background(&self) -> Color {
        self.app.config().app.windows[0].background_color.unwrap_or(Color(0, 0, 0, 255))
    }
}

/// Takes out the windows due by `now`.
fn take_due(windows: &mut HashMap<&'static str, Instant>, now: Instant) -> Vec<&'static str> {
    let due: Vec<&'static str> = windows.iter().filter(|(_, at)| **at <= now).map(|(label, _)| *label).collect();
    for label in &due {
        windows.remove(label);
    }
    due
}

/// Whether a window can be seen in `area`: by more than the edge a maximized
/// one hangs over the next screen by.
fn overlaps(area: &PhysicalRect<i32, u32>, position: PhysicalPosition<i32>, size: PhysicalSize<u32>) -> bool {
    const EDGE: i32 = 40;
    let shared = |from: i32, room: u32, at: i32, len: u32| (from + room as i32).min(at + len as i32) - from.max(at);
    shared(area.position.x, area.size.width, position.x, size.width) > EDGE
        && shared(area.position.y, area.size.height, position.y, size.height) > EDGE
}

/// Centers a window in the part of its screen the taskbar leaves free,
/// made smaller if that's too small for it. Windows would open it partway
/// down the screen at full size, with its foot behind the taskbar.
fn fit(window: &WebviewWindow) {
    let screen = window.current_monitor().ok().flatten().or_else(|| window.primary_monitor().ok().flatten());
    let (Some(screen), Ok(outer), Ok(inner)) = (screen, window.outer_size(), window.inner_size()) else {
        return;
    };
    let frame = PhysicalSize::new(outer.width.saturating_sub(inner.width), outer.height.saturating_sub(inner.height));
    let (position, size) = fitted(screen.work_area(), inner, frame);
    let _ = window.set_size(size);
    let _ = window.set_position(position);
}

/// Where a window goes and its size inside its frame, so that all of it,
/// frame included, is within `area`.
fn fitted(area: &PhysicalRect<i32, u32>, inner: PhysicalSize<u32>, frame: PhysicalSize<u32>) -> (PhysicalPosition<i32>, PhysicalSize<u32>) {
    let (from, room) = (area.position, area.size);
    let size = PhysicalSize::new(
        inner.width.min(room.width.saturating_sub(frame.width)),
        inner.height.min(room.height.saturating_sub(frame.height)),
    );
    let spare = |room: u32, inner: u32, frame: u32| (room.saturating_sub(inner + frame) / 2) as i32;
    let position = PhysicalPosition::new(
        from.x + spare(room.width, size.width, frame.width),
        from.y + spare(room.height, size.height, frame.height),
    );
    (position, size)
}

/// Shows or hides the main window without tao, which shows a maximized one
/// twice: it blinked blank just after it was back. Always both ways, so tao
/// goes on taking it for shown, and leaves showing it to this.
#[cfg(windows)]
fn plainly(window: &WebviewWindow, shown: bool) {
    use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOW, ShowWindow};
    let main = window.clone();
    // On the event loop, in order with what else is asked of the window.
    let _ = window.run_on_main_thread(move || {
        if let Ok(hwnd) = main.hwnd() {
            let _ = unsafe { ShowWindow(hwnd, if shown { SW_SHOW } else { SW_HIDE }) };
        }
    });
}

#[cfg(not(windows))]
fn plainly(window: &WebviewWindow, shown: bool) {
    let _ = if shown { window.show() } else { window.hide() };
}

/// A window as a number, as `desktop::foreground_window` gives it.
#[cfg(windows)]
fn own_window(window: &WebviewWindow) -> Option<isize> {
    window.hwnd().ok().map(|hwnd| hwnd.0 as isize)
}

#[cfg(not(windows))]
fn own_window(_window: &WebviewWindow) -> Option<isize> {
    None
}

/// The mark the guard looks for: Voucher in this session is only in the tray.
/// It goes when the handle is closed, or Voucher ends however it ends.
#[cfg(windows)]
fn resting() -> Option<std::os::windows::io::OwnedHandle> {
    use std::os::windows::io::{FromRawHandle, OwnedHandle};
    use windows::{
        Win32::System::{RemoteDesktop::ProcessIdToSessionId, Threading::CreateMutexW},
        core::HSTRING,
    };
    let mut session = 0;
    // SAFETY: a plain out-parameter call, and a handle that is only owned here.
    unsafe {
        ProcessIdToSessionId(std::process::id(), &mut session).ok()?;
        let mark = CreateMutexW(None, false, &HSTRING::from(voucher_protocol::resting_mark(session))).ok()?;
        Some(OwnedHandle::from_raw_handle(mark.0))
    }
}

fn app_url(route: String) -> WebviewUrl {
    WebviewUrl::App(PathBuf::from(route))
}

/// Suspending a window's page, waking it, and noticing its death. WebView2 lets a page be
/// suspended only once it is told the page isn't visible, so that is also how
/// `wake` knows a page needs waking. An older WebView2 that lacks part of
/// this does without it.
///
/// Each does its work on the event loop, in the order asked, so it sees the
/// window as it is then and not as it was when asked.
#[cfg(windows)]
mod memory {
    use tauri::WebviewWindow;
    use webview2_com::{
        Microsoft::Web::WebView2::Win32::{
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
            COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC, COREWEBVIEW2_PROCESS_FAILED_KIND,
            COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED, COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED, ICoreWebView2_3, ICoreWebView2_19, ICoreWebView2Controller,
        },
        ProcessFailedEventHandler, TrySuspendCompletedHandler,
    };
    use windows::{
        Win32::{
            Foundation::HWND,
            UI::WindowsAndMessaging::{GA_ROOT, GetAncestor, GetForegroundWindow, IsIconic, IsWindowVisible},
        },
        core::{BOOL, Interface},
    };

    /// Suspends the window's page, unless the window is on screen again.
    pub fn suspend(window: &WebviewWindow) {
        let _ = window.with_webview(|webview| unsafe {
            let controller = webview.controller();
            let put_away = frame(&controller).is_some_and(|frame| !IsWindowVisible(frame).as_bool() || IsIconic(frame).as_bool());
            if !put_away || controller.SetIsVisible(false).is_err() {
                return;
            }
            let Ok(page) = controller.CoreWebView2() else { return };
            // Suspending does this too, but WebView2 may decline to suspend.
            if let Ok(page) = page.cast::<ICoreWebView2_19>() {
                let _ = page.SetMemoryUsageTargetLevel(COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW);
            }
            if let Ok(page) = page.cast::<ICoreWebView2_3>() {
                let _ = page.TrySuspend(&TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(()))));
            }
        });
    }

    /// Has the window's page run and draw again, if it was suspended.
    pub fn wake(window: &WebviewWindow) {
        let _ = window.with_webview(|webview| unsafe {
            let controller = webview.controller();
            let mut visible = BOOL::default();
            if controller.IsVisible(&mut visible).is_ok() && visible.as_bool() {
                return;
            }
            if let Ok(page) = controller.CoreWebView2() {
                if let Ok(page) = page.cast::<ICoreWebView2_3>() {
                    let _ = page.Resume();
                }
            }
            let _ = controller.SetIsVisible(true);
            // Last, since a page still suspended ignores it.
            if let Ok(page) = controller.CoreWebView2().and_then(|page| page.cast::<ICoreWebView2_19>()) {
                let _ = page.SetMemoryUsageTargetLevel(COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL);
            }
            // Restored from the taskbar, the window may have been given the
            // keyboard while its page couldn't take it.
            if frame(&controller) == Some(GetForegroundWindow()) {
                let _ = controller.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
            }
        });
    }

    /// Calls `died` when the window's page can't run any more: the browser
    /// or the renderer it was in crashed, or was ended.
    pub fn on_death(window: &WebviewWindow, died: impl Fn() + Send + 'static) {
        let _ = window.with_webview(move |webview| unsafe {
            let Ok(page) = webview.controller().CoreWebView2() else { return };
            let handler = ProcessFailedEventHandler::create(Box::new(move |_, failed| {
                let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                if let Some(failed) = failed {
                    failed.ProcessFailedKind(&mut kind)?;
                    if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED
                        || kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED
                    {
                        died();
                    }
                }
                Ok(())
            }));
            let mut token = 0;
            let _ = page.add_ProcessFailed(&handler, &mut token);
        });
    }

    /// The window a page is in. The page's own parent is a child of it.
    unsafe fn frame(controller: &ICoreWebView2Controller) -> Option<HWND> {
        let mut parent = HWND::default();
        unsafe {
            controller.ParentWindow(&mut parent).ok()?;
            let frame = GetAncestor(parent, GA_ROOT);
            (!frame.is_invalid()).then_some(frame)
        }
    }
}

#[cfg(not(windows))]
mod memory {
    use tauri::WebviewWindow;

    pub fn suspend(_window: &WebviewWindow) {}
    pub fn wake(_window: &WebviewWindow) {}
    pub fn on_death(_window: &WebviewWindow, _died: impl Fn() + Send + 'static) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(x: i32, y: i32, width: u32, height: u32) -> PhysicalRect<i32, u32> {
        PhysicalRect { position: PhysicalPosition::new(x, y), size: PhysicalSize::new(width, height) }
    }

    #[test]
    fn a_window_too_tall_for_its_screen_stops_at_the_taskbar() {
        // 1280 x 800 at 125% on a 1920 x 1080 screen whose taskbar takes 60.
        let (position, size) = fitted(&area(0, 0, 1920, 1020), PhysicalSize::new(1600, 1000), PhysicalSize::new(18, 47));
        assert_eq!(size, PhysicalSize::new(1600, 973));
        assert_eq!(position, PhysicalPosition::new(151, 0));
    }

    #[test]
    fn a_window_that_fits_keeps_its_size_and_is_centered_on_its_own_screen() {
        // A second screen to the left, with its taskbar along the top.
        let (position, size) = fitted(&area(-2560, 48, 2560, 1392), PhysicalSize::new(1280, 800), PhysicalSize::new(16, 39));
        assert_eq!(size, PhysicalSize::new(1280, 800));
        assert_eq!(position, PhysicalPosition::new(-1928, 324));
    }

    #[test]
    fn a_window_with_no_room_starts_at_the_top_left() {
        let (position, size) = fitted(&area(10, 20, 10, 10), PhysicalSize::new(1280, 800), PhysicalSize::new(16, 39));
        assert_eq!((position, size), (PhysicalPosition::new(10, 20), PhysicalSize::new(0, 0)));
    }

    #[test]
    fn a_window_left_on_an_unplugged_screen_cannot_be_seen() {
        let screen = area(0, 0, 1920, 1020);
        // Maximized on a screen to the left: its edge hangs over this one.
        assert!(!overlaps(&screen, PhysicalPosition::new(-1928, -8), PhysicalSize::new(1936, 1036)));
        assert!(overlaps(&screen, PhysicalPosition::new(-8, -8), PhysicalSize::new(1936, 1036)));
        // Dragged most of the way off the screen, it is still where it was put.
        assert!(overlaps(&screen, PhysicalPosition::new(-1200, 300), PhysicalSize::new(1296, 839)));
    }

    #[test]
    fn only_the_windows_that_are_due_are_taken() {
        let first = Instant::now();
        let second = first + Duration::from_secs(5);
        let mut away = HashMap::from([("tray", first), ("blocked", second)]);
        assert!(take_due(&mut away, first - Duration::from_millis(1)).is_empty());
        assert_eq!(take_due(&mut away, first), ["tray"]);
        assert_eq!(away, HashMap::from([("blocked", second)]));
    }

    #[test]
    fn the_browser_arguments_keep_what_wry_turns_off() {
        let args: Vec<&str> = BROWSER_ARGS.split(' ').collect();
        assert_eq!(args, ["--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection", "--renderer-process-limit=2"]);
    }
}
