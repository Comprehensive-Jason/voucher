//! Closes Obsidian's web viewer tabs on blocked sites. Obsidian is built on
//! Chromium but reads no browser policy, so the guard's blocklist doesn't
//! reach the websites its Web viewer opens (ADR 0026).
//!
//! Voucher reads Obsidian's window through UI Automation: a web viewer's page
//! gives its address, and its tab has a Close button that can be pressed
//! without the keyboard or bringing Obsidian to the front. Being read makes
//! Chromium do extra work on every change, so a window is read only while
//! some Obsidian process is showing a web page.

// Only Windows has web viewers to close.
#![cfg_attr(not(windows), allow(dead_code))]

/// A page directly in a tab. A page embedded in a note has the editor between.
const TAB_CONTENT: &str = "workspace-leaf-content";
/// A group of tabs: its headers, and the open tab's content.
const TAB_GROUP: &str = "workspace-tabs";
const TAB_HEADERS: &str = "workspace-tab-header-container";
/// Sits between the two above in some groups, such as the right sidebar.
const TAB_HEADERS_INNER: &str = "workspace-tab-header-container-inner";
const TAB_HEADER: &str = "workspace-tab-header";
const OPEN_TAB: &str = "is-active";
/// The buttons in a tab's header: a pinned tab has Unpin in Close's place.
const CLOSE: &str = "workspace-tab-header-inner-close-button";
const UNPIN: &str = "workspace-tab-header-status-icon mod-pinned";

/// Whether an element with this `class` attribute has the class `name`.
fn has_class(class: &str, name: &str) -> bool {
    class.split_whitespace().any(|c| c == name)
}

/// Whether a process with these arguments shows web pages. Chromium shows
/// them in sandboxed processes; Obsidian's own windows run without the
/// sandbox. If that changes, windows are read more often than needed, and
/// blocking still works.
fn shows_web_pages<'a>(args: impl IntoIterator<Item = &'a str>) -> bool {
    let (mut renderer, mut sandboxed) = (false, true);
    // Windows can hand a command line over as one piece.
    for arg in args.into_iter().flat_map(str::split_whitespace) {
        renderer |= arg == "--type=renderer";
        sandboxed &= arg != "--no-sandbox";
    }
    renderer && sandboxed
}

#[cfg(windows)]
pub use viewer::WebViewers;

#[cfg(not(windows))]
pub struct WebViewers;

#[cfg(not(windows))]
impl WebViewers {
    pub fn new() -> Self {
        WebViewers
    }

    pub fn close(&mut self, _blocking: impl Fn(&str) -> Option<String>) -> Option<String> {
        None
    }
}

#[cfg(windows)]
mod viewer {
    use std::time::{Duration, Instant};

    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    use windows::{
        Win32::{
            Foundation::HWND,
            System::Com::{COINIT_MULTITHREADED, CoInitializeEx},
            UI::Accessibility::{
                IUIAutomation, IUIAutomationElement, IUIAutomationInvokePattern, IUIAutomationTreeWalker,
                IUIAutomationValuePattern, TreeScope_Descendants, UIA_ControlTypePropertyId, UIA_DocumentControlTypeId,
                UIA_InvokePatternId, UIA_ValuePatternId,
            },
        },
        core::Result,
    };

    use super::*;
    use crate::sites::{self, Retried};

    const PROGRAM: &str = "obsidian.exe";
    /// How often to try UI Automation again after making it failed.
    const MAKE_AGAIN: Duration = Duration::from_secs(5);

    pub struct WebViewers {
        automation: Retried<IUIAutomation>,
        /// Kept, so each process's arguments are read only once.
        processes: System,
    }

    impl WebViewers {
        pub fn new() -> Self {
            // UI Automation is COM; this thread is its own apartment.
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            WebViewers { automation: Retried::default(), processes: System::new() }
        }

        /// Takes a step toward closing each web viewer on a blocked site, in
        /// front or behind. Returns a site found open, as `blocking` names
        /// it: asked again a second later, it is None once they are closed.
        pub fn close(&mut self, blocking: impl Fn(&str) -> Option<String>) -> Option<String> {
            let windows: Vec<HWND> = sites::chromium_windows()
                .into_iter()
                .filter(|w| sites::program_of_window(w.0 as isize).is_some_and(|p| p == PROGRAM))
                .collect();
            if windows.is_empty() || !self.web_page_open() {
                return None;
            }
            let automation = self.automation.get(Instant::now(), MAKE_AGAIN, || sites::automation().ok())?;
            let mut found = None;
            for window in windows {
                // An error is a window that changed while it was read: the
                // next pass reads it again.
                if let Ok(Some(site)) = close_in(automation, window, &blocking) {
                    found = Some(site);
                }
            }
            found
        }

        fn web_page_open(&mut self) -> bool {
            let arguments = ProcessRefreshKind::nothing().with_cmd(UpdateKind::OnlyIfNotSet);
            self.processes.refresh_processes_specifics(ProcessesToUpdate::All, true, arguments);
            self.processes.processes().values().any(|p| {
                p.name().eq_ignore_ascii_case(PROGRAM) && shows_web_pages(p.cmd().iter().filter_map(|a| a.to_str()))
            })
        }
    }

    fn close_in(
        automation: &IUIAutomation,
        window: HWND,
        blocking: impl Fn(&str) -> Option<String>,
    ) -> Result<Option<String>> {
        let mut found = None;
        unsafe {
            let walker = automation.RawViewWalker()?;
            let document = automation.CreatePropertyCondition(UIA_ControlTypePropertyId, &UIA_DocumentControlTypeId.0.into())?;
            let pages = automation.ElementFromHandle(window)?.FindAll(TreeScope_Descendants, &document)?;
            for i in 0..pages.Length()? {
                let page = pages.GetElement(i)?;
                let Ok(value) = page.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId) else { continue };
                // Obsidian's own page is `app://obsidian.md`, which has no host here.
                let Some(site) = sites::host_of(&value.CurrentValue()?.to_string()).and_then(|host| blocking(&host)) else {
                    continue;
                };
                // The page, then the frame it is shown in, then its tab.
                let Some(content) = parent(&walker, &page).and_then(|frame| parent(&walker, &frame)) else { continue };
                if !is(&content, TAB_CONTENT) {
                    continue;
                }
                found = Some(site);
                close_tab(&walker, content);
            }
        }
        Ok(found)
    }

    /// Presses Close in the header of the tab with this content. Pinned, it
    /// presses Unpin first, and the next pass closes it. In a sidebar, where
    /// tabs have neither, it opens the tab beside it instead.
    fn close_tab(walker: &IUIAutomationTreeWalker, content: IUIAutomationElement) -> Option<()> {
        // Up through the tab's own element, and stacked tabs' container.
        let mut group = content.clone();
        for _ in 0..4 {
            // Stacked tabs are all open at once, each just after its own header.
            if let Some(header) = previous(walker, &group).filter(|e| is(e, TAB_HEADER)) {
                return press(&button_in(walker, &header)?);
            }
            group = parent(walker, &group)?;
            if is(&group, TAB_GROUP) {
                break;
            }
        }
        let headers = children(walker, &children(walker, &group).into_iter().find(|e| is(e, TAB_HEADERS))?);
        let headers: Vec<_> = headers
            .into_iter()
            .flat_map(|e| if is(&e, TAB_HEADERS_INNER) { children(walker, &e) } else { vec![e] })
            .collect();
        let open = headers.iter().find(|e| is(e, OPEN_TAB))?;
        let button = match button_in(walker, open) {
            Some(button) => button,
            None => headers.iter().find(|e| is(e, TAB_HEADER) && !is(e, OPEN_TAB))?.clone(),
        };
        // Switched to another tab meanwhile, this page has left the window,
        // and the open tab may be a note.
        is(&content, TAB_CONTENT).then(|| press(&button))?
    }

    fn button_in(walker: &IUIAutomationTreeWalker, header: &IUIAutomationElement) -> Option<IUIAutomationElement> {
        find(walker, header, CLOSE).or_else(|| find(walker, header, UNPIN))
    }

    /// The first element inside this one with exactly this class attribute.
    fn find(walker: &IUIAutomationTreeWalker, element: &IUIAutomationElement, name: &str) -> Option<IUIAutomationElement> {
        children(walker, element).into_iter().find_map(|e| if class(&e) == name { Some(e) } else { find(walker, &e, name) })
    }

    fn press(button: &IUIAutomationElement) -> Option<()> {
        unsafe { button.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId).ok()?.Invoke().ok() }
    }

    fn class(element: &IUIAutomationElement) -> String {
        unsafe { element.CurrentClassName() }.map(|c| c.to_string()).unwrap_or_default()
    }

    fn is(element: &IUIAutomationElement, name: &str) -> bool {
        has_class(&class(element), name)
    }

    fn parent(walker: &IUIAutomationTreeWalker, element: &IUIAutomationElement) -> Option<IUIAutomationElement> {
        unsafe { walker.GetParentElement(element) }.ok()
    }

    fn previous(walker: &IUIAutomationTreeWalker, element: &IUIAutomationElement) -> Option<IUIAutomationElement> {
        unsafe { walker.GetPreviousSiblingElement(element) }.ok()
    }

    fn children(walker: &IUIAutomationTreeWalker, element: &IUIAutomationElement) -> Vec<IUIAutomationElement> {
        let first = unsafe { walker.GetFirstChildElement(element) }.ok();
        std::iter::successors(first, |e| unsafe { walker.GetNextSiblingElement(e) }.ok()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_class_matches_whole_names_only() {
        assert!(has_class("workspace-tabs mod-active mod-top", TAB_GROUP));
        assert!(has_class("workspace-tab-header tappable is-active", TAB_HEADER));
        assert!(!has_class(TAB_HEADERS, TAB_HEADER));
        assert!(!has_class("", TAB_HEADER));
    }

    #[test]
    fn only_sandboxed_page_processes_show_web_pages() {
        let page = ["Obsidian.exe", "--type=renderer", "--enable-sandbox", "--lang=en-US"];
        assert!(shows_web_pages(page));
        assert!(shows_web_pages(["Obsidian.exe --type=renderer --enable-sandbox"]));
        // Obsidian's own window, the graphics process, and the program itself.
        assert!(!shows_web_pages(["Obsidian.exe", "--type=renderer", "--no-sandbox"]));
        assert!(!shows_web_pages(["Obsidian.exe", "--type=gpu-process"]));
        assert!(!shows_web_pages(["Obsidian.exe"]));
    }
}
