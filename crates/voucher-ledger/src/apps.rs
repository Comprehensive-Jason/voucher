//! Every app's minutes on each device, hour by hour: what the Distraction
//! time card's All apps view draws. Kept apart from the rest of the Ledger
//! (ADR 0022): nothing here earns, spends, blocks, or counts toward a goal,
//! there is far more of it, and a device sends it every few minutes, which
//! would otherwise count as a change every waiting device has to hear about.

use std::collections::{BTreeMap, BTreeSet};

use jiff::civil::Date;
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
}

/// A device reporting nothing for this many Days is left out of the ones to switch to.
const DEVICE_DAYS: i64 = 7;

/// One device's Days, for its All apps view.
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
    pub fn report(&mut self, report: AppReport, today: Date) -> bool {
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
        self.days
            .entry(report.day)
            .or_default()
            .insert(report.device, minutes);
        self.days = self.days.split_off(&oldest);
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

    /// One device's Days from `from` to `to`, both included, and the apps in
    /// them. A Day it never reported is left out.
    pub fn of_device(&self, device: &str, from: Date, to: Date, today: Date) -> DeviceApps {
        let days: BTreeMap<Date, Minutes> = self
            .days
            .iter()
            .filter(|(day, _)| (from..=to).contains(day))
            .filter_map(|(day, devices)| Some((*day, devices.get(device)?.clone())))
            .collect();
        let apps = self
            .apps
            .iter()
            .filter(|(package, _)| days.values().any(|m| m.contains_key(*package)))
            .map(|(package, app)| (package.clone(), app.clone()))
            .collect();
        let first = self.days.iter().find(|(_, d)| d.contains_key(device));
        let lately = self.days.range(days_before(today, DEVICE_DAYS)..);
        let reported: BTreeSet<&String> = lately.flat_map(|(_, d)| d.keys()).collect();
        DeviceApps {
            days,
            apps,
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
