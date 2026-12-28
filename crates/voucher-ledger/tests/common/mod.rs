//! What the Ledger's test files share. Each file uses only part of it.
#![allow(dead_code)]

pub mod server;

use ed25519_dalek::SigningKey;
use jiff::{Timestamp, civil::time, tz::TimeZone};
use voucher_ledger::{SICK_DAY_VOUCHERS, Settings, default_blocklists, default_sources};

pub fn settings(bank_limit: u32, daily_goal: u32) -> Settings {
    Settings {
        time_zone: TimeZone::get("America/Los_Angeles").unwrap(),
        bank_limit,
        unlock_minutes: 10,
        curfew_start: time(22, 0, 0, 0),
        curfew_end: time(6, 0, 0, 0),
        morning_boundary: time(6, 0, 0, 0),
        daily_goal,
        earn_in_curfew: true,
        sick_day_vouchers: SICK_DAY_VOUCHERS,
        sources: default_sources(),
        blocklists: default_blocklists(),
        released_devices: Default::default(),
    }
}

/// A moment written as local Pacific time with its UTC offset, e.g. "2026-10-06T15:00-07:00".
pub fn at(moment: &str) -> Timestamp {
    moment.parse().unwrap()
}

/// The signing key of every test Ledger.
pub fn key() -> SigningKey {
    SigningKey::from_bytes(&[7; 32])
}
