//! Voucher's windows: the main one, the tray pop-up, and the "Steam is
//! paused" one. Each is a WebView2, and even one hidden window keeps eight
//! browser processes and over 100 MB in memory. So a window is made when
//! it's asked for, hidden when it's dismissed, and destroyed a minute later,
//! and Voucher in the tray has none. A window that is hidden or minimized has
//! its page suspended meanwhile, and gives most of its memory back.
//!
//! One thread makes, shows, and destroys them all, in the order asked. The
//! event loop and the interface's commands only ask, so they never wait for
//! a window (which on Windows would lock up the event loop, since it is what
//! makes them), and a window can't be destroyed while it is being shown.

use std::{
    collections::HashMap,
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

/// How long a dismissed window is kept, so opening it again soon is instant.
const KEEP: Duration = Duration::from_secs(60);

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

/// Hides a window now; it is destroyed soon after unless it's shown again.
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
        let screens = Screens { app, away: HashMap::new(), dismissed: HashMap::new(), main_was: None, tray_shown: None };
        thread::spawn(move || screens.run(asked));
    }
}

/// When the tray pop-up last hid for losing focus. Clicking the tray icon
/// takes focus from it before the click arrives, so a click just after is
/// the one that closed it, and leaves it closed.
static TRAY_HIDDEN_AT: Mutex<Option<Instant>> = Mutex::new(None);

/// How the main window was when it was destroyed, to come back the same.
struct Was {
    route: Option<String>,
    /// None if it was minimized. If maximized, just which screen it was on.
    position: Option<PhysicalPosition<i32>>,
    size: Option<PhysicalSize<u32>>,
    maximized: bool,
}

struct Screens {
    app: AppHandle,
    /// The hidden or minimized windows still to be suspended, and when to.
    away: HashMap<&'static str, Instant>,
    /// The hidden windows, and when to destroy each.
    dismissed: HashMap<&'static str, Instant>,
    main_was: Option<Was>,
    /// When the tray pop-up last appeared.
    tray_shown: Option<Instant>,
}

impl Screens {
    fn run(mut self, asked: Receiver<Ask>) {
        loop {
            let ask = match next_due(&self.away, &self.dismissed) {
                Some(at) => match asked.recv_timeout(at.saturating_duration_since(Instant::now())) {
                    Ok(ask) => ask,
                    Err(RecvTimeoutError::Timeout) => {
                        self.suspend_settled();
                        self.destroy_dismissed();
                        continue;
                    }
                    Err(RecvTimeoutError::Disconnected) => return,
                },
                None => match asked.recv() {
                    Ok(ask) => ask,
                    Err(_) => return,
                },
            };
            let shown = match ask {
                Ask::Main(route) => self.main(route).map(|()| {
                    // The pop-up that opened it isn't needed again soon, but
                    // may still be sending the tear made just before.
                    if let Some(due) = self.dismissed.get_mut("tray") {
                        *due = (*due).min(Instant::now() + SETTLE);
                    }
                }),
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
                    Ok(())
                }
            };
            if let Err(e) = shown {
                eprintln!("voucher: couldn't show a window: {e}");
            }
        }
    }

    /// Notes that a window was hidden, unless it is already gone: losing
    /// focus can hide the pop-up again just as it's destroyed.
    fn put_away(&mut self, label: &'static str) {
        if self.app.get_webview_window(label).is_some() {
            let now = Instant::now();
            self.away.insert(label, now + SETTLE);
            self.dismissed.insert(label, now + KEEP);
        }
    }

    /// A window about to be shown again, its page running. Before anything
    /// else is asked of it, a new route included.
    fn bring_back(&mut self, label: &'static str) -> Option<WebviewWindow> {
        self.away.remove(label);
        self.dismissed.remove(label);
        let window = self.app.get_webview_window(label)?;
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
        main.set_focus()
    }

    fn make_main(&mut self, route: Option<String>) -> tauri::Result<WebviewWindow> {
        let was = self.main_was.take();
        let mut config = self.app.config().app.windows[0].clone();
        config.visible = false;
        if let Some(route) = route.or_else(|| was.as_ref().and_then(|w| w.route.clone())) {
            config.url = app_url(route);
        }
        let main = WebviewWindowBuilder::from_config(&self.app, &config)?.additional_browser_args(BROWSER_ARGS).build()?;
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
                if !now {
                    memory::wake(&main);
                }
                // Asked once each way, not on every step of a resize.
                if now != was {
                    ask(if now { Ask::Minimized } else { Ask::Restored });
                }
            }
            _ => {}
        });
        // Unless the screen it was on is gone.
        let position = was.as_ref().and_then(|was| was.position).filter(|position| self.on_a_screen(*position));
        if let Some(position) = position {
            // Placed first: a screen's scaling changes the size.
            let _ = main.set_position(position);
        }
        match was.as_ref().and_then(|was| was.size).filter(|_| position.is_some()) {
            Some(size) => {
                let _ = main.set_size(size);
            }
            None => fit(&main),
        }
        // Fitted first, for when it's restored.
        if was.is_some_and(|was| was.maximized) {
            let _ = main.maximize();
        }
        Ok(main)
    }

    fn on_a_screen(&self, position: PhysicalPosition<i32>) -> bool {
        let Ok(screens) = self.app.available_monitors() else {
            return false;
        };
        screens.iter().any(|screen| {
            let (from, size) = (screen.position(), screen.size());
            (from.x..from.x + size.width as i32).contains(&(position.x + 100))
                && (from.y..from.y + size.height as i32).contains(&(position.y + 10))
        })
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
            return blocked.set_focus();
        }
        WebviewWindowBuilder::new(&self.app, "blocked", app_url(route))
            .title("Voucher")
            .inner_size(440.0, 460.0)
            .resizable(false)
            .always_on_top(true)
            .center()
            .focused(true)
            .background_color(self.background())
            .additional_browser_args(BROWSER_ARGS)
            .build()?;
        Ok(())
    }

    /// Suspends every hidden or minimized window that is due.
    fn suspend_settled(&mut self) {
        for label in take_due(&mut self.away, Instant::now()) {
            if let Some(window) = self.app.get_webview_window(label) {
                memory::suspend(&window);
            }
        }
    }

    /// Destroys every dismissed window that is due.
    fn destroy_dismissed(&mut self) {
        for label in take_due(&mut self.dismissed, Instant::now()) {
            self.destroy(label);
        }
    }

    /// Destroys a window, unless it is showing.
    fn destroy(&mut self, label: &'static str) {
        self.away.remove(label);
        self.dismissed.remove(label);
        let Some(window) = self.app.get_webview_window(label) else { return };
        if window.is_visible().unwrap_or(true) {
            return;
        }
        if label == "main" {
            self.main_was = Some(was(&window));
        }
        let _ = window.destroy();
        // The event loop does it; until then, asking for the window
        // again would find this one.
        let asked = Instant::now();
        while self.app.get_webview_window(label).is_some() && asked.elapsed() < Duration::from_secs(5) {
            thread::sleep(Duration::from_millis(10));
        }
    }

    /// Shown until the page is drawn.
    fn background(&self) -> Color {
        self.app.config().app.windows[0].background_color.unwrap_or(Color(0, 0, 0, 255))
    }
}

/// When a window is next due to be suspended or destroyed, if any is.
fn next_due(away: &HashMap<&'static str, Instant>, dismissed: &HashMap<&'static str, Instant>) -> Option<Instant> {
    away.values().chain(dismissed.values()).min().copied()
}

/// Takes out the windows due by `now`.
fn take_due(windows: &mut HashMap<&'static str, Instant>, now: Instant) -> Vec<&'static str> {
    let due: Vec<&'static str> = windows.iter().filter(|(_, at)| **at <= now).map(|(label, _)| *label).collect();
    for label in &due {
        windows.remove(label);
    }
    due
}

/// Centers a new window in the part of its screen the taskbar leaves free,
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

fn app_url(route: String) -> WebviewUrl {
    WebviewUrl::App(PathBuf::from(route))
}

fn was(main: &WebviewWindow) -> Was {
    let maximized = main.is_maximized().unwrap_or(false);
    let route = main.url().ok().map(|url| match url.query() {
        Some(query) => format!("{}?{query}", url.path()),
        None => url.path().to_string(),
    });
    let (position, size) = if maximized {
        (main.current_monitor().ok().flatten().map(|screen| *screen.position()), None)
    } else if main.is_minimized().unwrap_or(false) {
        (None, None)
    } else {
        (main.outer_position().ok(), main.inner_size().ok())
    };
    Was { route, position, size, maximized }
}

/// Suspending a window's page and waking it. WebView2 lets a page be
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
            COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC, ICoreWebView2_3, ICoreWebView2_19, ICoreWebView2Controller,
        },
        TrySuspendCompletedHandler,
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
    fn a_window_is_suspended_before_it_is_destroyed() {
        let hidden = Instant::now();
        let mut away = HashMap::from([("main", hidden + SETTLE)]);
        let mut dismissed = HashMap::from([("main", hidden + KEEP)]);
        assert_eq!(next_due(&away, &dismissed), Some(hidden + SETTLE));
        assert_eq!(take_due(&mut away, hidden + SETTLE), ["main"]);
        assert!(take_due(&mut dismissed, hidden + SETTLE).is_empty());
        assert_eq!(next_due(&away, &dismissed), Some(hidden + KEEP));
        assert_eq!(take_due(&mut dismissed, hidden + KEEP), ["main"]);
        assert_eq!(next_due(&away, &dismissed), None);
    }

    #[test]
    fn only_the_windows_that_are_due_are_taken() {
        let first = Instant::now();
        let second = first + Duration::from_secs(5);
        let mut dismissed = HashMap::from([("tray", first), ("blocked", second)]);
        assert!(take_due(&mut dismissed, first - Duration::from_millis(1)).is_empty());
        assert_eq!(take_due(&mut dismissed, first), ["tray"]);
        assert_eq!(next_due(&HashMap::new(), &dismissed), Some(second));
    }

    #[test]
    fn the_browser_arguments_keep_what_wry_turns_off() {
        let args: Vec<&str> = BROWSER_ARGS.split(' ').collect();
        assert_eq!(args, ["--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection", "--renderer-process-limit=2"]);
    }
}
