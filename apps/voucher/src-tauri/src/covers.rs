//! Covers blocked sites inside other programs. A program built on Chromium
//! (T3 Code, Discord) can show any website, and reads no browser policy, so
//! the guard's blocklist doesn't reach it (ADR 0027).
//!
//! UI Automation gives each page's address and place on the screen. Voucher
//! lays a panel of its own over a page on a blocked site, moves it along with
//! the window, and mutes the program meanwhile. The rest of the program
//! stays usable. Browsers have their policy, and Obsidian's web viewers are
//! closed instead (`obsidian`).

// Only Windows has pages to cover.
#![cfg_attr(not(windows), allow(dead_code))]

use std::{
    collections::{BTreeSet, HashMap},
    fs,
    path::PathBuf,
};

/// Whether an address is a site's video player, made to be shown inside
/// other pages. Left alone, as the players in Obsidian's notes are.
fn is_player(address: &str) -> bool {
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let first = path.split(['/', '?', '#']).next().unwrap_or("");
    host.starts_with("player.") || host.starts_with("embed.") || first == "embed"
}

/// Counts each program's page processes (`--type=renderer`), from every
/// process's name and arguments.
fn page_processes<'a, A: IntoIterator<Item = &'a str>>(processes: impl IntoIterator<Item = (String, A)>) -> HashMap<String, usize> {
    let mut counts = HashMap::new();
    for (name, args) in processes {
        // Windows can hand a command line over as one piece.
        if args.into_iter().flat_map(str::split_whitespace).any(|arg| arg == "--type=renderer") {
            *counts.entry(name.to_lowercase()).or_default() += 1;
        }
    }
    counts
}

/// A place on the screen, in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Area {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl Area {
    /// The part of this area inside `other`, if any.
    fn within(self, other: Area) -> Option<Area> {
        let area = Area {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        };
        (area.left < area.right && area.top < area.bottom).then_some(area)
    }

    /// Where this area is once the window it is in went `from` there `to` here.
    fn moved(self, from: Area, to: Area) -> Area {
        let (x, y) = (to.left - from.left, to.top - from.top);
        Area { left: self.left + x, top: self.top + y, right: self.right + x, bottom: self.bottom + y }
    }
}

/// What a program's sound on one output needs now.
#[derive(Debug, PartialEq)]
enum Sound {
    Mute,
    Unmute,
    Leave,
}

/// The programs Voucher muted, each with the output it was muted on, until it
/// has unmuted them. Windows remembers a program's mute after it stops
/// playing, and even after it closes, so this is kept in a file: a program
/// must not stay silent because Voucher was closed first.
struct Muted {
    owed: BTreeSet<String>,
    file: Option<PathBuf>,
}

impl Muted {
    fn load(file: Option<PathBuf>) -> Self {
        let owed = file.as_deref().and_then(|f| fs::read_to_string(f).ok()).and_then(|t| serde_json::from_str(&t).ok());
        Muted { owed: owed.unwrap_or_default(), file }
    }

    fn save(&self) {
        let Some(file) = &self.file else { return };
        if self.owed.is_empty() {
            let _ = fs::remove_file(file);
            return;
        }
        if let Some(dir) = file.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let _ = fs::write(file, serde_json::to_string(&self.owed).expect("serializes"));
    }

    /// What to do with a program's sound. One muted by hand is left alone,
    /// now and after.
    fn sound(&self, key: &str, covered: bool, muted: bool) -> Sound {
        match (covered, muted) {
            (true, false) => Sound::Mute,
            (false, _) if self.owed.contains(key) => Sound::Unmute,
            _ => Sound::Leave,
        }
    }
}

#[cfg(windows)]
pub use panels::{set, start, stop};

#[cfg(not(windows))]
pub fn set(_on: bool, _blocked: &[String], _allowed: &[String]) {}

#[cfg(not(windows))]
pub fn start(_file: Option<PathBuf>) {}

#[cfg(not(windows))]
pub fn stop() {}

#[cfg(windows)]
mod panels {
    use std::{
        ffi::c_void,
        sync::Mutex,
        thread,
        time::{Duration, Instant},
    };

    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    use windows::{
        Win32::{
            Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
            Graphics::{
                Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute},
                Gdi::{
                    BeginPaint, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, CreatePen, CreateSolidBrush, DEFAULT_CHARSET,
                    DRAW_TEXT_FORMAT, DT_CALCRECT, DT_CENTER, DT_NOPREFIX, DT_WORDBREAK, DeleteObject, DrawTextW, EndPaint,
                    FW_NORMAL, FW_SEMIBOLD, FillRect, HDC, InvalidateRect, OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID, Polyline,
                    RoundRect, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
                },
            },
            Media::Audio::{
                DEVICE_STATE_ACTIVE, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator, ISimpleAudioVolume,
                MMDeviceEnumerator, eRender,
            },
            System::Com::{CLSCTX_ALL, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree},
            UI::{
                Accessibility::{
                    IUIAutomation, IUIAutomationElement, IUIAutomationValuePattern, TreeScope_Descendants, UIA_ControlTypePropertyId,
                    UIA_DocumentControlTypeId, UIA_ValuePatternId,
                },
                HiDpi::GetDpiForWindow,
                WindowsAndMessaging::{
                    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GW_HWNDPREV, GWL_EXSTYLE, GetClassNameW, GetClientRect,
                    GetWindow, GetWindowLongW, GetWindowRect, GetWindowTextW, HWND_NOTOPMOST, HWND_TOP, HWND_TOPMOST, IDC_HAND,
                    IsIconic, IsWindowVisible, LoadCursorW, MA_NOACTIVATE, MSG, MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW,
                    QS_ALLINPUT, RegisterClassW, SET_WINDOW_POS_FLAGS, SW_HIDE, SWP_NOACTIVATE, SWP_NOZORDER, SWP_SHOWWINDOW,
                    SetWindowPos, SetWindowTextW, ShowWindow, WM_ERASEBKGND, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_PAINT, WNDCLASSW,
                    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
                },
            },
        },
        core::{HSTRING, Interface, PCWSTR, Result, w},
    };

    use super::*;
    use crate::sites::{self, Retried};

    /// How often windows are looked through for blocked pages.
    const LOOK_EVERY: Duration = Duration::from_secs(1);
    /// How often a panel is put back over its page while there is one.
    const FOLLOW_EVERY: Duration = Duration::from_millis(16);
    /// How often a covered page is asked where it is: its window's own place
    /// is cheap to read, but a sidebar can be dragged inside it.
    const ASK_EVERY: Duration = Duration::from_millis(150);
    /// How often to try UI Automation again after making it failed.
    const MAKE_AGAIN: Duration = Duration::from_secs(5);
    const OBSIDIAN: &str = "obsidian.exe";
    const CLASS: PCWSTR = w!("VoucherCover");
    const PAUSED: &str = " is paused";

    // theme.css: --ground, --ink, --muted, --voucher, and --voucher-on, as 0xBBGGRR.
    const GROUND: COLORREF = COLORREF(0x110f0e);
    const INK: COLORREF = COLORREF(0xf0f2f2);
    const MUTED: COLORREF = COLORREF(0xada8a3);
    const VOUCHER: COLORREF = COLORREF(0x84dc3d);
    const VOUCHER_ON: COLORREF = COLORREF(0x0d1707);

    struct Rules {
        on: bool,
        blocked: Vec<String>,
        allowed: Vec<String>,
    }

    static RULES: Mutex<Rules> = Mutex::new(Rules { on: false, blocked: Vec::new(), allowed: Vec::new() });
    /// Taken for each round of muting; `stop` takes it last and keeps it.
    static SOUNDS: Mutex<Option<Muted>> = Mutex::new(None);

    /// Which sites to cover, and whether to at all (not during an Unlock).
    pub fn set(on: bool, blocked: &[String], allowed: &[String]) {
        let mut rules = RULES.lock().unwrap();
        rules.on = on;
        if rules.blocked != blocked || rules.allowed != allowed {
            (rules.blocked, rules.allowed) = (blocked.to_vec(), allowed.to_vec());
        }
    }

    /// Starts covering, keeping the programs it mutes in `file`.
    pub fn start(file: Option<PathBuf>) {
        *SOUNDS.lock().unwrap() = Some(Muted::load(file));
        thread::spawn(run);
    }

    /// Voucher is closing: unmutes what it muted. Any it can't stay in the
    /// file, for the next start.
    pub fn stop() {
        // A thread of its own: the caller's may have started COM differently.
        let _ = thread::spawn(|| {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            if let Some(mut muted) = SOUNDS.lock().unwrap().take() {
                let _ = keep_quiet(&mut muted, &BTreeSet::new());
            }
        })
        .join();
    }

    /// A page on a blocked site, in a window of `program`.
    struct Page {
        window: HWND,
        program: String,
        site: String,
        element: IUIAutomationElement,
        area: Area,
    }

    /// A panel over a page.
    struct Cover {
        page: Page,
        panel: HWND,
        /// Where the page's window was when the page was last asked where it is.
        window_was: Area,
        asked: Instant,
    }

    impl Drop for Cover {
        fn drop(&mut self) {
            let _ = unsafe { DestroyWindow(self.panel) };
        }
    }

    fn run() {
        // UI Automation is COM; this thread is its own apartment. The panels
        // are never owned by the windows they cover: UI Automation would then
        // find them inside those windows, and wait on this very thread.
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let class = WNDCLASSW {
            lpfnWndProc: Some(panel_proc),
            hCursor: unsafe { LoadCursorW(None, IDC_HAND) }.unwrap_or_default(),
            lpszClassName: CLASS,
            ..Default::default()
        };
        unsafe { RegisterClassW(&class) };
        let mut finder = Finder { automation: Retried::default(), processes: System::new() };
        let mut covers: Vec<Cover> = Vec::new();
        let mut looked: Option<Instant> = None;
        loop {
            let wait = if covers.is_empty() { LOOK_EVERY } else { FOLLOW_EVERY };
            unsafe { MsgWaitForMultipleObjects(None, false, wait.as_millis() as u32, QS_ALLINPUT) };
            let mut message = MSG::default();
            while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
                unsafe { DispatchMessageW(&message) };
            }
            let (on, blocked, allowed) = {
                let rules = RULES.lock().unwrap();
                (rules.on, rules.blocked.clone(), rules.allowed.clone())
            };
            if !on {
                covers.clear();
            }
            if looked.is_none_or(|at| at.elapsed() >= LOOK_EVERY) {
                if on {
                    let pages = finder.pages(|host| sites::blocking(host, &blocked, &allowed));
                    cover(&mut covers, pages);
                }
                let programs = covers.iter().map(|c| c.page.program.clone()).collect();
                if let Some(muted) = SOUNDS.lock().unwrap().as_mut() {
                    let _ = keep_quiet(muted, &programs);
                }
                looked = Some(Instant::now());
            }
            for cover in &mut covers {
                cover.follow();
            }
        }
    }

    /// Finds the pages on blocked sites in other programs' windows.
    struct Finder {
        automation: Retried<IUIAutomation>,
        /// Kept, so each process's arguments are read only once.
        processes: System,
    }

    impl Finder {
        fn pages(&mut self, blocking: impl Fn(&str) -> Option<String>) -> Vec<Page> {
            let windows: Vec<(HWND, String)> = sites::chromium_windows()
                .into_iter()
                .filter_map(|w| Some((w, sites::program_of_window(w.0 as isize)?)))
                .filter(|(_, p)| p != OBSIDIAN && !sites::BROWSERS.contains(&p.as_str()))
                .collect();
            if windows.is_empty() {
                return Vec::new();
            }
            // Being read makes Chromium do extra work on every change, so a
            // program is read only while it has more than one page process: its
            // own interface takes one, and a website gets another.
            let arguments = ProcessRefreshKind::nothing().with_cmd(UpdateKind::OnlyIfNotSet);
            self.processes.refresh_processes_specifics(ProcessesToUpdate::All, true, arguments);
            let counts = page_processes(
                self.processes.processes().values().map(|p| (p.name().to_string_lossy().into_owned(), p.cmd().iter().filter_map(|a| a.to_str()))),
            );
            let mut found = Vec::new();
            for (window, program) in windows {
                if counts.get(&program).is_none_or(|&n| n < 2) {
                    continue;
                }
                let Some(automation) = self.automation.get(Instant::now(), MAKE_AGAIN, || sites::automation().ok()) else {
                    break;
                };
                // An error is a window that changed while it was read: the
                // next look reads it again.
                let _ = pages_in(automation, window, &program, &blocking, &mut found);
            }
            found
        }
    }

    fn pages_in(
        automation: &IUIAutomation,
        window: HWND,
        program: &str,
        blocking: impl Fn(&str) -> Option<String>,
        found: &mut Vec<Page>,
    ) -> Result<()> {
        unsafe {
            let document = automation.CreatePropertyCondition(UIA_ControlTypePropertyId, &UIA_DocumentControlTypeId.0.into())?;
            let pages = automation.ElementFromHandle(window)?.FindAll(TreeScope_Descendants, &document)?;
            for i in 0..pages.Length()? {
                let element = pages.GetElement(i)?;
                let Ok(value) = element.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId) else { continue };
                let address = value.CurrentValue()?.to_string();
                if is_player(&address) {
                    continue;
                }
                let Some(site) = sites::host_of(&address).and_then(|host| blocking(&host)) else { continue };
                let area = area(element.CurrentBoundingRectangle()?);
                // A page out of sight takes no room.
                if area.left < area.right && area.top < area.bottom {
                    found.push(Page { window, program: program.into(), site, element, area });
                }
            }
        }
        Ok(())
    }

    /// Lays a panel over each page, keeping those already there.
    fn cover(covers: &mut Vec<Cover>, pages: Vec<Page>) {
        let mut before = std::mem::take(covers);
        for page in pages {
            let Some(window_was) = window_area(page.window) else { continue };
            let asked = Instant::now();
            if let Some(i) = before.iter().position(|c| c.page.window == page.window) {
                let mut cover = before.remove(i);
                if cover.page.site != page.site {
                    label(cover.panel, &page.site);
                }
                (cover.page, cover.window_was, cover.asked) = (page, window_was, asked);
                covers.push(cover);
            } else if let Ok(panel) = new_panel() {
                label(panel, &page.site);
                covers.push(Cover { page, panel, window_was, asked });
            }
        }
    }

    fn new_panel() -> Result<HWND> {
        unsafe {
            CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, CLASS, None, WS_POPUP, 0, 0, 0, 0, None, None, None, None)
        }
    }

    /// The panel's title is what it draws, and what a screen reader reads.
    fn label(panel: HWND, site: &str) {
        unsafe {
            let _ = SetWindowTextW(panel, &HSTRING::from(format!("{site}{PAUSED}")));
            let _ = InvalidateRect(Some(panel), None, false);
        }
    }

    impl Cover {
        /// Puts the panel over the page, where it is now.
        fn follow(&mut self) {
            let window = self.page.window;
            let Some(now) = window_area(window) else { return self.hide() };
            if self.asked.elapsed() >= ASK_EVERY {
                // Gone, or its program is busy: the next look finds out.
                if let Ok(rect) = unsafe { self.page.element.CurrentBoundingRectangle() } {
                    (self.page.area, self.window_was) = (area(rect), now);
                }
                self.asked = Instant::now();
            }
            let shown = unsafe { IsWindowVisible(window).as_bool() && !IsIconic(window).as_bool() } && !cloaked(window);
            let Some(area) = self.page.area.moved(self.window_was, now).within(frame(window).unwrap_or(now)).filter(|_| shown) else {
                return self.hide();
            };
            // Just above its window, so whatever is over that is over this too.
            let (after, stay) = match above(window, self.panel) {
                Above::Panel => (None, SWP_NOZORDER),
                Above::Window(other) => (Some(other), SET_WINDOW_POS_FLAGS(0)),
                Above::Nothing => (Some(top_of(window, self.panel)), SET_WINDOW_POS_FLAGS(0)),
            };
            let resized = window_area(self.panel).is_none_or(|was| was != area);
            if stay == SWP_NOZORDER && !resized && unsafe { IsWindowVisible(self.panel) }.as_bool() {
                return;
            }
            let (width, height) = (area.right - area.left, area.bottom - area.top);
            unsafe {
                let _ = SetWindowPos(self.panel, after, area.left, area.top, width, height, SWP_NOACTIVATE | SWP_SHOWWINDOW | stay);
                if resized {
                    let _ = InvalidateRect(Some(self.panel), None, false);
                }
            }
        }

        fn hide(&self) {
            let _ = unsafe { ShowWindow(self.panel, SW_HIDE) };
        }
    }

    enum Above {
        /// The panel, with nothing between but other panels.
        Panel,
        Window(HWND),
        /// Nothing a panel can be put behind.
        Nothing,
    }

    /// What is just above a window.
    fn above(window: HWND, panel: HWND) -> Above {
        let mut next = window;
        while let Ok(over) = unsafe { GetWindow(next, GW_HWNDPREV) } {
            if over == panel {
                return Above::Panel;
            }
            if !is_panel(over) {
                // Behind an always-on-top window it would be always on top too.
                return if is_topmost(over) && !is_topmost(window) { Above::Nothing } else { Above::Window(over) };
            }
            next = over;
        }
        Above::Nothing
    }

    fn top_of(window: HWND, panel: HWND) -> HWND {
        match (is_topmost(window), is_topmost(panel)) {
            (true, _) => HWND_TOPMOST,
            (false, true) => HWND_NOTOPMOST,
            (false, false) => HWND_TOP,
        }
    }

    fn is_topmost(window: HWND) -> bool {
        let style = unsafe { GetWindowLongW(window, GWL_EXSTYLE) } as u32;
        style & WS_EX_TOPMOST.0 != 0
    }

    fn is_panel(window: HWND) -> bool {
        let mut class = [0u16; 32];
        let len = unsafe { GetClassNameW(window, &mut class) } as usize;
        class[..len] == *unsafe { CLASS.as_wide() }
    }

    /// On another virtual desktop, or otherwise kept off the screen by Windows.
    fn cloaked(window: HWND) -> bool {
        let mut cloaked = 0u32;
        let read = unsafe { DwmGetWindowAttribute(window, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut c_void, size_of::<u32>() as u32) };
        read.is_ok() && cloaked != 0
    }

    fn area(rect: RECT) -> Area {
        Area { left: rect.left, top: rect.top, right: rect.right, bottom: rect.bottom }
    }

    fn window_area(window: HWND) -> Option<Area> {
        let mut rect = RECT::default();
        unsafe { GetWindowRect(window, &mut rect) }.ok()?;
        Some(area(rect))
    }

    /// The part of a window that shows: its own area has invisible borders.
    fn frame(window: HWND) -> Option<Area> {
        let mut rect = RECT::default();
        let size = size_of::<RECT>() as u32;
        unsafe { DwmGetWindowAttribute(window, DWMWA_EXTENDED_FRAME_BOUNDS, &mut rect as *mut RECT as *mut c_void, size) }.ok()?;
        Some(area(rect))
    }

    unsafe extern "system" fn panel_proc(panel: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        match message {
            WM_PAINT => {
                paint(panel);
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            // The program keeps the keyboard.
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            WM_LBUTTONUP => {
                let title = title(panel);
                crate::desktop::explain_site(title.strip_suffix(PAUSED).unwrap_or(&title));
                LRESULT(0)
            }
            _ => unsafe { DefWindowProcW(panel, message, wparam, lparam) },
        }
    }

    fn title(panel: HWND) -> String {
        let mut buffer = [0u16; 300];
        let len = unsafe { GetWindowTextW(panel, &mut buffer) } as usize;
        String::from_utf16_lossy(&buffer[..len])
    }

    /// The Voucher, "youtube.com is paused", and what a click does, in the middle.
    fn paint(panel: HWND) {
        unsafe {
            let mut painting = PAINTSTRUCT::default();
            let dc = BeginPaint(panel, &mut painting);
            let mut all = RECT::default();
            let _ = GetClientRect(panel, &mut all);
            let ground = CreateSolidBrush(GROUND);
            FillRect(dc, &all, ground);
            let _ = DeleteObject(ground.into());
            SetBkMode(dc, TRANSPARENT);

            let px = |n: i32| n * GetDpiForWindow(panel).max(96) as i32 / 96;
            let (width, height) = (all.right, all.bottom);
            let text_width = (width - px(32)).max(0);
            let title_size = px(22).min(width / 13).max(px(11));
            let texts = [(title(panel), title_size, FW_SEMIBOLD.0, INK), ("Click to open it with a Voucher".into(), px(14), FW_NORMAL.0, MUTED)];
            let heights = texts.each_ref().map(|(text, size, weight, _)| {
                let mut measured = RECT { right: text_width, ..Default::default() };
                draw(dc, text, *size, *weight as i32, INK, &mut measured, DT_CALCRECT);
                measured.bottom
            });
            let (mark, gap) = (px(40), px(12));
            let mut y = (height - (mark + gap + heights[0] + px(6) + heights[1])) / 2;
            // Too small for the mark: the words alone.
            if y >= 0 {
                draw_mark(dc, (width - mark) / 2, y, mark);
            } else {
                y = (height - (heights[0] + px(6) + heights[1])) / 2 - mark - gap;
            }
            y += mark + gap;
            for ((text, size, weight, color), tall) in texts.iter().zip(heights) {
                let mut place = RECT { left: (width - text_width) / 2, top: y, right: (width + text_width) / 2, bottom: y + tall };
                draw(dc, text, *size, *weight as i32, *color, &mut place, DRAW_TEXT_FORMAT(0));
                y += tall + px(6);
            }
            let _ = EndPaint(panel, &painting);
        }
    }

    unsafe fn draw(dc: HDC, text: &str, size: i32, weight: i32, color: COLORREF, place: &mut RECT, how: DRAW_TEXT_FORMAT) {
        unsafe {
            let font = CreateFontW(
                -size, 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI"),
            );
            let before = SelectObject(dc, font.into());
            SetTextColor(dc, color);
            DrawTextW(dc, &mut text.encode_utf16().collect::<Vec<_>>(), place, DT_CENTER | DT_WORDBREAK | DT_NOPREFIX | how);
            SelectObject(dc, before);
            let _ = DeleteObject(font.into());
        }
    }

    /// The Voucher mark, as the blocked window draws it (a 24 by 22 drawing).
    unsafe fn draw_mark(dc: HDC, left: i32, top: i32, size: i32) {
        let at = |x: f32, y: f32| POINT { x: left + (x * size as f32 / 24.0) as i32, y: top + (y * size as f32 / 24.0) as i32 };
        unsafe {
            let shape = |color: COLORREF, from: (f32, f32), to: (f32, f32), round: f32| {
                let (brush, pen) = (CreateSolidBrush(color), CreatePen(PS_SOLID, 1, color));
                let (old_brush, old_pen) = (SelectObject(dc, brush.into()), SelectObject(dc, pen.into()));
                let (a, b, r) = (at(from.0, from.1), at(to.0, to.1), (round * size as f32 / 12.0) as i32);
                let _ = RoundRect(dc, a.x, a.y, b.x, b.y, r, r);
                SelectObject(dc, old_brush);
                SelectObject(dc, old_pen);
                let _ = DeleteObject(brush.into());
                let _ = DeleteObject(pen.into());
            };
            shape(VOUCHER, (3.0, 4.0), (21.0, 18.0), 2.0);
            // The notches at its sides.
            shape(GROUND, (1.0, 8.0), (5.0, 12.0), 2.0);
            shape(GROUND, (19.0, 8.0), (23.0, 12.0), 2.0);
            let pen = CreatePen(PS_SOLID, (size / 10).max(1), VOUCHER_ON);
            let before = SelectObject(dc, pen.into());
            let _ = Polyline(dc, &[at(8.2, 7.6), at(12.0, 14.4), at(15.8, 7.6)]);
            SelectObject(dc, before);
            let _ = DeleteObject(pen.into());
        }
    }

    /// Mutes the covered programs, and unmutes those no longer covered. A
    /// program's sound can come from any of its processes (Chromium has one
    /// for sound alone), so they are matched by file name.
    fn keep_quiet(muted: &mut Muted, covered: &BTreeSet<String>) -> Result<()> {
        if covered.is_empty() && muted.owed.is_empty() {
            return Ok(());
        }
        unsafe {
            let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER)?;
            let outputs = devices.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
            for i in 0..outputs.GetCount()? {
                let output = outputs.Item(i)?;
                let id = output.GetId()?;
                let name = id.to_string().unwrap_or_default();
                CoTaskMemFree(Some(id.0 as *const c_void));
                let Ok(manager) = output.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else { continue };
                let sessions = manager.GetSessionEnumerator()?;
                let mut unmuted = Vec::new();
                for j in 0..sessions.GetCount()? {
                    let Ok(session) = sessions.GetSession(j).and_then(|s| s.cast::<IAudioSessionControl2>()) else { continue };
                    let Some(program) = session.GetProcessId().ok().and_then(sites::program_of_process) else { continue };
                    let volume: ISimpleAudioVolume = session.cast()?;
                    let key = format!("{program} on {name}");
                    match muted.sound(&key, covered.contains(&program), volume.GetMute()?.as_bool()) {
                        Sound::Mute => {
                            // Noted first: muted without a note, it would stay so.
                            if muted.owed.insert(key) {
                                muted.save();
                            }
                            volume.SetMute(true, std::ptr::null())?;
                        }
                        Sound::Unmute => {
                            volume.SetMute(false, std::ptr::null())?;
                            unmuted.push(key);
                        }
                        Sound::Leave => {}
                    }
                }
                // After every session: a program can have several.
                if !unmuted.is_empty() {
                    unmuted.iter().for_each(|key| {
                        muted.owed.remove(key);
                    });
                    muted.save();
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn players_made_for_other_pages_are_left_alone() {
        assert!(is_player("https://www.youtube.com/embed/abc?origin=x"));
        assert!(is_player("https://player.twitch.tv/?channel=x"));
        assert!(is_player("https://embed.reddit.com/r/x"));
        assert!(!is_player("https://www.youtube.com/watch?v=embed"));
        assert!(!is_player("https://www.youtube.com/"));
        assert!(!is_player("https://www.youtube.com/embedded"));
        assert!(!is_player("t3code://app/#/draft"));
    }

    #[test]
    fn page_processes_are_counted_by_program() {
        let counts = page_processes([
            ("T3 Code.exe".to_string(), vec!["T3 Code.exe"]),
            ("T3 Code.exe".into(), vec!["T3 Code.exe", "--type=gpu-process"]),
            ("T3 Code.exe".into(), vec!["T3 Code.exe", "--type=renderer", "--enable-sandbox"]),
            ("t3 code.exe".into(), vec!["t3 code.exe --type=renderer --enable-sandbox"]),
            ("Discord.exe".into(), vec!["Discord.exe", "--type=renderer"]),
        ]);
        assert_eq!(counts["t3 code.exe"], 2);
        assert_eq!(counts["discord.exe"], 1);
    }

    #[test]
    fn a_panel_moves_with_its_window_and_stays_inside_it() {
        let window = Area { left: 100, top: 100, right: 900, bottom: 700 };
        let page = Area { left: 500, top: 150, right: 900, bottom: 700 };
        let dragged = Area { left: 90, top: 130, right: 890, bottom: 730 };
        assert_eq!(page.moved(window, dragged), Area { left: 490, top: 180, right: 890, bottom: 730 });
        assert_eq!(Area { right: 950, ..page }.within(window), Some(page));
        assert_eq!(Area { left: 900, right: 1300, ..page }.within(window), None);
    }

    #[test]
    fn only_what_voucher_muted_is_unmuted() {
        let mut muted = Muted { owed: BTreeSet::new(), file: None };
        assert_eq!(muted.sound("t3", true, false), Sound::Mute);
        // Muted by hand before Voucher covered it.
        assert_eq!(muted.sound("t3", true, true), Sound::Leave);
        assert_eq!(muted.sound("t3", false, true), Sound::Leave);
        muted.owed.insert("t3".into());
        assert_eq!(muted.sound("t3", true, true), Sound::Leave);
        assert_eq!(muted.sound("t3", false, true), Sound::Unmute);
        // Unmuted by hand while covered: muted again.
        assert_eq!(muted.sound("t3", true, false), Sound::Mute);
    }

    #[test]
    fn muted_programs_are_remembered_until_unmuted() {
        let file = std::env::temp_dir().join(format!("voucher-muted-{}.json", std::process::id()));
        let mut muted = Muted::load(Some(file.clone()));
        assert!(muted.owed.is_empty());
        muted.owed.insert("t3 code.exe on speakers".into());
        muted.save();
        let mut again = Muted::load(Some(file.clone()));
        assert_eq!(again.owed, muted.owed);
        again.owed.clear();
        again.save();
        assert!(!file.exists());
    }
}
