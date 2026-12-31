//! Time in programs and on websites, measured on Windows by Voucher itself.
//! Every few seconds, while the user is present, the program in front gets
//! those seconds; when it is a browser, the host in its address bar gets
//! them too. Only file names and hosts are kept, never window titles or
//! whole addresses, for the current and last Days. They are saved to a small
//! file so a restart keeps them.
//!
//! Present means not locked, no screen saver, and input within the last 3
//! minutes. As in ActivityWatch, time after the last input before going
//! away doesn't count, so samples wait until the next input shows the user
//! was there. A video playing meanwhile is kept apart, for All apps only
//! (ADR 0023).
//!
//! An installed web app's window counts as the web app (`pwa:<id>`), not
//! its browser, and has no address bar to read (ADR 0021).
//!
//! Sources count it through their `win:`, `pwa:`, and `site:` members, and blocked
//! programs and sites show up among the Distraction minutes. Reading the
//! screen is Windows only; the rest is plain code, tested anywhere.

// Only the Windows sampler fills the tally; elsewhere it stays empty.
#![cfg_attr(not(windows), allow(dead_code))]

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant},
};

use jiff::{
    Timestamp,
    civil::{Date, Time},
    tz::TimeZone,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// No keyboard or mouse input for this long (milliseconds) means away:
/// ActivityWatch's default.
pub const AWAY_AFTER_MS: i64 = 180_000;

/// How long one input counts as using this PC, against another device.
const TOUCH_SECONDS: i64 = 30;

/// Whether something starting at `from` carries on from one ending at `to`
/// (Unix seconds): a sample or two of slack for the sampler's own timing, but
/// not the clock set back.
fn follows(to: i64, from: i64) -> bool {
    (from - to).abs() <= 2
}

/// Something made on first use, and made again, at most once every
/// `every`, for as long as making it fails. UI Automation needs this: when
/// Voucher starts, the sampler and the tray app's tab watcher each make it
/// at the same moment, and one of them could fail with "Unspecified error".
/// Made only once, that reader then read no address bar until Voucher
/// restarted, so tabs left open on a blocked site were never reloaded.
pub struct Retried<T> {
    value: Option<T>,
    failed_at: Option<Instant>,
}

impl<T> Default for Retried<T> {
    fn default() -> Self {
        Retried { value: None, failed_at: None }
    }
}

impl<T> Retried<T> {
    pub fn get(&mut self, now: Instant, every: Duration, make: impl FnOnce() -> Option<T>) -> Option<&mut T> {
        if self.value.is_none() && self.failed_at.is_none_or(|at| now.saturating_duration_since(at) >= every) {
            self.value = make();
            self.failed_at = self.value.is_none().then_some(now);
        }
        self.value.as_mut()
    }
}

/// Browsers whose address bar is read, by lowercased file name.
pub const BROWSERS: &[&str] = &["brave.exe", "chrome.exe", "msedge.exe", "firefox.exe"];

/// A program's lowercased file name from its path. Chromium and the browsers
/// that keep its file name (ungoogled-chromium, Helium) are `chrome.exe` as
/// Google Chrome is, so each keeps its whole path instead. Chrome is known by
/// its folder: `Google\Chrome`, or one such as `Google\Chrome Beta`.
fn exact_name(path: &str) -> String {
    let path = path.to_lowercase();
    match path.rsplit_once('\\') {
        Some((folder, "chrome.exe")) if !["\\google\\chrome\\", "\\google\\chrome "].iter().any(|c| folder.contains(c)) => path,
        Some((_, name)) => name.into(),
        None => path,
    }
}

/// Whether this is Chromium, by its exact name.
pub fn is_chromium_itself(program: &str) -> bool {
    program.ends_with("\\chrome.exe")
}

/// Whether the guard writes this program's blocklist, by its exact name.
pub fn has_policy(program: &str) -> bool {
    BROWSERS.contains(&program)
}

/// Seconds in each program and on each host this Day, by clock hour.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Tally {
    day: Option<Date>,
    /// Program file name, then seconds in each clock hour (midnight first).
    /// Absent from a file saved before programs were measured here.
    #[serde(default)]
    programs: BTreeMap<String, [f64; 24]>,
    /// The same for time with no input but a video playing, which only All
    /// apps counts.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    watched: BTreeMap<String, [f64; 24]>,
    /// Host, then browser file name, then seconds in each clock hour.
    hosts: BTreeMap<String, BTreeMap<String, [f64; 24]>>,
    /// The same time as unbroken spans, oldest first, for focus stretches.
    #[serde(default)]
    spans: Vec<Span>,
    /// When there was input, as [start, end) in Unix seconds, oldest first:
    /// each input counts for [`TOUCH_SECONDS`], and close ones join up.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    touched: Vec<(i64, i64)>,
    /// The Ledger's time zone and the time its Day begins, as last seen, so
    /// a restart without the Ledger still puts time in the right Day. Kept
    /// across Days; absent from files saved before 0.1.4.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    day_start: Option<DayStart>,
    /// The Day that ended last, including its timeline, so its final
    /// minutes can still be sent after the Day turns. Absent from files
    /// saved before 0.1.36.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ended: Option<Box<Tally>>,
}

/// Where the Ledger's Day begins: its IANA time zone and Curfew's end, as its
/// `/status` reply gives them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DayStart {
    pub zone: String,
    pub at: String,
}

impl DayStart {
    fn resolve(&self) -> Option<(TimeZone, Time)> {
        Some((TimeZone::get(&self.zone).ok()?, self.at.parse().ok()?))
    }
}

/// One unbroken stretch of a program in front (and the host it showed, for
/// a browser), in Unix seconds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Span {
    /// Saved as `browser` when only browsers were measured.
    #[serde(alias = "browser")]
    pub program: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    pub from: i64,
    pub to: i64,
    /// No input, but a video was playing: not for focus stretches.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub watched: bool,
}

/// When each program was in front, and when there was input, as [start, end)
/// in Unix seconds, for the Ledger to count one device at a time (ADR 0023).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Timeline {
    pub front: BTreeMap<String, Vec<(i64, i64)>>,
    pub touched: Vec<(i64, i64)>,
}

/// What was in front for the `seconds` ending at `end` (Unix milliseconds).
#[derive(Debug, Clone, PartialEq)]
pub struct Sample {
    pub end: i64,
    pub seconds: f64,
    pub program: String,
    pub host: Option<String>,
    /// Something kept the display on, as a playing video does.
    pub video: bool,
}

impl Sample {
    fn start(&self) -> i64 {
        self.end - (self.seconds * 1000.0).round() as i64
    }
}

/// Holds samples taken since the last input until it's known whether the
/// user was there: input afterwards confirms them, going away drops them.
/// This is ActivityWatch's rule, so the 3 minutes before going away never
/// count.
#[derive(Debug, Default)]
pub struct Presence {
    pending: Vec<Sample>,
    /// Samples without the user's input, but with a video playing.
    watched: Vec<Sample>,
}

impl Presence {
    /// Takes this moment's `sample` (None when nothing is in front), the
    /// last input (Unix milliseconds), and whether the user is away now.
    /// Returns the samples now known to have had the user present; those that
    /// didn't, but had a video playing, wait in [`Self::take_watched`].
    pub fn tick(&mut self, last_input: i64, away: bool, sample: Option<Sample>) -> Vec<Sample> {
        let (here, idle) = if away { (None, sample) } else { (sample, None) };
        self.pending.extend(here);
        // Input after a sample began shows the user was there for it, unless
        // the input came so long after it (a PC waking from sleep) that the
        // user was away in between.
        let known = self.pending.iter().take_while(|s| s.start() < last_input).count();
        let (present, mut absent): (Vec<_>, Vec<_>) =
            self.pending.drain(..known).partition(|s| last_input - s.end < AWAY_AFTER_MS);
        if away {
            absent.append(&mut self.pending);
        }
        absent.extend(idle);
        self.watched.extend(absent.into_iter().filter(|s| s.video));
        present
    }

    /// The samples since the last call that only a video playing speaks for.
    pub fn take_watched(&mut self) -> Vec<Sample> {
        std::mem::take(&mut self.watched)
    }
}

impl Tally {
    const fn new() -> Self {
        Tally {
            day: None,
            programs: BTreeMap::new(),
            watched: BTreeMap::new(),
            hosts: BTreeMap::new(),
            spans: Vec::new(),
            touched: Vec::new(),
            day_start: None,
            ended: None,
        }
    }

    /// Whether to keep something from `day`. Keep one previous Day for final reports.
    fn turn(&mut self, day: Date) -> bool {
        match self.day {
            // The clock went back across a Day boundary: not worth keeping.
            Some(kept) if day < kept => return false,
            Some(kept) if day == kept => {}
            _ => {
                let ended = Tally {
                    day: self.day,
                    programs: std::mem::take(&mut self.programs),
                    hosts: std::mem::take(&mut self.hosts),
                    watched: std::mem::take(&mut self.watched),
                    spans: std::mem::take(&mut self.spans),
                    touched: std::mem::take(&mut self.touched),
                    ..Tally::new()
                };
                self.ended = ended.day.is_some().then(|| Box::new(ended));
                self.day = Some(day);
            }
        }
        true
    }

    /// Notes an input at `at` (Unix seconds).
    fn touch(&mut self, day: Date, at: i64) {
        if !self.turn(day) {
            return;
        }
        match self.touched.last_mut() {
            Some(last) if at <= last.1 => last.1 = last.1.max(at + TOUCH_SECONDS),
            _ => self.touched.push((at, at + TOUCH_SECONDS)),
        }
    }

    /// Adds `seconds` of a video playing in `program` without input, ending
    /// at `end` (Unix seconds).
    fn watch(&mut self, day: Date, hour: usize, end: i64, program: &str, seconds: f64) {
        if self.turn(day) {
            self.watched.entry(program.into()).or_insert([0.0; 24])[hour.min(23)] += seconds;
            self.extend_spans(end, program, None, seconds, true);
        }
    }

    /// Adds `seconds` in `program` (and on `host`, for a browser) ending at
    /// `end` (Unix seconds), continuing the last span when it is the same
    /// program and host and follows on.
    pub fn record(&mut self, day: Date, hour: usize, end: i64, program: &str, host: Option<&str>, seconds: f64) {
        if !self.turn(day) {
            return;
        }
        let hour = hour.min(23);
        self.programs.entry(program.into()).or_insert([0.0; 24])[hour] += seconds;
        if let Some(host) = host {
            self.hosts.entry(host.into()).or_default().entry(program.into()).or_insert([0.0; 24])[hour] += seconds;
        }
        self.extend_spans(end, program, host, seconds, false);
    }

    fn extend_spans(&mut self, end: i64, program: &str, host: Option<&str>, seconds: f64, watched: bool) {
        let from = end - seconds.round() as i64;
        match self.spans.last_mut() {
            // A sample or two of slack, for the sampler's own timing.
            Some(last) if last.program == program && last.host.as_deref() == host && last.watched == watched && follows(last.to, from) => {
                last.to = last.to.max(end)
            }
            _ => self.spans.push(Span { program: program.into(), host: host.map(Into::into), from, to: end, watched }),
        }
    }

    /// The spans with the user present kept for `day`.
    pub fn spans_on(&self, day: Date) -> Vec<Span> {
        if self.day == Some(day) { self.spans.iter().filter(|s| !s.watched).cloned().collect() } else { vec![] }
    }

    /// When each program was in front on `day`, videos included, and when
    /// there was input, both as [start, end) in Unix seconds.
    pub fn timeline(&self, day: Date) -> Timeline {
        let mut out = Timeline::default();
        if self.day != Some(day) {
            return out;
        }
        let mut last: Option<&str> = None;
        for span in &self.spans {
            let stretches = out.front.entry(span.program.clone()).or_default();
            match stretches.last_mut() {
                // The same program on another site, or with a video now.
                Some(open) if last == Some(&span.program) && follows(open.1, span.from) => open.1 = open.1.max(span.to),
                _ if span.from < span.to => stretches.push((span.from, span.to)),
                _ => {}
            }
            last = Some(&span.program);
        }
        out.touched = self.touched.clone();
        out
    }

    /// The tally holding `day`: this one, or the Day that ended last.
    fn holding(&self, day: Date) -> Option<&Tally> {
        if self.day == Some(day) {
            return Some(self);
        }
        self.ended.as_deref().filter(|ended| ended.day == Some(day))
    }

    fn activity(&self, day: Date) -> Option<Activity> {
        let tally = self.holding(day)?;
        // Older saved Days have only totals. Replaying those would replace
        // the Ledger's timeline and stretches with incomplete reports.
        if tally.spans.is_empty() {
            return None;
        }
        Some(Activity {
            day,
            hours: tally.hours_by_program(day),
            timeline: tally.timeline(day),
            spans: tally.spans_on(day),
        })
    }

    /// Seconds on `day` in each program, by lowercased file name.
    pub fn seconds_by_program(&self, day: Date) -> Vec<(String, f64)> {
        if self.day != Some(day) {
            return vec![];
        }
        self.programs.iter().map(|(program, hours)| (program.clone(), hours.iter().sum())).collect()
    }

    /// Seconds on `day` in each program per clock hour (midnight first),
    /// videos included, by lowercased file name (or `pwa:<id>` for an
    /// installed web app).
    pub fn hours_by_program(&self, day: Date) -> BTreeMap<String, [f64; 24]> {
        if self.day != Some(day) {
            return BTreeMap::new();
        }
        let mut out = self.programs.clone();
        for (program, hours) in &self.watched {
            let total = out.entry(program.clone()).or_insert([0.0; 24]);
            total.iter_mut().zip(hours).for_each(|(sum, h)| *sum += h);
        }
        out
    }

    /// A file saved when only sites were measured has browsers' time only
    /// on hosts: count it for the browsers too.
    fn fill_programs_from_hosts(&mut self) {
        if !self.programs.is_empty() {
            return;
        }
        for browsers in self.hosts.values() {
            for (browser, hours) in browsers {
                let total = self.programs.entry(browser.clone()).or_insert([0.0; 24]);
                for (sum, h) in total.iter_mut().zip(hours) {
                    *sum += h;
                }
            }
        }
    }

    /// Seconds on `day` per domain in `domains`, leaving out time in the
    /// `except` browsers (counted already as programs). Each host goes only
    /// to the longest domain it falls under, as on Android, so a minute on
    /// `read.readwise.io` never earns for `readwise.io` too, and
    /// `m.youtube.com` counts as `youtube.com` unless that is listed itself.
    pub fn seconds_by_domain(&self, day: Date, domains: &[String], except: &[String]) -> Vec<(String, f64)> {
        let mut out: BTreeMap<&str, f64> = BTreeMap::new();
        if self.day != Some(day) {
            return vec![];
        }
        for (host, browsers) in &self.hosts {
            let Some(domain) = domains.iter().filter(|d| matches(host, d)).max_by_key(|d| d.len()) else {
                continue;
            };
            let seconds: f64 = browsers
                .iter()
                .filter(|(browser, _)| !except.contains(browser))
                .map(|(_, hours)| hours.iter().sum::<f64>())
                .sum();
            *out.entry(domain).or_default() += seconds;
        }
        out.into_iter().map(|(d, s)| (d.to_string(), s)).collect()
    }

    /// Seconds on `day` for one source's `mine` domains: hosts whose longest
    /// match among every source's domains (`all`) is one of its own.
    pub fn seconds_on(&self, day: Date, mine: &[String], all: &[String], except: &[String]) -> f64 {
        self.seconds_by_domain(day, all, except)
            .into_iter()
            .filter(|(domain, _)| mine.contains(domain))
            .map(|(_, seconds)| seconds)
            .sum()
    }

    /// Distraction seconds on `day` in each of the blocked `programs` and on
    /// each `blocked` site, every second once. Time on a blocked site is the
    /// site's, as on Android, and a blocked browser keeps the rest, Allowed
    /// sites (`allowed`) included.
    pub fn distraction(&self, day: Date, programs: &[String], blocked: &[String], allowed: &[String]) -> Distraction {
        let mut out = Distraction::default();
        if self.day != Some(day) {
            return out;
        }
        for (program, hours) in self.programs.iter().filter(|(program, _)| programs.contains(program)) {
            out.programs.insert(program.clone(), hours.iter().sum());
        }
        for (host, browsers) in &self.hosts {
            let Some(site) = blocking(host, blocked, allowed) else { continue };
            for (browser, hours) in browsers {
                let seconds: f64 = hours.iter().sum();
                *out.sites.entry(site.clone()).or_default() += seconds;
                if let Some(rest) = out.programs.get_mut(browser) {
                    *rest = (*rest - seconds).max(0.0);
                }
            }
        }
        out
    }
}

/// Distraction seconds by blocked program (as the tally names it) and by
/// blocked site.
#[derive(Debug, Default, PartialEq)]
pub struct Distraction {
    pub programs: BTreeMap<String, f64>,
    pub sites: BTreeMap<String, f64>,
}

/// This Day's tally, filled by the sampler and read by the reports.
static TALLY: Mutex<Tally> = Mutex::new(Tally::new());

/// The Ledger's time zone and the time each Day begins (Curfew's end), as
/// last seen in its status. Until then, this PC's zone and 06:00.
static DAY_START: Mutex<Option<(TimeZone, Time)>> = Mutex::new(None);

/// Notes the Day boundary from a Ledger `/status` reply, and keeps it in
/// the tally so the next start knows it before the Ledger answers.
pub fn remember_day_start(status: &Value) {
    let settings = &status["settings"];
    let (Some(zone), Some(at)) = (settings["time_zone"].as_str(), settings["curfew_end"].as_str()) else { return };
    let start = DayStart { zone: zone.into(), at: at.into() };
    if let Some(resolved) = start.resolve() {
        *DAY_START.lock().unwrap() = Some(resolved);
        TALLY.lock().unwrap().day_start = Some(start);
    }
}

fn day_start() -> (TimeZone, Time) {
    DAY_START.lock().unwrap().clone().unwrap_or_else(|| (TimeZone::system(), Time::constant(6, 0, 0, 0)))
}

/// The Day a moment belongs to, and its clock hour. The same rule as the
/// Ledger's: before the Day's start, it is still the evening before.
pub fn day_and_hour(at: Timestamp, zone: &TimeZone, start: Time) -> (Date, usize) {
    let local = at.to_zoned(zone.clone()).datetime();
    let day = if local.time() < start { local.date().yesterday().expect("not the year -9999") } else { local.date() };
    (day, local.hour() as usize)
}

/// Seconds on `day` that one source's `mine` domains earn, given every
/// focus source's domains (`all`), outside the `except` browsers. `day` may
/// be the Day that ended last.
pub fn seconds_on(day: Date, mine: &[String], all: &[String], except: &[String]) -> f64 {
    let tally = TALLY.lock().unwrap();
    tally.holding(day).map_or(0.0, |t| t.seconds_on(day, mine, all, except))
}

/// `day`'s [`Tally::distraction`].
pub fn distraction(day: Date, programs: &[String], blocked: &[String], allowed: &[String]) -> Distraction {
    TALLY.lock().unwrap().distraction(day, programs, blocked, allowed)
}

/// Whether the tally has started a Day after `day`, so nothing more can be
/// added to it.
pub fn moved_past(day: Date) -> bool {
    TALLY.lock().unwrap().day.is_some_and(|kept| kept > day)
}

/// Seconds on `day` in each program, by lowercased file name. `day` may be
/// the Day that ended last.
pub fn seconds_by_program(day: Date) -> Vec<(String, f64)> {
    let tally = TALLY.lock().unwrap();
    tally.holding(day).map(|t| t.seconds_by_program(day)).unwrap_or_default()
}

/// One Day read under one lock, even if the sampler turns during a send.
pub struct Activity {
    pub day: Date,
    pub hours: BTreeMap<String, [f64; 24]>,
    pub timeline: Timeline,
    pub spans: Vec<Span>,
}

pub fn activity(day: Date) -> Option<Activity> {
    TALLY.lock().unwrap().activity(day)
}

/// Adds samples the user was present for, each to the Day it ended in, the
/// ones that only had a video playing, and the last input (Unix milliseconds).
fn record(present: Vec<Sample>, watched: Vec<Sample>, last_input: i64) {
    let (zone, start) = day_start();
    record_batch(&mut TALLY.lock().unwrap(), &zone, start, present, watched, last_input);
}

fn record_batch(tally: &mut Tally, zone: &TimeZone, start: Time, present: Vec<Sample>, watched: Vec<Sample>, last_input: i64) {
    // A wake-up can confirm an old video and a new foreground sample at
    // once. Record the old video before either input or the sample turns
    // the Day. Idle video after the last input still belongs at the end.
    let mut watched = watched.into_iter().peekable();
    let mut videos_through = |tally: &mut Tally, until: i64| {
        while let Some(sample) = watched.next_if(|s| s.end <= until) {
            let Ok(at) = Timestamp::from_millisecond(sample.end) else { continue };
            let (day, hour) = day_and_hour(at, zone, start);
            tally.watch(day, hour, at.as_second(), &sample.program, sample.seconds);
        }
    };
    for sample in present {
        videos_through(tally, sample.end);
        let Ok(at) = Timestamp::from_millisecond(sample.end) else { continue };
        let (day, hour) = day_and_hour(at, zone, start);
        tally.record(day, hour, at.as_second(), &sample.program, sample.host.as_deref(), sample.seconds);
    }
    videos_through(tally, last_input);
    if let Ok(at) = Timestamp::from_millisecond(last_input) {
        tally.touch(day_and_hour(at, zone, start).0, at.as_second());
    }
    videos_through(tally, i64::MAX);
}

/// A domain as members and blocklists store it: lowercase, no `www.`.
pub fn domain(text: &str) -> Option<String> {
    let text = text.trim().trim_end_matches('.').to_lowercase();
    let text = text.strip_prefix("www.").unwrap_or(&text);
    (!text.is_empty()).then(|| text.to_string())
}

/// How the tally names a member's program: a `win:` program by its
/// lowercased file name, an installed web app as `pwa:<id>`.
pub fn program_member(member: &str) -> Option<String> {
    if let Some(name) = member.strip_prefix("win:") {
        return Some(name.to_lowercase());
    }
    member.strip_prefix("pwa:").filter(|id| !id.is_empty()).map(|id| format!("pwa:{}", id.to_lowercase()))
}

/// The domain of a source's `site:` member.
pub fn site_member(member: &str) -> Option<String> {
    domain(member.strip_prefix("site:")?)
}

/// Whether `host` is `domain` or one of its subdomains.
pub fn matches(host: &str, domain: &str) -> bool {
    host == domain || host.strip_suffix(domain).is_some_and(|rest| rest.ends_with('.'))
}

/// The domain in `blocked` that blocks `host`, if any: the most specific
/// entry covering it among `blocked` and the Allowed sites (`allowed`) wins,
/// so music.youtube.com stays open inside youtube.com. Entries are domains
/// as `domain` returns them.
pub fn blocking(host: &str, blocked: &[String], allowed: &[String]) -> Option<String> {
    let most_specific = |list: &[String]| list.iter().filter(|d| matches(host, d)).max_by_key(|d| d.len()).cloned();
    let block = most_specific(blocked)?;
    match most_specific(allowed) {
        Some(allow) if allow.len() > block.len() => None,
        _ => Some(block),
    }
}

/// The host in an address bar's text, without `www.`: Chromium shows
/// "youtube.com/watch?v=…" with no scheme, Edge and Firefox may show it.
/// None for search text, browser pages (`chrome://`, `about:`), and files.
pub fn host_of(text: &str) -> Option<String> {
    let text = text.trim();
    if text.is_empty() || text.contains(char::is_whitespace) {
        return None;
    }
    // A later "://" can belong to a link in the path, query, or fragment.
    let rest = match text.split_once("://").filter(|(scheme, _)| {
        scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && scheme.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'.' | b'-'))
    }) {
        Some((scheme, rest)) if scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https") => rest,
        Some(_) => return None,
        None => text,
    };
    let authority = rest.split(['/', '?', '#']).next()?;
    let authority = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    let host = match authority.rsplit_once(':') {
        Some((host, port)) if !port.is_empty() && port.chars().all(|c| c.is_ascii_digit()) => host,
        _ => authority,
    };
    let host = domain(host)?;
    if host == "localhost" {
        return Some(host);
    }
    let labels: Vec<&str> = host.split('.').collect();
    let well_formed = labels.len() >= 2
        && labels.iter().all(|l| {
            !l.is_empty() && !l.starts_with('-') && !l.ends_with('-') && l.chars().all(|c| c.is_alphanumeric() || c == '-')
        });
    // "3.14" typed and left in the bar is not a site; an IPv4 address is.
    let ip = labels.len() == 4 && labels.iter().all(|l| l.parse::<u8>().is_ok());
    let named = labels.last().is_some_and(|l| l.chars().any(char::is_alphabetic));
    (well_formed && (ip || named)).then_some(host)
}

fn parse(text: &str) -> Option<Tally> {
    let mut tally: Tally = serde_json::from_str(text).ok()?;
    tally.fill_programs_from_hosts();
    Some(tally)
}

fn load(file: &Path) -> Option<Tally> {
    parse(&fs::read_to_string(file).ok()?)
}

/// Writes the tally beside the file first, so a crash never leaves half a file.
fn save(file: &Path, tally: &Tally) {
    if let Some(dir) = file.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let partial = file.with_extension("json.partial");
    if fs::write(&partial, serde_json::to_string(tally).expect("serializes")).is_ok() {
        let _ = fs::rename(&partial, file);
    }
}

/// Starts sampling the program in front, keeping the tally in `file`.
#[cfg(windows)]
pub fn start(file: Option<PathBuf>) {
    if let Some(saved) = file.as_deref().and_then(load) {
        if let Some(start) = saved.day_start.as_ref().and_then(DayStart::resolve) {
            *DAY_START.lock().unwrap() = Some(start);
        }
        *TALLY.lock().unwrap() = saved;
    }
    std::thread::spawn(move || sampler::run(file.as_deref()));
}

#[cfg(not(windows))]
pub fn start(_file: Option<PathBuf>) {}

/// The lowercased file name of the program that owns a window, by its handle.
#[cfg(windows)]
pub fn program_of_window(window: isize) -> Option<String> {
    sampler::program_of_window(window)
}

#[cfg(not(windows))]
pub fn program_of_window(_window: isize) -> Option<String> {
    None
}

/// The same with Chromium told apart (`exact_name`), for what the browser
/// policy decides. Its time still counts as `chrome.exe`.
#[cfg(windows)]
pub fn exact_program_of_window(window: isize) -> Option<String> {
    sampler::exact_program_of_window(window)
}

#[cfg(not(windows))]
pub fn exact_program_of_window(_window: isize) -> Option<String> {
    None
}

#[cfg(windows)]
pub(crate) use sampler::{automation, chromium_windows, exact_program_of_process, visible_programs};

#[cfg(not(windows))]
pub(crate) fn visible_programs() -> Vec<String> {
    Vec::new()
}

/// What a browser window's address bar shows.
pub struct Shown {
    pub host: String,
    /// The bar has keyboard focus, so this may be an address being typed.
    pub typing: bool,
}

/// The front tab of every Chromium browser window, in front or behind others:
/// which site it shows. Only Windows has any.
#[cfg(windows)]
pub use sampler::Tabs;

#[cfg(not(windows))]
pub struct Tabs;

#[cfg(not(windows))]
impl Tabs {
    pub fn new() -> Option<Self> {
        None
    }

    pub fn showing(&mut self) -> Vec<(isize, Shown)> {
        Vec::new()
    }
}

/// The Windows part: the window in front, its program, whether the user is
/// present, and the address bar read through UI Automation.
#[cfg(windows)]
mod sampler {
    use std::{
        collections::HashMap,
        mem::ManuallyDrop,
        path::Path,
        sync::{Mutex, PoisonError},
        thread,
        time::{Duration, Instant},
    };

    use windows::{
        Win32::{
            Foundation::{CloseHandle, HWND, LPARAM},
            System::{
                Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx},
                RemoteDesktop::{
                    WTS_CURRENT_SESSION, WTS_SESSIONSTATE_LOCK, WTSFreeMemory, WTSINFOEXW, WTSQuerySessionInformationW,
                    WTSSessionInfoEx,
                },
                Power::{CallNtPowerInformation, ES_DISPLAY_REQUIRED, SystemExecutionState},
                SystemInformation::GetTickCount,
                Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW},
                Variant::{VARENUM, VARIANT, VARIANT_0, VARIANT_0_0, VARIANT_0_0_0, VT_BSTR, VT_I4, VariantClear},
            },
            UI::{
                Accessibility::{
                    CUIAutomation, IUIAutomation, IUIAutomation2, IUIAutomationCondition, IUIAutomationElement,
                    IUIAutomationValuePattern, TreeScope_Descendants, UIA_AutomationIdPropertyId, UIA_ClassNamePropertyId,
                    UIA_ControlTypePropertyId, UIA_EditControlTypeId, UIA_ValuePatternId,
                },
                Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO},
                WindowsAndMessaging::{
                    EnumChildWindows, EnumWindows, GetClassNameW, GetForegroundWindow, GetWindowThreadProcessId, IsWindow,
                    IsWindowVisible, SPI_GETSCREENSAVERRUNNING, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
                },
            },
        },
        core::{BOOL, BSTR, Interface, PWSTR},
    };

    use super::{AWAY_AFTER_MS, BROWSERS, Presence, Retried, Sample, Shown, TALLY, exact_name, has_policy, host_of, record, save};

    const SAMPLE_EVERY: Duration = Duration::from_secs(5);
    const AWAY_AFTER: Duration = Duration::from_millis(AWAY_AFTER_MS as u64);
    const SAVE_EVERY: Duration = Duration::from_secs(60);
    /// Store apps' windows belong to this host; the app is a child window.
    const FRAME_HOST: &str = "applicationframehost.exe";
    /// How often to try UI Automation again after making it failed.
    const MAKE_AGAIN: Duration = Duration::from_secs(5);

    pub fn program_of_window(window: isize) -> Option<String> {
        name_of(pid_of(HWND(window as _))?)
    }

    pub fn exact_program_of_window(window: isize) -> Option<String> {
        exact_program_of_process(pid_of(HWND(window as _))?)
    }

    pub(crate) fn exact_program_of_process(pid: u32) -> Option<String> {
        Some(exact_name(&path_of(pid)?))
    }

    /// Each visible window's program, named just as it would be in front.
    pub(crate) fn visible_programs() -> Vec<String> {
        let mut frames = HashMap::new();
        visible_windows().into_iter().filter_map(|window| program_of(window, &mut frames)).collect()
    }

    pub fn run(file: Option<&Path>) {
        // UI Automation is COM; this thread is its own apartment.
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        // Without UI Automation, programs still count; only sites need it.
        let mut bars = Retried::default();
        let mut frames: HashMap<isize, String> = HashMap::new();
        let mut presence = Presence::default();
        let mut last = Instant::now();
        let mut saved = Instant::now();
        let mut unsaved = false;
        loop {
            thread::sleep(SAMPLE_EVERY);
            // After sleep or hibernation, credit one interval at most.
            let seconds = last.elapsed().min(SAMPLE_EVERY * 2).as_secs_f64();
            last = Instant::now();
            // Without the last input, presence is unknown: skip this sample.
            let Some(idle) = idle() else { continue };
            let now = jiff::Timestamp::now().as_millisecond();
            let off = locked() || screen_saver_running();
            let away = idle >= AWAY_AFTER || off;
            let video = !off && display_kept_on();
            let sample = if away && !video {
                None
            } else {
                let bars = bars.get(Instant::now(), MAKE_AGAIN, || AddressBars::new().ok());
                in_front(bars, &mut frames).map(|(program, host)| Sample { end: now, seconds, program, host, video })
            };
            let last_input = now - idle.as_millis() as i64;
            let present = presence.tick(last_input, away, sample);
            let watched = presence.take_watched();
            if !present.is_empty() || !watched.is_empty() {
                record(present, watched, last_input);
                unsaved = true;
            }
            if unsaved && saved.elapsed() >= SAVE_EVERY {
                if let Some(file) = file {
                    save(file, &TALLY.lock().unwrap());
                }
                saved = Instant::now();
                unsaved = false;
            }
        }
    }

    /// The program in front and, for a browser, the host it shows (None
    /// while the user types in its address bar).
    fn in_front(bars: Option<&mut AddressBars>, frames: &mut HashMap<isize, String>) -> Option<(String, Option<String>)> {
        let window = unsafe { GetForegroundWindow() };
        if window.0.is_null() {
            return None;
        }
        let program = program_of(window, frames)?;
        // The lock screen, in the moment before the session reports locked.
        if program == "lockapp.exe" {
            return None;
        }
        // An installed web app's window, from any Chromium browser: the
        // app, with no address bar. The tray app checks the same way.
        if let Some(id) = crate::webapps::of_window(window.0 as isize) {
            return Some((format!("pwa:{id}"), None));
        }
        let host = match bars {
            // An address being typed isn't a site being visited.
            Some(bars) if BROWSERS.contains(&program.as_str()) => bars.shown_in(window).filter(|s| !s.typing).map(|s| s.host),
            _ => None,
        };
        Some((program, host))
    }

    /// Time since the last keyboard or mouse input; None if Windows can't say.
    fn idle() -> Option<Duration> {
        let mut info = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        // The input first, then the clock, so the clock is never the older.
        if !unsafe { GetLastInputInfo(&mut info) }.as_bool() {
            return None;
        }
        // Both are milliseconds since boot, wrapping every 49.7 days.
        let since = unsafe { GetTickCount() }.wrapping_sub(info.dwTime);
        // An input stamped just after the clock was read, not 49 days ago.
        Some(Duration::from_millis(if since > 0x8000_0000 { 0 } else { since as u64 }))
    }

    /// Whether this session is locked. Input on the lock screen counts as
    /// input, so idle time alone would miss it.
    fn locked() -> bool {
        let mut buffer = PWSTR::null();
        let mut bytes = 0u32;
        if unsafe { WTSQuerySessionInformationW(None, WTS_CURRENT_SESSION, WTSSessionInfoEx, &mut buffer, &mut bytes) }.is_err() {
            return false;
        }
        let info = buffer.0 as *const WTSINFOEXW;
        let locked = !info.is_null()
            && bytes as usize >= size_of::<WTSINFOEXW>()
            && unsafe { (*info).Level == 1 && (*info).Data.WTSInfoExLevel1.SessionFlags == WTS_SESSIONSTATE_LOCK as i32 };
        unsafe { WTSFreeMemory(buffer.0 as _) };
        locked
    }

    /// Whether any program is keeping the display on, as browsers and video
    /// players do while a video plays (and not for music).
    fn display_kept_on() -> bool {
        let mut state = 0u32;
        let asked = unsafe {
            CallNtPowerInformation(SystemExecutionState, None, 0, Some(&mut state as *mut u32 as _), size_of::<u32>() as u32)
        };
        asked.is_ok() && state & ES_DISPLAY_REQUIRED.0 != 0
    }

    #[cfg(test)]
    #[test]
    fn a_program_keeping_the_display_on_shows() {
        use windows::Win32::System::Power::{ES_CONTINUOUS, SetThreadExecutionState};
        // Something else on this PC may be keeping it on already.
        let before = display_kept_on();
        unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED) };
        let during = display_kept_on();
        unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
        assert!(during);
        assert_eq!(display_kept_on(), before);
    }

    fn screen_saver_running() -> bool {
        let mut running = BOOL(0);
        unsafe {
            SystemParametersInfoW(
                SPI_GETSCREENSAVERRUNNING,
                0,
                Some(&mut running as *mut BOOL as _),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        }
        .is_ok()
            && running.as_bool()
    }

    /// The lowercased file name of the program that owns a window. For a
    /// Store app, the app inside its frame, remembered for the moments
    /// while the frame has none (opening, or minimized).
    fn program_of(window: HWND, frames: &mut HashMap<isize, String>) -> Option<String> {
        let program = name_of(pid_of(window)?)?;
        if program != FRAME_HOST {
            return Some(program);
        }
        let key = window.0 as isize;
        match app_in_frame(window) {
            Some(app) => {
                if frames.len() >= 32 {
                    frames.retain(|&k, _| unsafe { IsWindow(Some(HWND(k as _))) }.as_bool());
                }
                frames.insert(key, app.clone());
                Some(app)
            }
            None => Some(frames.get(&key).cloned().unwrap_or(program)),
        }
    }

    fn pid_of(window: HWND) -> Option<u32> {
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
        (pid != 0).then_some(pid)
    }

    /// The program of a Store app's child window: the one owned by another
    /// process than its frame's.
    fn app_in_frame(frame: HWND) -> Option<String> {
        struct Search {
            frame: u32,
            app: Option<u32>,
        }
        unsafe extern "system" fn each(child: HWND, search: LPARAM) -> BOOL {
            let search = unsafe { &mut *(search.0 as *mut Search) };
            match pid_of(child) {
                Some(pid) if pid != search.frame => {
                    search.app = Some(pid);
                    BOOL(0)
                }
                _ => BOOL(1),
            }
        }
        let mut search = Search { frame: pid_of(frame)?, app: None };
        let _ = unsafe { EnumChildWindows(Some(frame), Some(each), LPARAM(&mut search as *mut Search as isize)) };
        name_of(search.app?)
    }

    /// A process's lowercased file name. A process too protected to open
    /// is named from Windows' process list instead.
    fn name_of(pid: u32) -> Option<String> {
        Some(path_of(pid)?.rsplit('\\').next()?.to_lowercase())
    }

    /// A program's path, or its file name alone when Windows won't say.
    fn path_of(pid: u32) -> Option<String> {
        let opened = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok().and_then(|process| {
            let mut buffer = [0u16; 1024];
            let mut len = buffer.len() as u32;
            let named =
                unsafe { QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buffer.as_mut_ptr()), &mut len) };
            let _ = unsafe { CloseHandle(process) };
            named.ok()?;
            Some(String::from_utf16_lossy(&buffer[..len as usize]))
        });
        opened.or_else(|| {
            let pid = sysinfo::Pid::from_u32(pid);
            let mut system = sysinfo::System::new();
            system.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[pid]), true);
            Some(system.process(pid)?.name().to_string_lossy().into_owned())
        })
    }

    /// Finds and reads browsers' address bars, remembering each window's.
    struct AddressBars {
        automation: IUIAutomation,
        /// Chromium's omnibox (class `OmniboxViewViews`, and Brave's own
        /// `BraveOmniboxViewViews`) or Firefox's `urlbar-input`: names that
        /// aren't translated.
        known: IUIAutomationCondition,
        /// Any Edit control, in case a browser renames its address bar.
        edit: IUIAutomationCondition,
        /// The address bar found in each window, by window handle.
        found: HashMap<isize, IUIAutomationElement>,
    }

    /// Held while UI Automation is made, one thread at a time (see `Retried`).
    static MAKING: Mutex<()> = Mutex::new(());

    /// UI Automation, on a thread that has started COM.
    pub(crate) fn automation() -> windows::core::Result<IUIAutomation> {
        let _one_at_a_time = MAKING.lock().unwrap_or_else(PoisonError::into_inner);
        let automation: IUIAutomation = unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }?;
        // A hung browser shouldn't stall sampling for UIA's default 20 s.
        if let Ok(timeouts) = automation.cast::<IUIAutomation2>() {
            let _ = unsafe { timeouts.SetTransactionTimeout(2000) };
            let _ = unsafe { timeouts.SetConnectionTimeout(2000) };
        }
        Ok(automation)
    }

    impl AddressBars {
        fn new() -> windows::core::Result<Self> {
            unsafe {
                let automation = automation()?;
                let mut control = number(UIA_EditControlTypeId.0);
                let edit = automation.CreatePropertyCondition(UIA_ControlTypePropertyId, &control);
                let _ = VariantClear(&mut control);
                let edit = edit?;
                let by_class = |name: &str| {
                    let mut class = text(name);
                    let condition = automation.CreatePropertyCondition(UIA_ClassNamePropertyId, &class);
                    let _ = VariantClear(&mut class);
                    condition
                };
                let omnibox = automation.CreateOrCondition(&by_class("OmniboxViewViews")?, &by_class("BraveOmniboxViewViews")?)?;
                let mut id = text("urlbar-input");
                let urlbar = automation.CreatePropertyCondition(UIA_AutomationIdPropertyId, &id);
                let _ = VariantClear(&mut id);
                let known = automation.CreateAndCondition(&edit, &automation.CreateOrCondition(&omnibox, &urlbar?)?)?;
                Ok(AddressBars { automation, known, edit, found: HashMap::new() })
            }
        }

        /// What a browser window's address bar shows, if it's a site.
        fn shown_in(&mut self, window: HWND) -> Option<Shown> {
            let key = window.0 as isize;
            if let Some(bar) = self.found.get(&key) {
                match read(bar) {
                    Ok(shown) => return shown,
                    // The window's controls were rebuilt: look again.
                    Err(_) => {
                        self.found.remove(&key);
                    }
                }
            }
            let (bar, sure) = self.find(window)?;
            // A guessed Edit control counts only once it shows an address
            // nobody is typing.
            let shown = read(&bar).ok().flatten().filter(|shown| sure || !shown.typing);
            if sure || shown.is_some() {
                if self.found.len() >= 32 {
                    self.found.retain(|&k, _| unsafe { IsWindow(Some(HWND(k as _))) }.as_bool());
                }
                self.found.insert(key, bar);
            }
            shown
        }

        /// The window's address bar, and whether it was found by name.
        /// Chromium's toolbar precedes the page in the tree, so the first
        /// Edit control is the omnibox before any field on the page.
        fn find(&self, window: HWND) -> Option<(IUIAutomationElement, bool)> {
            unsafe {
                let root = self.automation.ElementFromHandle(window).ok()?;
                if let Ok(bar) = root.FindFirst(TreeScope_Descendants, &self.known) {
                    return Some((bar, true));
                }
                root.FindFirst(TreeScope_Descendants, &self.edit).ok().map(|bar| (bar, false))
            }
        }
    }

    /// Reads the front tab of every Chromium browser window.
    pub struct Tabs {
        bars: Retried<AddressBars>,
        /// Windows without an address bar (a pop-out video, a program built
        /// on Chromium), and when that was found: looking through one takes
        /// a while, so it isn't looked through again for `LOOK_AGAIN`.
        barless: HashMap<isize, Instant>,
    }

    const LOOK_AGAIN: Duration = Duration::from_secs(30);

    impl Tabs {
        pub fn new() -> Option<Self> {
            // UI Automation is COM; this thread is its own apartment.
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            Some(Tabs { bars: Retried::default(), barless: HashMap::new() })
        }

        /// Each browser window and what its address bar shows. Firefox is
        /// left out: it reads its policy only as it starts, so reloading its
        /// tabs blocks nothing. So is Chromium, which has no policy.
        pub fn showing(&mut self) -> Vec<(isize, Shown)> {
            self.barless.retain(|_, found| found.elapsed() < LOOK_AGAIN);
            let Some(bars) = self.bars.get(Instant::now(), MAKE_AGAIN, || AddressBars::new().ok()) else {
                return Vec::new();
            };
            let mut tabs = Vec::new();
            for window in chromium_windows() {
                let key = window.0 as isize;
                if self.barless.contains_key(&key) {
                    continue;
                }
                let browser = exact_program_of_window(key).is_some_and(|p| p != "firefox.exe" && has_policy(&p));
                if !browser || crate::webapps::of_window(key).is_some() {
                    continue;
                }
                if let Some(shown) = bars.shown_in(window) {
                    tabs.push((key, shown));
                } else if !bars.found.contains_key(&key) {
                    self.barless.insert(key, Instant::now());
                }
            }
            tabs
        }
    }

    /// Chromium browsers and programs built on Chromium share a window class.
    fn is_chromium(window: &HWND) -> bool {
        let mut class = [0u16; 32];
        let len = unsafe { GetClassNameW(*window, &mut class) } as usize;
        String::from_utf16_lossy(&class[..len]) == "Chrome_WidgetWin_1"
    }

    /// Every visible window of a Chromium browser or a program built on it.
    pub(crate) fn chromium_windows() -> Vec<HWND> {
        visible_windows().into_iter().filter(is_chromium).collect()
    }

    fn visible_windows() -> Vec<HWND> {
        unsafe extern "system" fn each(window: HWND, found: LPARAM) -> BOOL {
            let found = unsafe { &mut *(found.0 as *mut Vec<HWND>) };
            if unsafe { IsWindowVisible(window) }.as_bool() {
                found.push(window);
            }
            BOOL(1)
        }
        let mut found = Vec::new();
        let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut found as *mut Vec<HWND> as isize)) };
        found
    }

    /// The site an address bar shows, if any.
    fn read(bar: &IUIAutomationElement) -> windows::core::Result<Option<Shown>> {
        unsafe {
            let typing = bar.CurrentHasKeyboardFocus()?.as_bool();
            let value: IUIAutomationValuePattern = bar.GetCurrentPatternAs(UIA_ValuePatternId)?;
            Ok(host_of(&value.CurrentValue()?.to_string()).map(|host| Shown { host, typing }))
        }
    }

    /// VARIANTs for property conditions; the caller clears them.
    fn variant(vt: VARENUM, value: VARIANT_0_0_0) -> VARIANT {
        let inner = VARIANT_0_0 { vt, wReserved1: 0, wReserved2: 0, wReserved3: 0, Anonymous: value };
        VARIANT { Anonymous: VARIANT_0 { Anonymous: ManuallyDrop::new(inner) } }
    }

    fn number(n: i32) -> VARIANT {
        variant(VT_I4, VARIANT_0_0_0 { lVal: n })
    }

    fn text(s: &str) -> VARIANT {
        variant(VT_BSTR, VARIANT_0_0_0 { bstrVal: ManuallyDrop::new(BSTR::from(s)) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(s: &str) -> Date {
        s.parse().unwrap()
    }

    #[test]
    fn a_reader_that_failed_to_start_is_made_again_until_it_works() {
        let (began, every) = (Instant::now(), Duration::from_secs(5));
        let mut reader: Retried<&str> = Retried::default();
        let tries = std::cell::Cell::new(0);
        let mut get = |s, works: bool| {
            let made = || {
                tries.set(tries.get() + 1);
                works.then_some("reader")
            };
            reader.get(began + Duration::from_secs(s), every, made).map(|r| *r)
        };
        // Failed at start, as when two threads made UI Automation at once.
        assert_eq!(get(0, false), None);
        // Not tried again every second: making it can take a while.
        assert_eq!(get(1, true), None);
        assert_eq!(get(4, true), None);
        assert_eq!(get(5, false), None);
        // Failing again starts the wait over.
        assert_eq!(get(6, true), None);
        assert_eq!(get(10, true), Some("reader"));
        // Once made, it's kept.
        assert_eq!(get(11, false), Some("reader"));
        assert_eq!(get(60, false), Some("reader"));
        assert_eq!(tries.get(), 3);
    }

    #[test]
    fn hosts_come_from_what_address_bars_show() {
        assert_eq!(host_of("google.com/url?q=https://youtube.com").as_deref(), Some("google.com"));
        assert_eq!(host_of("reddit.com/?u=https://a.b").as_deref(), Some("reddit.com"));
        assert_eq!(host_of("youtube.com/watch?v=abc").as_deref(), Some("youtube.com"));
        assert_eq!(host_of("https://www.Example.COM/a#b").as_deref(), Some("example.com"));
        assert_eq!(host_of("http://user@news.ycombinator.com:8080/item").as_deref(), Some("news.ycombinator.com"));
        assert_eq!(host_of("  m.youtube.com  ").as_deref(), Some("m.youtube.com"));
        assert_eq!(host_of("192.168.1.1:8080/admin").as_deref(), Some("192.168.1.1"));
        assert_eq!(host_of("localhost:3000").as_deref(), Some("localhost"));
        assert_eq!(host_of("bücher.de/x").as_deref(), Some("bücher.de"));
    }

    #[test]
    fn search_text_and_browser_pages_are_not_hosts() {
        for text in ["", "how to cook rice", "chrome://settings", "edge://newtab", "about:blank", "file:///C:/notes.txt", "3.14", "rice", "www.", "-a.com"] {
            assert_eq!(host_of(text), None, "{text}");
        }
    }

    #[test]
    fn program_members_name_programs_and_web_apps_as_the_tally_does() {
        assert_eq!(program_member("win:Obsidian.exe").as_deref(), Some("obsidian.exe"));
        assert_eq!(program_member("pwa:ilhgkbbfojbpmbkpdlahhfmlnnmdgjgb").as_deref(), Some("pwa:ilhgkbbfojbpmbkpdlahhfmlnnmdgjgb"));
        assert_eq!(program_member("pwa:"), None);
        assert_eq!(program_member("site:readwise.io"), None);
        assert_eq!(program_member("md.obsidian"), None);
    }

    #[test]
    fn site_members_match_their_domain_and_subdomains() {
        let youtube = site_member("site:YouTube.com").unwrap();
        assert_eq!(youtube, "youtube.com");
        assert_eq!(site_member("site:www.reddit.com").as_deref(), Some("reddit.com"));
        assert_eq!(site_member("win:brave.exe"), None);
        assert!(matches("youtube.com", &youtube));
        assert!(matches("m.youtube.com", &youtube));
        assert!(!matches("notyoutube.com", &youtube));
        assert!(!matches("youtube.com.evil.net", &youtube));
    }

    #[test]
    fn an_allowed_site_stays_open_inside_a_blocked_one() {
        let blocked = vec!["youtube.com".to_string()];
        let allowed = vec!["music.youtube.com".to_string()];

        assert_eq!(blocking("www.youtube.com", &blocked, &allowed).as_deref(), Some("youtube.com"));
        assert_eq!(blocking("m.youtube.com", &blocked, &allowed).as_deref(), Some("youtube.com"));
        assert_eq!(blocking("music.youtube.com", &blocked, &allowed), None);
        assert_eq!(blocking("x.music.youtube.com", &blocked, &allowed), None);
        assert_eq!(blocking("example.com", &blocked, &allowed), None);
        // A blocked entry more specific than the Allowed one wins again.
        let deeper = vec!["youtube.com".to_string(), "live.music.youtube.com".to_string()];
        assert_eq!(blocking("live.music.youtube.com", &deeper, &allowed).as_deref(), Some("live.music.youtube.com"));
    }

    #[test]
    fn early_hours_belong_to_the_day_before() {
        let zone = TimeZone::get("America/Los_Angeles").unwrap();
        let six = Time::constant(6, 0, 0, 0);
        let at = |s: &str| s.parse::<jiff::civil::DateTime>().unwrap().to_zoned(zone.clone()).unwrap().timestamp();
        assert_eq!(day_and_hour(at("2026-10-10T05:59"), &zone, six), (day("2026-10-09"), 5));
        assert_eq!(day_and_hour(at("2026-10-10T06:00"), &zone, six), (day("2026-10-10"), 6));
        assert_eq!(day_and_hour(at("2026-10-10T23:30"), &zone, six), (day("2026-10-10"), 23));
        assert_eq!(day_and_hour(at("2026-10-11T00:10"), &zone, six), (day("2026-10-10"), 0));
    }

    /// Time on a site, where only the totals matter.
    fn visit(tally: &mut Tally, day: Date, hour: usize, host: &str, browser: &str, seconds: f64) {
        tally.record(day, hour, 0, browser, Some(host), seconds);
    }

    #[test]
    fn chromium_is_told_apart_from_google_chrome() {
        assert_eq!(exact_name(r"C:\Program Files\Google\Chrome\Application\chrome.exe"), "chrome.exe");
        assert_eq!(exact_name(r"C:\Users\a\AppData\Local\Google\Chrome SxS\Application\chrome.exe"), "chrome.exe");
        assert_eq!(exact_name("chrome.exe"), "chrome.exe");
        for path in [r"C:\Users\a\AppData\Local\Chromium\Application\chrome.exe", r"D:\Google\ChromeFork\Chrome.exe"] {
            let name = exact_name(path);
            assert_eq!(name, path.to_lowercase());
            assert!(is_chromium_itself(&name) && !has_policy(&name));
        }
        assert!(!is_chromium_itself("chrome.exe"));
        assert_eq!(exact_name(r"C:\Users\a\AppData\Local\Vivaldi\Application\Vivaldi.exe"), "vivaldi.exe");
    }

    #[test]
    fn tallies_add_up_by_domain_and_skip_counted_browsers() {
        let mut tally = Tally::new();
        let today = day("2026-10-10");
        visit(&mut tally, today, 9, "docs.google.com", "brave.exe", 300.0);
        visit(&mut tally, today, 9, "docs.google.com", "brave.exe", 5.0);
        visit(&mut tally, today, 10, "google.com", "chrome.exe", 60.0);
        visit(&mut tally, today, 10, "youtube.com", "brave.exe", 120.0);
        visit(&mut tally, today, 11, "m.youtube.com", "firefox.exe", 60.0);
        let google = vec!["google.com".to_string()];
        assert_eq!(tally.seconds_on(today, &google, &google, &[]), 365.0);
        // Chrome is a member of the source already, so its site time isn't added twice.
        assert_eq!(tally.seconds_on(today, &google, &google, &["chrome.exe".into()]), 305.0);
        assert_eq!(tally.seconds_on(day("2026-10-09"), &google, &google, &[]), 0.0);
        let blocked = vec!["youtube.com".to_string(), "m.youtube.com".to_string()];
        assert_eq!(
            tally.seconds_by_domain(today, &blocked, &[]),
            vec![("m.youtube.com".to_string(), 60.0), ("youtube.com".to_string(), 120.0)]
        );
        assert_eq!(tally.hosts["docs.google.com"]["brave.exe"][9], 305.0);
    }

    #[test]
    fn a_blocked_sites_time_is_the_sites_and_not_its_blocked_browsers() {
        let mut tally = Tally::new();
        let today = day("2026-10-10");
        tally.record(today, 9, 0, "msedge.exe", None, 60.0);
        visit(&mut tally, today, 9, "m.youtube.com", "msedge.exe", 600.0);
        visit(&mut tally, today, 10, "music.youtube.com", "msedge.exe", 120.0);
        visit(&mut tally, today, 10, "github.com", "msedge.exe", 30.0);
        visit(&mut tally, today, 11, "youtube.com", "brave.exe", 300.0);
        tally.record(today, 11, 0, "steam.exe", None, 90.0);
        tally.record(today, 11, 0, "obsidian.exe", None, 45.0);
        let list = |items: &[&str]| items.iter().map(|i| i.to_string()).collect::<Vec<_>>();
        let seconds = |items: &[(&str, f64)]| items.iter().map(|(k, s)| (k.to_string(), *s)).collect::<BTreeMap<_, _>>();
        let (youtube, music) = (list(&["youtube.com"]), list(&["music.youtube.com"]));
        // Edge keeps its new tab, the Allowed site, and the site on no blocklist.
        let split = tally.distraction(today, &list(&["msedge.exe", "steam.exe"]), &youtube, &music);
        assert_eq!(split.programs, seconds(&[("msedge.exe", 210.0), ("steam.exe", 90.0)]));
        assert_eq!(split.sites, seconds(&[("youtube.com", 900.0)]));
        // With no browser blocked, the site's time is the same.
        let split = tally.distraction(today, &list(&["steam.exe"]), &youtube, &music);
        assert_eq!(split.programs, seconds(&[("steam.exe", 90.0)]));
        assert_eq!(split.sites, seconds(&[("youtube.com", 900.0)]));
        // With no site blocked, the browser keeps all its time.
        let split = tally.distraction(today, &list(&["msedge.exe"]), &[], &music);
        assert_eq!(split.programs, seconds(&[("msedge.exe", 810.0)]));
        assert_eq!(tally.distraction(day("2026-10-09"), &list(&["msedge.exe"]), &youtube, &[]), Distraction::default());
    }

    #[test]
    fn a_host_earns_only_for_the_source_with_the_longest_match() {
        let mut tally = Tally::new();
        let today = day("2026-10-10");
        visit(&mut tally, today, 9, "read.readwise.io", "brave.exe", 600.0);
        visit(&mut tally, today, 9, "readwise.io", "brave.exe", 120.0);
        visit(&mut tally, today, 9, "x.read.readwise.io", "chrome.exe", 60.0);
        let reading = vec!["read.readwise.io".to_string()];
        let review = vec!["readwise.io".to_string()];
        let all = vec!["readwise.io".to_string(), "read.readwise.io".to_string()];
        assert_eq!(tally.seconds_on(today, &reading, &all, &[]), 660.0);
        assert_eq!(tally.seconds_on(today, &review, &all, &[]), 120.0);
        // Alone, the shorter domain covers its subdomains.
        assert_eq!(tally.seconds_on(today, &review, &review, &[]), 780.0);
    }

    #[test]
    fn every_sample_counts_for_its_program_and_sites_never_exceed_their_browser() {
        let mut tally = Tally::new();
        let today = day("2026-10-10");
        tally.record(today, 9, 1_000, "obsidian.exe", None, 5.0);
        tally.record(today, 9, 1_005, "obsidian.exe", None, 5.0);
        tally.record(today, 9, 1_010, "brave.exe", Some("github.com"), 5.0);
        // A browser page with no site (a new tab) still counts for the browser.
        tally.record(today, 10, 1_015, "brave.exe", None, 5.0);
        assert_eq!(tally.seconds_by_program(today), vec![("brave.exe".to_string(), 10.0), ("obsidian.exe".to_string(), 10.0)]);
        let hours = tally.hours_by_program(today);
        assert_eq!((hours["brave.exe"][9], hours["brave.exe"][10], hours["obsidian.exe"][9]), (5.0, 5.0, 10.0));
        assert!(tally.hours_by_program(day("2026-10-09")).is_empty());
        assert_eq!(tally.seconds_by_domain(today, &["github.com".into()], &[]), vec![("github.com".to_string(), 5.0)]);
        assert!(tally.seconds_by_program(day("2026-10-09")).is_empty());
    }

    #[test]
    fn a_new_day_drops_the_old_one() {
        let mut tally = Tally::new();
        tally.record(day("2026-10-09"), 22, 0, "brave.exe", Some("reddit.com"), 60.0);
        tally.record(day("2026-10-09"), 22, 0, "steam.exe", None, 60.0);
        tally.record(day("2026-10-10"), 7, 0, "brave.exe", Some("github.com"), 5.0);
        // The clock went back: ignored.
        tally.record(day("2026-10-09"), 23, 0, "brave.exe", Some("reddit.com"), 60.0);
        assert_eq!(tally.day, Some(day("2026-10-10")));
        assert_eq!(tally.hosts.keys().collect::<Vec<_>>(), vec!["github.com"]);
        assert_eq!(tally.seconds_by_program(day("2026-10-10")), vec![("brave.exe".to_string(), 5.0)]);
    }

    #[test]
    fn final_reports_keep_the_same_app_time_and_focus_spans_across_sleep_and_restart() {
        let mut tally = Tally::new();
        let yesterday = day("2026-10-09");
        let today = day("2026-10-10");
        tally.record(yesterday, 22, 120, "editor.exe", None, 120.0);
        tally.touch(yesterday, 110);
        tally.watch(yesterday, 22, 180, "player.exe", 60.0);
        // On waking, the Ledger can turn before the first new sample.
        let mut awake = parse(&serde_json::to_string(&tally).unwrap()).unwrap();
        assert_eq!(awake.activity(yesterday).unwrap().day, yesterday);
        assert!(awake.activity(today).is_none());
        awake.record(today, 7, 36000, "editor.exe", None, 30.0);
        let again = parse(&serde_json::to_string(&awake).unwrap()).unwrap();
        let ended = again.activity(yesterday).unwrap();
        assert_eq!(ended.hours, tally.hours_by_program(yesterday));
        assert_eq!(ended.timeline, tally.timeline(yesterday));
        assert_eq!(ended.spans, tally.spans_on(yesterday));
        assert_eq!(again.hours_by_program(today)["editor.exe"][7], 30.0);
        assert!(again.timeline(today).touched.is_empty());
    }

    #[test]
    fn the_day_that_ended_keeps_its_totals_for_one_last_report() {
        let mut tally = Tally::new();
        tally.record(day("2026-10-09"), 22, 100, "obsidian.exe", None, 60.0);
        tally.record(day("2026-10-09"), 22, 160, "brave.exe", Some("readwise.io"), 30.0);
        tally.record(day("2026-10-10"), 7, 200, "obsidian.exe", None, 5.0);
        let ended = tally.holding(day("2026-10-09")).expect("the Day that ended");
        assert_eq!(
            ended.seconds_by_program(day("2026-10-09")),
            vec![("brave.exe".to_string(), 30.0), ("obsidian.exe".to_string(), 60.0)]
        );
        let readwise = vec!["readwise.io".to_string()];
        assert_eq!(ended.seconds_on(day("2026-10-09"), &readwise, &readwise, &[]), 30.0);
        assert!(ended.ended.is_none());
        assert!(tally.holding(day("2026-10-08")).is_none());

        // Saved and loaded, as across a restart overnight.
        let mut again = parse(&serde_json::to_string(&tally).unwrap()).unwrap();
        assert_eq!(again.holding(day("2026-10-09")).unwrap().seconds_by_program(day("2026-10-09")).len(), 2);
        // A file from before it was kept loads without one.
        assert!(parse(r#"{"day":"2026-10-10","hosts":{}}"#).unwrap().ended.is_none());

        // The next Day turning replaces it.
        again.record(day("2026-10-11"), 7, 300, "steam.exe", None, 5.0);
        assert!(again.holding(day("2026-10-09")).is_none());
        assert_eq!(again.holding(day("2026-10-10")).unwrap().seconds_by_program(day("2026-10-10")), vec![("obsidian.exe".to_string(), 5.0)]);
    }

    #[test]
    fn samples_of_one_program_and_host_join_into_spans() {
        let mut tally = Tally::new();
        let today = day("2026-10-10");
        for end in [1_000, 1_005, 1_010] {
            tally.record(today, 9, end, "brave.exe", Some("readwise.io"), 5.0);
        }
        tally.record(today, 9, 1_015, "brave.exe", Some("github.com"), 5.0);
        tally.record(today, 9, 1_020, "obsidian.exe", None, 5.0);
        tally.record(today, 9, 1_025, "obsidian.exe", None, 5.0);
        // Away for a while, then back in the same program: a new span.
        tally.record(today, 9, 1_100, "obsidian.exe", None, 5.0);
        let spans: Vec<(String, Option<String>, i64, i64)> =
            tally.spans_on(today).into_iter().map(|s| (s.program, s.host, s.from, s.to)).collect();
        let want = [
            ("brave.exe", Some("readwise.io"), 995, 1_010),
            ("brave.exe", Some("github.com"), 1_010, 1_015),
            ("obsidian.exe", None, 1_015, 1_025),
            ("obsidian.exe", None, 1_095, 1_100),
        ];
        assert_eq!(spans, want.map(|(p, h, a, b)| (p.to_string(), h.map(String::from), a, b)).to_vec());
        assert!(tally.spans_on(day("2026-10-09")).is_empty());
        // A new Day starts with only its own.
        tally.record(day("2026-10-11"), 7, 2_000, "obsidian.exe", None, 5.0);
        assert_eq!(tally.spans_on(day("2026-10-11")).len(), 1);
    }

    #[test]
    fn a_tally_saved_before_spans_still_loads() {
        let old = r#"{"day":"2026-10-10","hosts":{"github.com":{"brave.exe":[0,0,0,0,0,0,0,0,0,60,0,0,0,0,0,0,0,0,0,0,0,0,0,0]}}}"#;
        let tally = parse(old).unwrap();
        assert_eq!(tally.seconds_by_domain(day("2026-10-10"), &["github.com".into()], &[]), vec![("github.com".to_string(), 60.0)]);
        assert!(tally.spans.is_empty());
        assert!(tally.activity(day("2026-10-10")).is_none());
    }

    #[test]
    fn a_tally_saved_when_only_sites_were_measured_counts_its_browsers() {
        let old = r#"{"day":"2026-10-10","hosts":{"github.com":{"brave.exe":[0,0,0,0,0,0,0,0,0,60,0,0,0,0,0,0,0,0,0,0,0,0,0,0]},"readwise.io":{"brave.exe":[0,0,0,0,0,0,0,0,0,30,0,0,0,0,0,0,0,0,0,0,0,0,0,0],"msedge.exe":[0,0,0,0,0,0,0,0,0,0,10,0,0,0,0,0,0,0,0,0,0,0,0,0]}},"spans":[{"host":"github.com","browser":"brave.exe","from":100,"to":160}]}"#;
        let mut tally = parse(old).unwrap();
        let today = day("2026-10-10");
        assert_eq!(tally.seconds_by_program(today), vec![("brave.exe".to_string(), 90.0), ("msedge.exe".to_string(), 10.0)]);
        let span = Span { program: "brave.exe".into(), host: Some("github.com".into()), from: 100, to: 160, watched: false };
        assert_eq!(tally.spans_on(today), vec![span]);
        // Saved again, a span says `program`, and a program's span has no host.
        tally.record(today, 10, 500, "obsidian.exe", None, 5.0);
        let text = serde_json::to_string(&tally).unwrap();
        assert!(text.contains(r#"{"program":"brave.exe","host":"github.com","from":100,"to":160}"#), "{text}");
        assert!(text.contains(r#"{"program":"obsidian.exe","from":495,"to":500}"#), "{text}");
        assert_eq!(parse(&text), Some(tally));
    }

    #[test]
    fn the_day_start_is_kept_across_days_and_restarts() {
        let mut tally = Tally::new();
        tally.day_start = Some(DayStart { zone: "America/Los_Angeles".into(), at: "07:30".into() });
        tally.record(day("2026-10-10"), 9, 1_000, "code.exe", None, 5.0);
        tally.record(day("2026-10-11"), 9, 2_000, "code.exe", None, 5.0);
        let again = parse(&serde_json::to_string(&tally).unwrap()).unwrap();
        let (zone, at) = again.day_start.as_ref().and_then(DayStart::resolve).unwrap();
        assert_eq!((zone.iana_name(), at), (Some("America/Los_Angeles"), Time::constant(7, 30, 0, 0)));
        // A file saved before it was kept has none.
        assert_eq!(parse(r#"{"day":"2026-10-10","hosts":{}}"#).unwrap().day_start, None);
    }

    #[test]
    fn the_tally_survives_a_restart() {
        let dir = std::env::temp_dir().join(format!("voucher-sites-{}", std::process::id()));
        let file = dir.join("sites.json");
        let mut tally = Tally::new();
        tally.record(day("2026-10-10"), 14, 1_000, "msedge.exe", Some("github.com"), 42.5);
        tally.record(day("2026-10-10"), 14, 1_005, "code.exe", None, 5.0);
        save(&file, &tally);
        assert_eq!(load(&file), Some(tally));
        let _ = fs::remove_dir_all(dir);
    }

    fn sample(end_s: i64, program: &str) -> Sample {
        Sample { end: end_s * 1000, seconds: 5.0, program: program.into(), host: None, video: false }
    }

    fn ends(samples: &[Sample]) -> Vec<i64> {
        samples.iter().map(|s| s.end / 1000).collect()
    }

    #[test]
    fn samples_with_input_during_them_count_at_once() {
        let mut presence = Presence::default();
        // Typing: the last input falls inside each sample.
        assert_eq!(ends(&presence.tick(98_000, false, Some(sample(100, "code.exe")))), vec![100]);
        assert_eq!(ends(&presence.tick(104_000, false, Some(sample(105, "code.exe")))), vec![105]);
    }

    #[test]
    fn samples_after_the_last_input_wait_for_the_next() {
        let mut presence = Presence::default();
        // Reading without touching anything since 100 s.
        for end in [105, 110, 115] {
            assert!(presence.tick(100_000, false, Some(sample(end, "obsidian.exe"))).is_empty());
        }
        // A scroll at 117 s shows the user was there all along.
        assert_eq!(ends(&presence.tick(117_000, false, Some(sample(120, "obsidian.exe")))), vec![105, 110, 115, 120]);
    }

    #[test]
    fn going_away_drops_the_time_since_the_last_input() {
        let mut presence = Presence::default();
        assert_eq!(ends(&presence.tick(99_000, false, Some(sample(100, "code.exe")))), vec![100]);
        for end in (105..=275).step_by(5) {
            assert!(presence.tick(99_000, false, Some(sample(end, "code.exe"))).is_empty());
        }
        // 3 minutes without input: away, as of the last input.
        assert!(presence.tick(99_000, true, None).is_empty());
        // Back later: only new time counts.
        assert_eq!(ends(&presence.tick(400_000, false, Some(sample(401, "code.exe")))), vec![401]);
    }

    #[test]
    fn input_long_after_a_sample_does_not_confirm_it() {
        let mut presence = Presence::default();
        // Reading since 100 s, then the PC sleeps before 3 minutes pass.
        assert!(presence.tick(100_000, false, Some(sample(105, "obsidian.exe"))).is_empty());
        // The key that wakes it, an hour later: the user was away in between.
        assert_eq!(ends(&presence.tick(3_700_000, false, Some(sample(3_702, "obsidian.exe")))), vec![3_702]);
    }

    #[test]
    fn waking_up_keeps_a_pending_video_in_the_day_before_sleep() {
        let mut presence = Presence::default();
        let video = Sample { video: true, ..sample(100, "player.exe") };
        assert!(presence.tick(95_000, false, Some(video)).is_empty());
        let present = presence.tick(3_700_000, false, Some(sample(3_702, "editor.exe")));
        let mut tally = Tally::new();
        record_batch(&mut tally, &TimeZone::UTC, Time::constant(1, 0, 0, 0), present, presence.take_watched(), 3_700_000);
        let before = tally.activity(day("1969-12-31")).unwrap();
        assert_eq!(before.hours["player.exe"][0], 5.0);
        assert!(before.spans.is_empty());
        let after = tally.activity(day("1970-01-01")).unwrap();
        assert_eq!(after.hours.len(), 1);
        assert_eq!(after.hours["editor.exe"][1], 5.0);
    }

    #[test]
    fn a_wake_up_with_nothing_in_front_still_keeps_the_video_before_it() {
        let mut tally = Tally::new();
        let video = Sample { video: true, ..sample(100, "player.exe") };
        record_batch(&mut tally, &TimeZone::UTC, Time::constant(1, 0, 0, 0), vec![], vec![video], 3_700_000);
        assert_eq!(tally.activity(day("1969-12-31")).unwrap().hours["player.exe"][0], 5.0);
    }

    #[test]
    fn a_video_counts_without_input_but_only_for_all_apps() {
        let video = |end| Sample { video: true, ..sample(end, "vlc.exe") };
        let mut presence = Presence::default();
        assert_eq!(ends(&presence.tick(99_000, false, Some(video(100)))), vec![100]);
        // No input for 3 minutes: those and the ones after only have the video.
        assert!(presence.tick(99_000, false, Some(video(105))).is_empty());
        assert!(presence.take_watched().is_empty());
        assert!(presence.tick(99_000, true, Some(video(280))).is_empty());
        assert_eq!(ends(&presence.take_watched()), vec![105, 280]);
        // The same without a video counts nowhere.
        assert!(presence.tick(99_000, true, Some(sample(285, "vlc.exe"))).is_empty());
        assert!(presence.take_watched().is_empty());

        let today = day("2026-12-19");
        let mut tally = Tally::new();
        tally.record(today, 20, 1_000, "vlc.exe", None, 100.0);
        tally.touch(today, 990);
        tally.watch(today, 20, 1_600, "vlc.exe", 600.0);
        assert_eq!(tally.seconds_by_program(today), vec![("vlc.exe".to_string(), 100.0)]);
        assert_eq!(tally.spans_on(today).len(), 1);
        assert_eq!(tally.hours_by_program(today)["vlc.exe"][20], 700.0);
        let timeline = tally.timeline(today);
        assert_eq!(timeline.front["vlc.exe"], vec![(900, 1_600)]);
        assert_eq!(timeline.touched, vec![(990, 1_020)]);
    }

    #[test]
    fn the_timeline_splits_by_program_and_joins_inputs_close_together() {
        let today = day("2026-12-19");
        let mut tally = Tally::new();
        tally.record(today, 9, 105, "brave.exe", Some("github.com"), 5.0);
        tally.record(today, 9, 110, "brave.exe", Some("youtube.com"), 5.0);
        tally.record(today, 9, 115, "code.exe", None, 5.0);
        tally.record(today, 9, 120, "brave.exe", None, 5.0);
        for at in [100, 120, 200] {
            tally.touch(today, at);
        }
        let timeline = tally.timeline(today);
        assert_eq!(timeline.front["brave.exe"], vec![(100, 110), (115, 120)]);
        assert_eq!(timeline.front["code.exe"], vec![(110, 115)]);
        assert_eq!(timeline.touched, vec![(100, 150), (200, 230)]);
        // Neither an old input nor an old video brings back the Day before.
        tally.touch(day("2026-12-18"), 90);
        tally.watch(day("2026-12-18"), 9, 95, "vlc.exe", 5.0);
        assert_eq!(tally.timeline(today), timeline);
        assert_eq!(tally.timeline(day("2026-12-18")), Timeline::default());
        tally.touch(day("2026-12-20"), 90_000);
        assert!(tally.timeline(day("2026-12-20")).front.is_empty());
    }

    #[test]
    fn a_clock_set_back_never_makes_a_stretch_run_backward() {
        let today = day("2026-12-19");
        let mut tally = Tally::new();
        tally.record(today, 10, 10_300, "brave.exe", Some("a.com"), 300.0);
        tally.record(today, 9, 7_000, "brave.exe", Some("b.com"), 300.0);
        tally.record(today, 9, 7_005, "code.exe", None, 5.0);
        let timeline = tally.timeline(today);
        assert_eq!(timeline.front["brave.exe"], vec![(10_000, 10_300), (6_700, 7_000)]);
        assert!(timeline.front.values().flatten().all(|(a, b)| a < b));
    }

    #[test]
    fn locking_keeps_what_came_before_the_last_input() {
        let mut presence = Presence::default();
        assert!(presence.tick(90_000, false, Some(sample(100, "code.exe"))).is_empty());
        // Win+L at 103 s, then locked: the sample before it counts, nothing after.
        assert_eq!(ends(&presence.tick(103_000, true, None)), vec![100]);
        assert!(presence.tick(103_000, true, None).is_empty());
    }
}
