//! Reloads the blocked sites an ended Unlock leaves open. A browser checks
//! its blocklist only as it loads a page, so a tab open when the Unlock ends
//! stays usable, and a site like YouTube goes on opening videos in it
//! without ever loading another page. Reloaded, it shows the browser's
//! blocked page. This part decides when; `sites` finds the tabs and presses
//! Reload.

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

/// An open browser reads the guard's change once Windows announces it, which
/// this leaves time for: a reload before then would only open the site again.
const SETTLE: Duration = Duration::from_secs(6);
/// A tab still open after a reload is reloaded again this much later: the
/// browser was slower than usual to read its policy.
const AGAIN: Duration = Duration::from_secs(3);
/// After this many reloads in a row, one a minute: something else keeps it
/// open, such as the browser asking whether to leave the page.
const QUICK: u32 = 5;
const SLOWLY: Duration = Duration::from_secs(60);
/// With the cursor in the address bar, what it shows may be an address being
/// typed over another page. One that stays this long is taken as the page's.
const TYPED: Duration = Duration::from_secs(10);

/// A browser window whose address bar shows a blocked site.
pub struct Open {
    pub window: isize,
    pub site: String,
    /// The cursor is in the address bar.
    pub typing: bool,
}

/// A window's time on one blocked site.
struct Stay {
    site: String,
    since: Instant,
    reloads: u32,
    last: Instant,
}

/// What has been open and reloaded since Distractions were last blocked.
#[derive(Default)]
pub struct Relock {
    blocked_since: Option<Instant>,
    stays: HashMap<isize, Stay>,
}

impl Relock {
    /// Distractions are allowed: nothing to reload until they're blocked again.
    pub fn allowed(&mut self) {
        *self = Self::default();
    }

    /// Takes the windows showing a blocked site while Distractions are
    /// blocked. Returns those to reload now.
    pub fn due(&mut self, now: Instant, open: Vec<Open>) -> Vec<isize> {
        let settled = now.duration_since(*self.blocked_since.get_or_insert(now)) >= SETTLE;
        // A window that left its site starts over if it comes back to it.
        self.stays.retain(|window, stay| open.iter().any(|o| o.window == *window && o.site == stay.site));
        open.into_iter()
            .filter_map(|Open { window, site, typing }| {
                let stay = self.stays.entry(window).or_insert(Stay { site, since: now, reloads: 0, last: now });
                let wait = if stay.reloads < QUICK { AGAIN } else { SLOWLY };
                if !settled
                    || (typing && now.duration_since(stay.since) < TYPED)
                    || (stay.reloads > 0 && now.duration_since(stay.last) < wait)
                {
                    return None;
                }
                (stay.reloads, stay.last) = (stay.reloads + 1, now);
                Some(window)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tab(window: isize, site: &str) -> Open {
        Open { window, site: site.into(), typing: false }
    }

    /// The seconds at which window 1 is reloaded, when asked every second
    /// and `open` says whether its site is open then.
    fn reloads(relock: &mut Relock, began: Instant, seconds: std::ops::Range<u64>, open: impl Fn(u64) -> bool) -> Vec<u64> {
        seconds
            .filter(|&s| {
                let tabs = if open(s) { vec![tab(1, "youtube.com")] } else { vec![] };
                !relock.due(began + Duration::from_secs(s), tabs).is_empty()
            })
            .collect()
    }

    #[test]
    fn a_tab_left_open_is_reloaded_once_the_browser_has_its_policy() {
        // The reload at 6 s shows the blocked page, so nothing follows it.
        assert_eq!(reloads(&mut Relock::default(), Instant::now(), 0..120, |s| s <= 6), vec![6]);
    }

    #[test]
    fn a_tab_still_open_is_reloaded_again_then_only_each_minute() {
        assert_eq!(reloads(&mut Relock::default(), Instant::now(), 0..140, |_| true), vec![6, 9, 12, 15, 18, 78, 138]);
    }

    #[test]
    fn a_tab_brought_to_the_front_later_is_reloaded_at_once() {
        assert_eq!(reloads(&mut Relock::default(), Instant::now(), 0..60, |s| s == 40 || s == 50), vec![40, 50]);
    }

    #[test]
    fn each_window_is_reloaded_on_its_own() {
        let mut relock = Relock::default();
        let began = Instant::now();
        let at = |s| began + Duration::from_secs(s);
        let (a, b) = (|| tab(1, "youtube.com"), || tab(2, "reddit.com"));
        assert!(relock.due(at(0), vec![a()]).is_empty());
        assert_eq!(relock.due(at(6), vec![a()]), vec![1]);
        assert_eq!(relock.due(at(7), vec![a(), b()]), vec![2]);
        // Another blocked site in the same window starts over.
        assert_eq!(relock.due(at(8), vec![tab(1, "reddit.com")]), vec![1]);
    }

    #[test]
    fn the_next_unlock_starts_over() {
        let mut relock = Relock::default();
        let began = Instant::now();
        assert_eq!(reloads(&mut relock, began, 0..8, |_| true), vec![6]);
        relock.allowed();
        assert_eq!(reloads(&mut relock, began, 100..108, |_| true), vec![106]);
    }

    #[test]
    fn with_the_cursor_in_the_address_bar_a_site_counts_once_it_stays() {
        let mut relock = Relock::default();
        let began = Instant::now();
        let mut due = |s, open| relock.due(began + Duration::from_secs(s), open);
        let typed = || vec![Open { typing: true, ..tab(1, "youtube.com") }];
        // The address of a tab left open, its address bar clicked.
        assert!(due(0, typed()).is_empty());
        assert!(due(9, typed()).is_empty());
        assert_eq!(due(10, typed()), vec![1]);
        // An address typed over another page, then entered or cleared.
        assert!(due(20, vec![]).is_empty());
        assert!(due(30, typed()).is_empty());
        assert!(due(39, typed()).is_empty());
        assert!(due(40, vec![]).is_empty());
    }
}
