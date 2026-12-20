//! Every app's minutes, hour by hour: what the Distraction time card's All
//! apps view draws. Each device says when it had each app in front, and no
//! moment counts on two of them (ADR 0023). Kept apart from the rest of the Ledger
//! (ADR 0022): nothing here earns, spends, blocks, or counts toward a goal,
//! there is far more of it, and a device sends it every few minutes, which
//! would otherwise count as a change every waiting device has to hear about.

use std::collections::{BTreeMap, BTreeSet};

use jiff::{Timestamp, ToSpan, civil::Date, tz::TimeZone};
use serde::{Deserialize, Serialize};

use crate::{LOG_DAYS, days_before};

/// Every app's minutes, by Day, then device, then package.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AppTime {
    #[serde(default)]
    days: BTreeMap<Date, BTreeMap<String, Minutes>>,
    /// What each package in `days` is called, as a device last said.
    #[serde(default)]
    apps: BTreeMap<String, App>,
    /// What each device in `days` last said it is, once it has.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    devices: BTreeMap<String, Device>,
    /// When each device had its apps in front on the last [`TIMELINE_DAYS`],
    /// from those that say so.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    timelines: BTreeMap<Date, BTreeMap<String, Timeline>>,
}

/// When one device had each app in front on a Day, and when someone touched
/// it, as [start, end) in Unix seconds, oldest first.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Timeline {
    /// By package. A device has one app in front at a time.
    pub front: BTreeMap<String, Vec<(i64, i64)>>,
    /// Taps, scrolls, and typing close together make one stretch.
    #[serde(default)]
    pub touched: Vec<(i64, i64)>,
}

/// What a device calls itself, for All apps to switch between them by.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Device {
    pub name: String,
    #[serde(default)]
    pub tablet: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pc: bool,
}

/// Minutes per clock hour (24, midnight first), by package.
type Minutes = BTreeMap<String, Vec<u32>>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct App {
    pub label: String,
    /// Android calls it a game, so a blocklist that blocks every game blocks it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub game: bool,
    /// Nothing to open it by (a part of Android), or Voucher itself: not one to block.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub part: bool,
}

/// One device's minutes in every app for one Day, replacing its last report.
#[derive(Debug, Clone, Deserialize)]
pub struct AppReport {
    pub device: String,
    pub day: Date,
    /// By package.
    pub minutes: Minutes,
    /// Who each package is, by package.
    pub apps: BTreeMap<String, App>,
    /// Which device this is; none from the first Voucher to report, which didn't say.
    #[serde(default)]
    pub from: Option<Device>,
    /// Exact times; none from a Voucher too old to send them.
    #[serde(default)]
    pub timeline: Option<Timeline>,
}

/// A device reporting nothing for this many Days is left out of the ones to switch to.
const DEVICE_DAYS: i64 = 7;

/// How many Days' exact times are kept: more than the 8 Days back a device
/// sends, so they are all in before a Day is settled.
const TIMELINE_DAYS: i64 = 14;

/// How long a touch lasts, as on the devices.
const TOUCH_SECONDS: i64 = 30;

/// Most stretches of a device's Day kept; one with more has only its minutes.
const MAX_STRETCHES: usize = 20_000;

/// Every device's Days as one, for the All apps view.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AllApps {
    pub days: BTreeMap<Date, Minutes>,
    pub apps: BTreeMap<String, App>,
    /// The first Day kept, however far back was asked for.
    pub first: Option<Date>,
}

/// One device's Days, for a Voucher from before they were counted as one.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DeviceApps {
    pub days: BTreeMap<Date, Minutes>,
    pub apps: BTreeMap<String, App>,
    /// The first Day kept for it, however far back was asked for.
    pub first: Option<Date>,
    /// Every device that reported lately and said what it is, by id.
    pub devices: BTreeMap<String, Device>,
}

impl AppTime {
    /// Keeps a report, and forgets Days as old as the log does. Any Day the
    /// log still covers is taken, so a new device can send the Days Android
    /// already has. False if refused: a Day outside that, an hour over 60
    /// minutes, or an app without a name.
    pub fn report(&mut self, report: AppReport, today: Date, zone: &TimeZone) -> bool {
        let oldest = days_before(today, LOG_DAYS);
        let sane = report.minutes.iter().all(|(package, hours)| {
            hours.len() == 24 && hours.iter().all(|&m| m <= 60) && report.apps.contains_key(package)
        });
        if !sane || report.day < oldest || report.day > today {
            return false;
        }
        let mut minutes = report.minutes;
        minutes.retain(|_, hours| hours.iter().any(|&m| m > 0));
        if let Some(from) = report.from {
            self.devices.insert(report.device.clone(), from);
        }
        // Once an app is uninstalled, the device knows only its package: what
        // it was called (and whether it's a game) is kept.
        for (package, app) in report.apps {
            if app.label != package || !self.apps.contains_key(&package) {
                self.apps.insert(package, app);
            }
        }
        // Times that can't be right are left out, not refused: the device would
        // send the same ones again, and its minutes still count.
        let timeline = report.timeline.filter(|t| t.fits(report.day, zone));
        let timelines = self.timelines.entry(report.day).or_default();
        let before = timelines.remove(&report.device);
        if let Some(mut timeline) = timeline {
            timeline
                .front
                .retain(|package, _| minutes.contains_key(package));
            // A device can send a Day again after it has forgotten its touches.
            timeline
                .touched
                .extend(before.into_iter().flat_map(|t| t.touched));
            timeline.touched = joined(timeline.touched);
            timelines.insert(report.device.clone(), timeline);
        }
        self.days
            .entry(report.day)
            .or_default()
            .insert(report.device, minutes);
        self.days = self.days.split_off(&oldest);
        self.settle(days_before(today, TIMELINE_DAYS), zone);
        let used: BTreeSet<&String> = self
            .days
            .values()
            .flat_map(|devices| devices.values().flat_map(BTreeMap::keys))
            .collect();
        self.apps.retain(|package, _| used.contains(package));
        let days = &self.days;
        self.devices
            .retain(|id, _| days.values().any(|devices| devices.contains_key(id)));
        true
    }

    /// Replaces each device's minutes on Days before `from` with the ones
    /// counted for it, and forgets those Days' exact times.
    fn settle(&mut self, from: Date, zone: &TimeZone) {
        let kept = self.timelines.split_off(&from);
        for (day, timelines) in std::mem::replace(&mut self.timelines, kept) {
            if let Some(devices) = self.days.get_mut(&day) {
                devices.extend(counted(&timelines, zone));
            }
        }
        self.timelines.retain(|_, devices| !devices.is_empty());
    }

    /// Every device's Days from `from` to `to`, both included, added up with
    /// no moment counted on two of them, and the apps in them. A device that
    /// sent only minutes has them added, as long as an hour stays within 60.
    pub fn together(&self, from: Date, to: Date, zone: &TimeZone) -> AllApps {
        let mut days = BTreeMap::new();
        for (day, devices) in self
            .days
            .iter()
            .filter(|(day, _)| (from..=to).contains(day))
        {
            let exact = self
                .timelines
                .get(day)
                .map(|t| counted(t, zone))
                .unwrap_or_default();
            let mut sum = Minutes::new();
            for (device, minutes) in devices {
                for (package, hours) in exact.get(device).unwrap_or(minutes) {
                    let total = sum.entry(package.clone()).or_insert_with(|| vec![0; 24]);
                    total.iter_mut().zip(hours).for_each(|(t, h)| *t += h);
                }
            }
            fit_hours(&mut sum);
            days.insert(*day, sum);
        }
        AllApps {
            apps: self.apps_in(&days),
            days,
            first: self.days.keys().next().copied(),
        }
    }

    /// Who the packages in `days` are.
    fn apps_in(&self, days: &BTreeMap<Date, Minutes>) -> BTreeMap<String, App> {
        self.apps
            .iter()
            .filter(|(package, _)| days.values().any(|m| m.contains_key(*package)))
            .map(|(package, app)| (package.clone(), app.clone()))
            .collect()
    }

    /// One device's Days from `from` to `to`, both included, and the apps in
    /// them. A Day it never reported is left out.
    pub fn of_device(&self, device: &str, from: Date, to: Date, today: Date) -> DeviceApps {
        let days: BTreeMap<Date, Minutes> = self
            .days
            .iter()
            .filter(|(day, _)| (from..=to).contains(day))
            .filter_map(|(day, devices)| Some((*day, devices.get(device)?.clone())))
            .collect();
        let first = self.days.iter().find(|(_, d)| d.contains_key(device));
        let lately = self.days.range(days_before(today, DEVICE_DAYS)..);
        let reported: BTreeSet<&String> = lately.flat_map(|(_, d)| d.keys()).collect();
        DeviceApps {
            apps: self.apps_in(&days),
            days,
            first: first.map(|(day, _)| *day),
            devices: self
                .devices
                .iter()
                .filter(|(id, _)| reported.contains(id))
                .map(|(id, device)| (id.clone(), device.clone()))
                .collect(),
        }
    }
}

impl Timeline {
    /// Whether every stretch runs forward and falls on `day`, which ends the
    /// next morning.
    fn fits(&self, day: Date, zone: &TimeZone) -> bool {
        let Ok(start) = day.to_zoned(zone.clone()) else {
            return false;
        };
        let Ok(end) = start.checked_add(2.days()) else {
            return false;
        };
        let day = start.timestamp().as_second()..=end.timestamp().as_second();
        let stretches = || self.front.values().flatten().chain(&self.touched);
        stretches().count() <= MAX_STRETCHES
            && stretches().all(|(a, b)| a < b && day.contains(a) && day.contains(b))
    }
}

/// One device's [`Timeline`], in order.
struct Track<'a> {
    device: &'a str,
    front: Vec<(i64, i64, &'a str)>,
    touched: Vec<(i64, i64)>,
}

impl Track<'_> {
    /// The app in front at `at`, and the device's claim to the moment, the
    /// highest winning: being touched then, or else how lately it was. Of two
    /// touched at once, the one whose touches began last wins: it was just
    /// picked up.
    fn at(&self, at: i64) -> Option<((i64, i64), &str)> {
        let &(_, end, package) = self.front[..self.front.partition_point(|s| s.0 <= at)].last()?;
        if at >= end {
            return None;
        }
        let before = &self.touched[..self.touched.partition_point(|t| t.0 <= at)];
        let &(from, to) = before.last()?;
        Some(((if at < to { i64::MAX } else { to }, from), package))
    }
}

/// `stretches` in order, with overlapping and touching ones as one.
fn joined(mut stretches: Vec<(i64, i64)>) -> Vec<(i64, i64)> {
    stretches.sort_unstable();
    let mut out: Vec<(i64, i64)> = Vec::with_capacity(stretches.len());
    for (a, b) in stretches {
        match out.last_mut() {
            Some(last) if a <= last.1 => last.1 = last.1.max(b),
            _ => out.push((a, b)),
        }
    }
    out
}

/// Each device's minutes on one Day, with every moment given to one device:
/// the only one with an app in front, or the one touched last.
fn counted(timelines: &BTreeMap<String, Timeline>, zone: &TimeZone) -> BTreeMap<String, Minutes> {
    let mut tracks = Vec::new();
    let mut edges = BTreeSet::new();
    for (device, timeline) in timelines {
        let mut front = Vec::new();
        for (package, spans) in &timeline.front {
            front.extend(spans.iter().map(|&(a, b)| (a, b, package.as_str())));
        }
        front.sort_unstable();
        // Opening an app is a touch too, and the only one known of while
        // Android's Accessibility service is off.
        let opened = front.iter().map(|s| (s.0, s.0 + TOUCH_SECONDS));
        let touched = joined(timeline.touched.iter().copied().chain(opened).collect());
        edges.extend(front.iter().flat_map(|s| [s.0, s.1]));
        edges.extend(touched.iter().flat_map(|t| [t.0, t.1]));
        tracks.push(Track {
            device,
            front,
            touched,
        });
    }
    let edges: Vec<i64> = edges.into_iter().collect();
    let mut seconds: BTreeMap<(&str, &str), [i64; 24]> = BTreeMap::new();
    for pair in edges.windows(2) {
        let claims = tracks.iter().filter_map(|t| {
            t.at(pair[0])
                .map(|(claim, package)| (claim, t.device, package))
        });
        let Some((_, device, package)) = claims.max() else {
            continue;
        };
        let hours = seconds.entry((device, package)).or_insert([0; 24]);
        let mut at = pair[0];
        while at < pair[1] {
            let Ok(moment) = Timestamp::from_second(at) else {
                break;
            };
            let local = moment.to_zoned(zone.clone());
            let until =
                pair[1].min(at + 3600 - i64::from(local.minute()) * 60 - i64::from(local.second()));
            hours[local.hour() as usize] += until - at;
            at = until;
        }
    }
    let mut out: BTreeMap<String, Minutes> = timelines
        .keys()
        .map(|d| (d.clone(), Minutes::new()))
        .collect();
    for ((device, package), hours) in seconds {
        let minutes: Vec<u32> = hours.iter().map(|s| ((s + 30) / 60) as u32).collect();
        if minutes.iter().any(|&m| m > 0) {
            out.entry(device.into())
                .or_default()
                .insert(package.into(), minutes);
        }
    }
    out
}

/// Shrinks the apps in any hour that adds up to more than 60 minutes until it
/// doesn't, each by the same share.
fn fit_hours(minutes: &mut Minutes) {
    for hour in 0..24 {
        let total: u32 = minutes.values().map(|m| m[hour]).sum();
        if total <= 60 {
            continue;
        }
        let (mut before, mut given) = (0, 0);
        for m in minutes.values_mut() {
            before += m[hour];
            // Rounding the running total, so what's lost to rounding never adds up.
            let until = (before * 60 + total / 2) / total;
            m[hour] = until - given;
            given = until;
        }
    }
    minutes.retain(|_, hours| hours.iter().any(|&m| m > 0));
}
