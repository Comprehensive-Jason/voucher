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
    collections::{BTreeMap, BTreeSet, HashMap},
    fs, io,
    path::PathBuf,
};

use serde::{Deserialize, Serialize};

/// Whether a page on a blocked site is only its video player, made to be shown
/// inside other pages. Left alone, as the players in Obsidian's notes are,
/// unless the player's own address is what is blocked.
fn is_player(address: &str, blocked: &str) -> bool {
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let host = host.strip_prefix("www.").unwrap_or(host);
    match host {
        "youtube.com" | "youtube-nocookie.com" => path.starts_with("embed/"),
        "player.twitch.tv" | "player.vimeo.com" => blocked != host,
        _ => false,
    }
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

/// One of the sounds Windows lists in its volume mixer: a program can have
/// several, each muted on its own.
struct Sound {
    /// This one alone, gone when its program closes.
    instance: String,
    /// The program and the output it plays on: what Windows remembers a mute by.
    id: String,
    covered: bool,
    /// None when Windows couldn't say.
    muted: Option<bool>,
    /// Every sound on its output was listed. If not, one muted by hand could
    /// be missing, and later be taken for one that began with Voucher's mute.
    all_listed: bool,
}

/// The sounds Voucher muted, until it has unmuted them. Windows remembers a
/// program's mute after it stops playing, and even after it closes, so this is
/// kept in a file: a program must not stay silent because Voucher, or the
/// program, was closed first.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Notes {
    /// Each sound's instance, with its id.
    ours: BTreeMap<String, String>,
    /// Sounds found muted already, or that couldn't be read.
    by_hand: BTreeSet<String>,
}

struct Muted {
    notes: Notes,
    file: Option<PathBuf>,
}

impl Muted {
    fn load(file: Option<PathBuf>) -> Self {
        let notes = file.as_deref().and_then(|f| fs::read_to_string(f).ok()).and_then(|t| serde_json::from_str(&t).ok());
        Muted { notes: notes.unwrap_or_default(), file }
    }

    /// Written whole or not at all: a half-written note would lose the rest.
    fn save(&self) -> io::Result<()> {
        let Some(file) = &self.file else { return Err(io::ErrorKind::NotFound.into()) };
        if self.notes.ours.is_empty() {
            return match fs::remove_file(file) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            };
        }
        if let Some(dir) = file.parent() {
            fs::create_dir_all(dir)?;
        }
        let new = file.with_extension("new");
        fs::write(&new, serde_json::to_string(&self.notes)?)?;
        fs::rename(new, file)
    }

    /// Someone removed the file: Voucher is being uninstalled, and the guard
    /// asks for the sound back this way before it closes the app.
    fn recalled(&self) -> bool {
        !self.notes.ours.is_empty() && self.file.as_ref().is_some_and(|f| matches!(f.try_exists(), Ok(false)))
    }

    /// What to set each sound's mute to, if anything, noting those Voucher
    /// mutes. `sounds` is every sound there is now.
    fn plan(&mut self, sounds: &[Sound]) -> Vec<Option<bool>> {
        let Notes { ours, by_hand } = &mut self.notes;
        let noted: BTreeSet<String> = ours.values().cloned().collect();
        for sound in sounds {
            if sound.muted == Some(false) {
                by_hand.remove(&sound.instance);
            }
            if ours.contains_key(&sound.instance) || by_hand.contains(&sound.instance) {
                continue;
            }
            if sound.muted.is_none() {
                by_hand.insert(sound.instance.clone());
            } else if noted.contains(&sound.id) {
                if !sound.all_listed {
                    continue;
                }
                // New since Voucher muted this program: it began with that mute.
                ours.insert(sound.instance.clone(), sound.id.clone());
            } else if sound.muted == Some(true) {
                by_hand.insert(sound.instance.clone());
            }
        }
        // A note on a sound that is gone has passed to the one that took over.
        let here: BTreeSet<&str> = sounds.iter().map(|s| s.instance.as_str()).collect();
        let passed: BTreeSet<&str> = sounds.iter().filter(|s| s.all_listed && ours.contains_key(&s.instance)).map(|s| s.id.as_str()).collect();
        ours.retain(|instance, id| here.contains(instance.as_str()) || !passed.contains(id.as_str()));
        sounds
            .iter()
            .map(|sound| match (sound.covered, sound.muted) {
                (true, Some(false)) if sound.all_listed || ours.contains_key(&sound.instance) => {
                    ours.insert(sound.instance.clone(), sound.id.clone());
                    Some(true)
                }
                (false, Some(_)) if ours.contains_key(&sound.instance) => Some(false),
                _ => None,
            })
            .collect()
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
                DEVICE_STATE_ACTIVE, IAudioSessionControl2, IAudioSessionEnumerator, IAudioSessionManager2, IMMDeviceEnumerator, ISimpleAudioVolume,
                MMDeviceEnumerator, eRender,
            },
            System::{
                Com::{CLSCTX_ALL, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree},
                Threading::GetCurrentThreadId,
            },
            UI::{
                Accessibility::{
                    IUIAutomation, IUIAutomationElement, TreeScope_Descendants, UIA_ControlTypePropertyId,
                    UIA_DocumentControlTypeId, UIA_ValueValuePropertyId,
                },
                HiDpi::GetDpiForWindow,
                WindowsAndMessaging::{
                    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GW_HWNDPREV, GWL_EXSTYLE, GetClassNameW, GetClientRect,
                    GetWindow, GetWindowLongW, GetWindowRect, GetWindowTextW, HWND_NOTOPMOST, HWND_TOP, HWND_TOPMOST, IDC_HAND,
                    IsIconic, IsWindowVisible, LoadCursorW, MA_NOACTIVATE, MSG, MsgWaitForMultipleObjects, PM_REMOVE, PeekMessageW,
                    PostThreadMessageW,
                    QS_ALLINPUT, RegisterClassW, SET_WINDOW_POS_FLAGS, SW_HIDE, SWP_NOACTIVATE, SWP_NOZORDER, SWP_SHOWWINDOW,
                    SetWindowPos, SetWindowTextW, ShowWindow, WM_ERASEBKGND, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_NULL, WM_PAINT, WNDCLASSW,
                    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
                },
            },
        },
        core::{BSTR, HSTRING, Interface, PCWSTR, PWSTR, Result, w},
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
    /// How many looks in a row a window may fail to be read before its panels go.
    const MISSES: u8 = 5;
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
    /// The covered pages, from the thread that reads them to the panels'.
    static SPOTS: Mutex<Vec<Spot>> = Mutex::new(Vec::new());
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
        thread::spawn(show);
    }

    /// Voucher is closing: unmutes what it muted. Any it can't stay in the
    /// file, for the next start.
    pub fn stop() {
        // A thread of its own: the caller's may have started COM differently.
        let _ = thread::spawn(|| {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            if let Some(mut muted) = SOUNDS.lock().unwrap().take() {
                keep_quiet(&mut muted, &BTreeSet::new());
            }
        })
        .join();
    }

    /// Where a page on a blocked site is, in a window of `program`.
    #[derive(Clone, PartialEq)]
    struct Spot {
        program: String,
        /// An HWND, as a number so that it can go between threads.
        window: isize,
        site: String,
        area: Area,
        /// Where the window was when the page was there.
        window_was: Area,
    }

    impl Spot {
        fn window(&self) -> HWND {
            HWND(self.window as *mut c_void)
        }
    }

    /// A page on a blocked site.
    #[derive(Clone)]
    struct Page {
        element: IUIAutomationElement,
        spot: Spot,
        /// Looks in a row that couldn't read its window.
        missed: u8,
    }

    /// A panel over a page.
    struct Cover {
        spot: Spot,
        panel: HWND,
    }

    impl Drop for Cover {
        fn drop(&mut self) {
            let _ = unsafe { DestroyWindow(self.panel) };
        }
    }

    /// Mutes the programs of covered pages, each second and when they change.
    fn hush() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        loop {
            let on = RULES.lock().unwrap().on;
            let programs = if on { SPOTS.lock().unwrap().iter().map(|s| s.program.clone()).collect() } else { BTreeSet::new() };
            {
                let mut sounds = SOUNDS.lock().unwrap();
                if sounds.as_ref().is_some_and(Muted::recalled) {
                    if let Some(mut muted) = sounds.take() {
                        keep_quiet(&mut muted, &BTreeSet::new());
                    }
                } else if let Some(muted) = sounds.as_mut() {
                    keep_quiet(muted, &programs);
                }
            }
            thread::park_timeout(LOOK_EVERY);
        }
    }

    /// Reads pages, apart from the panels and the sound: a program that
    /// doesn't answer holds this up for seconds.
    fn read(panels: u32, sound: thread::Thread) {
        // UI Automation is COM; this thread is its own apartment.
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let mut finder = Finder { automation: Retried::default(), processes: System::new() };
        let mut pages: Vec<Page> = Vec::new();
        let mut looked: Option<Instant> = None;
        loop {
            let (on, blocked, allowed) = {
                let rules = RULES.lock().unwrap();
                (rules.on, rules.blocked.clone(), rules.allowed.clone())
            };
            if !on {
                pages.clear();
            }
            let look = looked.is_none_or(|at| at.elapsed() >= LOOK_EVERY);
            if on && look {
                pages = finder.pages(pages, |host| sites::blocking(host, &blocked, &allowed));
            } else {
                for page in &mut pages {
                    // Gone, or its program is busy: the next look finds out.
                    if let Some((area, window_was)) = place(&page.element, page.spot.window()) {
                        (page.spot.area, page.spot.window_was) = (area, window_was);
                    }
                }
            }
            let spots: Vec<Spot> = pages.iter().map(|p| p.spot.clone()).collect();
            let changed = {
                let mut shared = SPOTS.lock().unwrap();
                let changed = *shared != spots;
                *shared = spots;
                changed
            };
            if changed {
                let _ = unsafe { PostThreadMessageW(panels, WM_NULL, WPARAM(0), LPARAM(0)) };
                sound.unpark();
            }
            if look {
                looked = Some(Instant::now());
            }
            thread::sleep(if pages.is_empty() { LOOK_EVERY } else { ASK_EVERY });
        }
    }

    /// Owns the panels, and keeps each over its page. They are never owned by
    /// the windows they cover: UI Automation would then find them inside those
    /// windows, and wait on this very thread.
    fn show() {
        let class = WNDCLASSW {
            lpfnWndProc: Some(panel_proc),
            hCursor: unsafe { LoadCursorW(None, IDC_HAND) }.unwrap_or_default(),
            lpszClassName: CLASS,
            ..Default::default()
        };
        unsafe { RegisterClassW(&class) };
        let me = unsafe { GetCurrentThreadId() };
        let sound = thread::spawn(hush).thread().clone();
        thread::spawn(move || read(me, sound));
        let mut covers: Vec<Cover> = Vec::new();
        loop {
            let wait = if covers.is_empty() { LOOK_EVERY } else { FOLLOW_EVERY };
            unsafe { MsgWaitForMultipleObjects(None, false, wait.as_millis() as u32, QS_ALLINPUT) };
            let mut message = MSG::default();
            while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
                unsafe { DispatchMessageW(&message) };
            }
            let on = RULES.lock().unwrap().on;
            cover(&mut covers, if on { SPOTS.lock().unwrap().clone() } else { Vec::new() });
            for cover in &covers {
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
        /// `before` is what the last look found: a window that can't be read
        /// now keeps its pages a while.
        fn pages(&mut self, before: Vec<Page>, blocking: impl Fn(&str) -> Option<String>) -> Vec<Page> {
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
                let kept = || before.iter().filter(|p| p.spot.window() == window && p.missed < MISSES);
                let automation = self.automation.get(Instant::now(), MAKE_AGAIN, || sites::automation().ok());
                match automation.map(|a| pages_in(a, window, &program, &blocking)) {
                    Some(Ok((pages, whole))) if whole || kept().next().is_none() => found.extend(pages),
                    _ => found.extend(kept().map(|p| Page { missed: p.missed + 1, ..p.clone() })),
                }
            }
            found
        }
    }

    /// A window's pages on blocked sites, and whether every page in it could
    /// be read: one can go while they are.
    fn pages_in(
        automation: &IUIAutomation,
        window: HWND,
        program: &str,
        blocking: impl Fn(&str) -> Option<String>,
    ) -> Result<(Vec<Page>, bool)> {
        let (mut found, mut whole) = (Vec::new(), true);
        unsafe {
            let document = automation.CreatePropertyCondition(UIA_ControlTypePropertyId, &UIA_DocumentControlTypeId.0.into())?;
            let pages = automation.ElementFromHandle(window)?.FindAll(TreeScope_Descendants, &document)?;
            for i in 0..pages.Length()? {
                let element = pages.GetElement(i)?;
                // Empty for one without an address; an error is one that's gone.
                let Ok(address) = element.GetCurrentPropertyValue(UIA_ValueValuePropertyId) else {
                    whole = false;
                    continue;
                };
                let address = BSTR::try_from(&address).unwrap_or_default().to_string();
                let Some(site) = sites::host_of(&address).and_then(|host| blocking(&host)) else { continue };
                if is_player(&address, &site) {
                    continue;
                }
                let Some((area, window_was)) = place(&element, window) else {
                    whole = false;
                    continue;
                };
                // A page out of sight takes no room.
                if area.left < area.right && area.top < area.bottom {
                    let spot = Spot { program: program.into(), window: window.0 as isize, site, area, window_was };
                    found.push(Page { element, spot, missed: 0 });
                }
            }
        }
        Ok((found, whole))
    }

    /// Where a page is, and its window then. None when it is gone, or the
    /// window moved meanwhile: the two would not belong together.
    fn place(element: &IUIAutomationElement, window: HWND) -> Option<(Area, Area)> {
        let before = window_area(window)?;
        let page = area(unsafe { element.CurrentBoundingRectangle() }.ok()?);
        (window_area(window)? == before).then_some((page, before))
    }

    /// Lays a panel over each page, keeping those already there.
    fn cover(covers: &mut Vec<Cover>, spots: Vec<Spot>) {
        let mut before = std::mem::take(covers);
        for spot in spots {
            if let Some(i) = before.iter().position(|c| c.spot.window == spot.window) {
                let mut cover = before.remove(i);
                if cover.spot.site != spot.site {
                    label(cover.panel, &spot.site);
                }
                cover.spot = spot;
                covers.push(cover);
            } else if let Ok(panel) = new_panel() {
                label(panel, &spot.site);
                covers.push(Cover { spot, panel });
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
        fn follow(&self) {
            let window = self.spot.window();
            let Some(now) = window_area(window) else { return self.hide() };
            let shown = unsafe { IsWindowVisible(window).as_bool() && !IsIconic(window).as_bool() } && !cloaked(window);
            let Some(area) = self.spot.area.moved(self.spot.window_was, now).within(frame(window).unwrap_or(now)).filter(|_| shown) else {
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

    /// Mutes the covered programs, and unmutes those no longer covered. What
    /// can't be read or set now is left for the next round.
    fn keep_quiet(muted: &mut Muted, covered: &BTreeSet<String>) {
        if covered.is_empty() && muted.notes.ours.is_empty() {
            muted.notes.by_hand.clear();
            return;
        }
        let Ok(found) = sounds(covered) else { return };
        let (sounds, volumes): (Vec<_>, Vec<_>) = found.into_iter().unzip();
        let before = muted.notes.clone();
        let plan = muted.plan(&sounds);
        // Noted first: muted without a note, a program could stay silent.
        let noted = muted.notes == before || muted.save().is_ok();
        if !noted {
            muted.notes = before;
        }
        let mut unmuted = false;
        for ((sound, volume), mute) in sounds.iter().zip(&volumes).zip(plan) {
            let Some(mute) = mute else { continue };
            if mute && !noted && !muted.notes.ours.contains_key(&sound.instance) {
                continue;
            }
            if unsafe { volume.SetMute(mute, std::ptr::null()) }.is_ok() && !mute {
                unmuted |= muted.notes.ours.remove(&sound.instance).is_some();
            }
        }
        if unmuted {
            let _ = muted.save();
        }
    }

    /// Every sound on every output that can be read: one can be unplugged
    /// meanwhile. A program's sound can come from any of its processes
    /// (Chromium has one for sound alone), so they are matched to the covered
    /// programs by file name.
    fn sounds(covered: &BTreeSet<String>) -> Result<Vec<(Sound, ISimpleAudioVolume)>> {
        let mut found = Vec::new();
        unsafe {
            let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER)?;
            let outputs = devices.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
            for i in 0..outputs.GetCount()? {
                let sessions = outputs
                    .Item(i)
                    .and_then(|output| output.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None))
                    .and_then(|manager| manager.GetSessionEnumerator());
                let Ok(sessions) = sessions else { continue };
                let Ok(count) = sessions.GetCount() else { continue };
                let read: Vec<_> = (0..count).map(|j| sound(&sessions, j, covered)).collect();
                let all_listed = read.iter().all(|r| r.is_ok());
                found.extend(read.into_iter().flatten().map(|(sound, volume)| (Sound { all_listed, ..sound }, volume)));
            }
        }
        Ok(found)
    }

    unsafe fn sound(sessions: &IAudioSessionEnumerator, i: i32, covered: &BTreeSet<String>) -> Result<(Sound, ISimpleAudioVolume)> {
        unsafe {
            let session: IAudioSessionControl2 = sessions.GetSession(i)?.cast()?;
            let volume: ISimpleAudioVolume = session.cast()?;
            let program = session.GetProcessId().ok().and_then(sites::program_of_process);
            let sound = Sound {
                instance: taken(session.GetSessionInstanceIdentifier()?),
                id: taken(session.GetSessionIdentifier()?),
                covered: program.as_ref().is_some_and(|p| covered.contains(p)),
                // Whose it is matters as much as whether it is muted.
                muted: program.and_then(|_| volume.GetMute().ok()).map(|m| m.as_bool()),
                all_listed: true,
            };
            Ok((sound, volume))
        }
    }

    /// A text Windows made for us, and its memory given back.
    unsafe fn taken(text: PWSTR) -> String {
        unsafe {
            let copy = String::from_utf16_lossy(text.as_wide());
            CoTaskMemFree(Some(text.0 as *const c_void));
            copy
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_players_are_left_alone() {
        assert!(is_player("https://www.youtube.com/embed/abc?origin=x", "youtube.com"));
        assert!(is_player("https://player.twitch.tv/?channel=x", "twitch.tv"));
        assert!(!is_player("https://player.twitch.tv/?channel=x", "player.twitch.tv"));
        assert!(!is_player("https://www.youtube.com/watch?v=embed", "youtube.com"));
        assert!(!is_player("https://www.youtube.com/embedded", "youtube.com"));
        assert!(!is_player("https://player.example.com/", "example.com"));
        assert!(!is_player("https://example.com/embed/x", "example.com"));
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

    fn sound(instance: &str, covered: bool, muted: bool) -> Sound {
        Sound { instance: instance.into(), id: "t3".into(), covered, muted: Some(muted), all_listed: true }
    }

    fn nothing() -> Muted {
        Muted { notes: Notes::default(), file: None }
    }

    #[test]
    fn a_sound_muted_by_hand_stays_muted_beside_one_voucher_muted() {
        let mut muted = nothing();
        assert_eq!(muted.plan(&[sound("a", true, true), sound("b", true, false)]), [None, Some(true)]);
        assert_eq!(muted.plan(&[sound("a", true, true), sound("b", true, true)]), [None, None]);
        // Unmuted by hand while covered: muted again.
        assert_eq!(muted.plan(&[sound("a", true, true), sound("b", true, false)]), [None, Some(true)]);
        assert_eq!(muted.plan(&[sound("a", false, true), sound("b", false, true)]), [None, Some(false)]);
        // B went first: its note waits, and A is still not Voucher's.
        assert_eq!(muted.plan(&[sound("a", false, true)]), [None]);
        assert!(muted.notes.ours.contains_key("b"));
    }

    #[test]
    fn a_program_opened_again_with_vouchers_mute_is_unmuted() {
        let mut muted = nothing();
        muted.plan(&[sound("before", true, false)]);
        assert_eq!(muted.plan(&[]), []);
        assert_eq!(muted.plan(&[sound("after", false, true)]), [Some(false)]);
        assert_eq!(muted.notes.ours.keys().collect::<Vec<_>>(), ["after"]);
    }

    #[test]
    fn a_sound_that_starts_while_covered_is_vouchers_too() {
        let mut muted = nothing();
        muted.plan(&[sound("a", true, false)]);
        assert_eq!(muted.plan(&[sound("a", true, true), sound("b", true, true)]), [None, None]);
        assert_eq!(muted.plan(&[sound("a", false, true), sound("b", false, true)]), [Some(false), Some(false)]);
    }

    #[test]
    fn a_sound_that_cant_be_read_is_not_taken_for_vouchers() {
        let unread = |instance: &str, covered| Sound { muted: None, ..sound(instance, covered, true) };
        // A, muted by hand, can't be read while B is muted.
        let mut muted = nothing();
        assert_eq!(muted.plan(&[unread("a", true), sound("b", true, false)]), [None, Some(true)]);
        assert_eq!(muted.plan(&[sound("a", true, true), sound("b", true, true)]), [None, None]);
        assert_eq!(muted.plan(&[sound("a", false, true), sound("b", false, true)]), [None, Some(false)]);
        // Both are Voucher's, and B can't be read while A is unmuted.
        let mut muted = nothing();
        muted.plan(&[sound("a", true, false), sound("b", true, false)]);
        assert_eq!(muted.plan(&[sound("a", false, true), unread("b", false)]), [Some(false), None]);
        muted.notes.ours.remove("a");
        assert_eq!(muted.plan(&[sound("a", false, false), sound("b", false, true)])[1], Some(false));
    }

    #[test]
    fn nothing_new_is_muted_while_a_sound_is_missing_from_the_list() {
        let partial = |instance: &str, covered, muted| Sound { all_listed: false, ..sound(instance, covered, muted) };
        let mut muted = nothing();
        assert_eq!(muted.plan(&[partial("b", true, false)]), [None]);
        muted.plan(&[sound("b", true, false), sound("c", true, false)]);
        // C is missing: B is unmuted, and C's note stays.
        assert_eq!(muted.plan(&[partial("b", false, true)]), [Some(false)]);
        assert!(muted.notes.ours.contains_key("c"));
    }

    #[test]
    fn muted_programs_are_remembered_until_unmuted() {
        let file = std::env::temp_dir().join(format!("voucher-muted-{}.json", std::process::id()));
        let mut muted = Muted::load(Some(file.clone()));
        assert!(muted.notes == Notes::default() && !muted.recalled());
        muted.plan(&[sound("a", true, false)]);
        muted.save().unwrap();
        assert!(!muted.recalled());
        let mut again = Muted::load(Some(file.clone()));
        assert!(again.notes == muted.notes);
        // The guard removes it to ask for the sound back.
        fs::remove_file(&file).unwrap();
        assert!(again.recalled());
        again.save().unwrap();
        again.notes.ours.clear();
        again.save().unwrap();
        assert!(!file.exists() && !again.recalled());
    }

    #[test]
    fn a_note_that_cant_be_kept_is_an_error() {
        let file = std::env::temp_dir().join(format!("voucher-not-a-folder-{}", std::process::id()));
        fs::write(&file, "").unwrap();
        let mut muted = Muted::load(Some(file.join("muted.json")));
        muted.plan(&[sound("a", true, false)]);
        assert!(muted.save().is_err());
        fs::remove_file(&file).unwrap();
        muted.file = None;
        assert!(muted.save().is_err());
    }
}
