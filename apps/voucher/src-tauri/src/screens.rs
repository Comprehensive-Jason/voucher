//! Voucher's windows: the main one, the tray pop-up, and the "Steam is
//! paused" one. Each is a WebView2, and even one hidden window keeps eight
//! browser processes and over 100 MB in memory. So a window is made when
//! it's asked for, hidden when it's dismissed, and destroyed a minute later,
//! and Voucher in the tray has none.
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

enum Ask {
    /// The main window, at a route if given.
    Main(Option<String>),
    /// The tray pop-up, shown or hidden by a click on the icon.
    Tray { icon: PhysicalPosition<f64>, clicked: Instant },
    /// The blocked window, about this program or site.
    Blocked { query: String },
    /// A window was hidden.
    Dismissed(&'static str),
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
        let _ = window.hide();
        ask(Ask::Dismissed(label));
    }
}

/// Starts the windows' thread. Until then, asking for one does nothing.
pub fn start(app: AppHandle) {
    let (asks, asked) = mpsc::channel();
    if ASKS.set(asks).is_ok() {
        let screens = Screens { app, dismissed: HashMap::new(), main_was: None, tray_shown: None };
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
    /// The hidden windows, and when each was dismissed.
    dismissed: HashMap<&'static str, Instant>,
    main_was: Option<Was>,
    /// When the tray pop-up last appeared.
    tray_shown: Option<Instant>,
}

impl Screens {
    fn run(mut self, asked: Receiver<Ask>) {
        loop {
            let ask = match self.dismissed.values().min() {
                Some(at) => match asked.recv_timeout((*at + KEEP).saturating_duration_since(Instant::now())) {
                    Ok(ask) => ask,
                    Err(RecvTimeoutError::Timeout) => {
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
                Ask::Main(route) => self.main(route),
                Ask::Tray { icon, clicked } => self.tray(icon, clicked),
                Ask::Blocked { query } => self.blocked(&query),
                Ask::Dismissed(label) => {
                    self.dismissed.insert(label, Instant::now());
                    Ok(())
                }
            };
            if let Err(e) = shown {
                eprintln!("voucher: couldn't show a window: {e}");
            }
        }
    }

    fn main(&mut self, route: Option<String>) -> tauri::Result<()> {
        self.dismissed.remove("main");
        let main = match self.app.get_webview_window("main") {
            Some(main) => {
                if let Some(route) = route {
                    let _ = main.eval(format!("window.location.assign({})", json!(route)));
                }
                main
            }
            None => self.make_main(route)?,
        };
        main.show()?;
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
        let main = WebviewWindowBuilder::from_config(&self.app, &config)?.build()?;
        // Closing it keeps Voucher running in the tray.
        let app = self.app.clone();
        main.on_window_event(move |event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                dismiss(&app, "main");
            }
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
        let existing = self.app.get_webview_window("tray");
        if let Some(tray) = existing.as_ref().filter(|tray| tray.is_visible().unwrap_or(false)) {
            tray.hide()?;
            self.dismissed.insert("tray", Instant::now());
            return Ok(());
        }
        // Taken, so only the click that closed it is swallowed, not a quick reopen after.
        let hidden = TRAY_HIDDEN_AT.lock().unwrap().take();
        if hidden.is_some_and(|at| clicked.saturating_duration_since(at) < Duration::from_millis(500)) {
            return Ok(());
        }
        self.dismissed.remove("tray");
        let tray = match existing {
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
        self.dismissed.remove("blocked");
        let route = format!("/pc-blocked?{query}");
        if let Some(blocked) = self.app.get_webview_window("blocked") {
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
            .build()?;
        Ok(())
    }

    /// Destroys every window dismissed more than `KEEP` ago.
    fn destroy_dismissed(&mut self) {
        let due: Vec<&'static str> = self.dismissed.iter().filter(|(_, at)| at.elapsed() >= KEEP).map(|(label, _)| *label).collect();
        for label in due {
            self.dismissed.remove(label);
            let Some(window) = self.app.get_webview_window(label) else { continue };
            if window.is_visible().unwrap_or(true) {
                continue;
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
    }

    /// Shown until the page is drawn.
    fn background(&self) -> Color {
        self.app.config().app.windows[0].background_color.unwrap_or(Color(0, 0, 0, 255))
    }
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
}
