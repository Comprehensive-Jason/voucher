// Every app's minutes on each device, for the All apps view.
use jiff::{
    civil::{Date, date},
    tz::TimeZone,
};
use std::collections::BTreeMap;
use voucher_ledger::apps::{App, AppReport, AppTime, Device, Timeline};

const TODAY: Date = date(2026, 12, 18);

fn report(device: &str, day: Date, apps: &[(&str, usize, u32)]) -> AppReport {
    let hours = |hour: usize, minutes: u32| {
        let mut out = vec![0; 24];
        out[hour] = minutes;
        out
    };
    AppReport {
        device: device.into(),
        day,
        minutes: apps
            .iter()
            .map(|&(p, h, m)| (p.to_string(), hours(h, m)))
            .collect(),
        apps: apps
            .iter()
            .map(|&(p, ..)| {
                let app = App {
                    label: p.to_uppercase(),
                    game: p == "chess",
                    part: false,
                };
                (p.to_string(), app)
            })
            .collect(),
        from: None,
        timeline: None,
    }
}

/// Keeps a report as the Ledger does, in UTC.
fn keep(time: &mut AppTime, report: AppReport, today: Date) -> bool {
    time.report(report, today, &TimeZone::UTC)
}

/// TODAY at `minute` minutes past midnight, in Unix seconds.
fn at(minute: i64) -> i64 {
    TODAY
        .to_zoned(TimeZone::UTC)
        .unwrap()
        .timestamp()
        .as_second()
        + minute * 60
}

/// A report with exact times: each app from one minute of TODAY to another,
/// and the stretches the device was touched.
fn timed(device: &str, front: &[(&str, i64, i64)], touched: &[(i64, i64)]) -> AppReport {
    let mut out = report(device, TODAY, &[]);
    let mut timeline = Timeline::default();
    for &(package, from, to) in front {
        let hours = out.minutes.entry(package.into()).or_insert(vec![0; 24]);
        for minute in from..to {
            hours[(minute / 60) as usize] += 1;
        }
        let app = App {
            label: package.to_uppercase(),
            game: false,
            part: false,
        };
        out.apps.insert(package.into(), app);
        timeline
            .front
            .entry(package.into())
            .or_default()
            .push((at(from), at(to)));
    }
    timeline.touched = touched.iter().map(|&(a, b)| (at(a), at(b))).collect();
    AppReport {
        timeline: Some(timeline),
        ..out
    }
}

/// Each app's minutes over TODAY, all devices together.
fn together(time: &AppTime) -> Vec<(String, u32)> {
    let mut days = time.together(TODAY, TODAY, &TimeZone::UTC).days;
    let minutes = days.remove(&TODAY).unwrap_or_default();
    minutes
        .into_iter()
        .map(|(p, h)| (p, h.iter().sum()))
        .collect()
}

fn is(app: &str, minutes: u32) -> (String, u32) {
    (app.into(), minutes)
}

#[test]
fn a_device_used_alone_counts_in_full_without_a_touch() {
    let mut time = AppTime::default();
    // An hour and a half of video, started at 10:00 and never touched.
    assert!(keep(
        &mut time,
        timed("tablet", &[("video", 600, 690)], &[(600, 601)]),
        TODAY
    ));
    assert!(keep(
        &mut time,
        timed("pc", &[("code", 540, 600)], &[(540, 600)]),
        TODAY
    ));
    assert_eq!(together(&time), [is("code", 60), is("video", 90)]);
    let hours = &time.together(TODAY, TODAY, &TimeZone::UTC).days[&TODAY]["video"];
    assert_eq!((hours[10], hours[11]), (60, 30));
}

#[test]
fn two_in_use_at_once_count_on_the_one_touched_last() {
    let mut time = AppTime::default();
    // Video runs on the tablet from 10:00 to 11:00. The PC is used from 10:20
    // to 10:30, then left with its window open until 10:40.
    keep(
        &mut time,
        timed("tablet", &[("video", 600, 660)], &[(600, 601), (635, 636)]),
        TODAY,
    );
    keep(
        &mut time,
        timed("pc", &[("code", 620, 640)], &[(620, 630)]),
        TODAY,
    );
    // The PC has 10:20 to 10:35, until the tablet is touched again.
    assert_eq!(together(&time), [is("code", 15), is("video", 45)]);
}

#[test]
fn a_phone_picked_up_mid_typing_wins_and_hands_back_when_its_screen_goes_off() {
    let mut time = AppTime::default();
    keep(
        &mut time,
        timed("pc", &[("code", 600, 660)], &[(600, 660)]),
        TODAY,
    );
    keep(
        &mut time,
        timed("phone", &[("chat", 620, 625)], &[(620, 622)]),
        TODAY,
    );
    // Both touched from 10:20 to 10:22: the one just picked up counts. From
    // then on only the PC is.
    assert_eq!(together(&time), [is("chat", 2), is("code", 58)]);
}

#[test]
fn one_app_on_two_devices_adds_up() {
    let mut time = AppTime::default();
    keep(
        &mut time,
        timed("phone", &[("reader", 600, 610)], &[]),
        TODAY,
    );
    keep(
        &mut time,
        timed("tablet", &[("reader", 605, 630)], &[]),
        TODAY,
    );
    // Opening an app is a touch, so the tablet has it from 10:05.
    assert_eq!(together(&time), [is("reader", 30)]);
}

#[test]
fn minutes_without_times_are_added_within_60_an_hour() {
    let mut time = AppTime::default();
    keep(
        &mut time,
        report("phone", TODAY, &[("chat", 9, 40), ("maps", 10, 5)]),
        TODAY,
    );
    keep(&mut time, report("pc", TODAY, &[("code", 9, 50)]), TODAY);
    assert_eq!(
        together(&time),
        [is("chat", 27), is("code", 33), is("maps", 5)]
    );
    // One that does send times is counted beside one that doesn't.
    keep(&mut time, timed("pc", &[("code", 600, 630)], &[]), TODAY);
    assert_eq!(
        together(&time),
        [is("chat", 40), is("code", 30), is("maps", 5)]
    );
}

#[test]
fn a_settled_day_keeps_what_was_counted_and_forgets_the_times() {
    let mut time = AppTime::default();
    keep(
        &mut time,
        timed("tablet", &[("video", 600, 660)], &[(600, 601)]),
        TODAY,
    );
    keep(
        &mut time,
        timed("pc", &[("code", 620, 640)], &[(620, 640)]),
        TODAY,
    );
    let counted = [is("code", 20), is("video", 40)];
    assert_eq!(together(&time), counted);
    assert!(serde_json::to_string(&time).unwrap().contains("timelines"));
    let later = date(2027, 1, 2);
    keep(
        &mut time,
        report("tablet", later, &[("video", 9, 5)]),
        later,
    );
    assert_eq!(together(&time), counted);
    assert!(!serde_json::to_string(&time).unwrap().contains("timelines"));
}

#[test]
fn times_that_cannot_be_right_leave_only_the_minutes() {
    for (from, to) in [(-5, 5), (2 * 24 * 60, 2 * 24 * 60 + 5), (10, 10)] {
        let mut time = AppTime::default();
        let mut wrong = timed("phone", &[("chat", 600, 605)], &[]);
        wrong.timeline.as_mut().unwrap().touched = vec![(at(from), at(to))];
        assert!(keep(&mut time, wrong, TODAY));
        assert_eq!(together(&time), [is("chat", 5)]);
        assert!(!serde_json::to_string(&time).unwrap().contains("touched"));
    }
}

#[test]
fn opening_an_app_is_a_touch_even_right_after_one_elsewhere() {
    let mut time = AppTime::default();
    // The PC was typed on until 10:20 and left open. The phone, which can't
    // note touches, opens an app then and stays in it.
    keep(
        &mut time,
        timed("pc", &[("code", 600, 660)], &[(600, 620)]),
        TODAY,
    );
    let mut phone = timed("phone", &[("chat", 620, 640)], &[]);
    let opened = at(620) - 10;
    phone
        .timeline
        .as_mut()
        .unwrap()
        .front
        .insert("chat".into(), vec![(opened, at(640))]);
    keep(&mut time, phone, TODAY);
    assert_eq!(together(&time), [is("chat", 20), is("code", 40)]);
}

#[test]
fn touches_sent_before_outlast_a_report_without_them() {
    let mut time = AppTime::default();
    keep(
        &mut time,
        timed("pc", &[("code", 600, 660)], &[(610, 611)]),
        TODAY,
    );
    let phone = |touched: &[(i64, i64)]| timed("phone", &[("chat", 600, 660)], touched);
    keep(&mut time, phone(&[(630, 631)]), TODAY);
    let counted = together(&time);
    keep(&mut time, phone(&[]), TODAY);
    assert_eq!(together(&time), counted);
}

#[test]
fn a_device_reads_back_only_its_own_days() {
    let mut time = AppTime::default();
    assert!(keep(
        &mut time,
        report("phone", TODAY, &[("chat", 9, 20), ("chess", 21, 5)]),
        TODAY
    ));
    assert!(keep(
        &mut time,
        report("tablet", TODAY, &[("reader", 9, 45)]),
        TODAY
    ));
    let phone = time.of_device("phone", TODAY, TODAY, TODAY);
    assert_eq!(phone.days[&TODAY]["chat"][9], 20);
    assert_eq!(phone.days[&TODAY].len(), 2);
    assert!(phone.apps["chess"].game);
    assert!(!phone.apps.contains_key("reader"));
    let before = TODAY.yesterday().unwrap();
    assert!(
        time.of_device("phone", before, before, before)
            .days
            .is_empty()
    );
}

#[test]
fn a_later_report_replaces_the_days_last_one() {
    let mut time = AppTime::default();
    keep(
        &mut time,
        report("phone", TODAY, &[("chat", 9, 20), ("old", 9, 1)]),
        TODAY,
    );
    keep(
        &mut time,
        report("phone", TODAY, &[("chat", 9, 30), ("opened", 9, 0)]),
        TODAY,
    );
    let phone = time.of_device("phone", TODAY, TODAY, TODAY);
    assert_eq!(phone.days[&TODAY].keys().collect::<Vec<_>>(), ["chat"]);
    assert_eq!(phone.days[&TODAY]["chat"][9], 30);
    assert_eq!(phone.apps.len(), 1);
}

#[test]
fn an_uninstalled_app_keeps_its_name() {
    let mut time = AppTime::default();
    keep(
        &mut time,
        report("phone", TODAY, &[("chess", 9, 20)]),
        TODAY,
    );
    let mut gone = report("phone", TODAY, &[("chess", 9, 25)]);
    let package_only = App {
        label: "chess".into(),
        game: false,
        part: false,
    };
    gone.apps.insert("chess".into(), package_only);
    keep(&mut time, gone, TODAY);
    let phone = time.of_device("phone", TODAY, TODAY, TODAY);
    assert_eq!(phone.days[&TODAY]["chess"][9], 25);
    assert_eq!(phone.apps["chess"].label, "CHESS");
    assert!(phone.apps["chess"].game);
}

#[test]
fn days_android_still_has_are_taken_and_old_ones_go_with_the_log() {
    let mut time = AppTime::default();
    let week = date(2026, 12, 10);
    assert!(keep(
        &mut time,
        report("phone", week, &[("chat", 9, 20)]),
        TODAY
    ));
    assert!(!keep(
        &mut time,
        report("phone", TODAY.tomorrow().unwrap(), &[("chat", 9, 1)]),
        TODAY
    ));
    assert!(!keep(
        &mut time,
        report("phone", date(2026, 5, 1), &[("chat", 9, 1)]),
        TODAY
    ));
    // Half a year on, the first Day is past the log's reach.
    let later = date(2027, 6, 18);
    assert!(keep(
        &mut time,
        report("phone", later, &[("maps", 9, 5)]),
        later
    ));
    let all = time.of_device("phone", week, later, later);
    assert_eq!(all.days.keys().collect::<Vec<_>>(), [&later]);
    assert_eq!(all.apps.keys().collect::<Vec<_>>(), ["maps"]);
}

#[test]
fn a_report_that_cannot_be_true_is_refused() {
    let mut time = AppTime::default();
    assert!(!keep(
        &mut time,
        report("phone", TODAY, &[("chat", 9, 61)]),
        TODAY
    ));
    let mut short = report("phone", TODAY, &[("chat", 9, 1)]);
    short.minutes.insert("chat".into(), vec![1]);
    assert!(!keep(&mut time, short, TODAY));
    let mut nameless = report("phone", TODAY, &[("chat", 9, 1)]);
    nameless.apps = BTreeMap::new();
    assert!(!keep(&mut time, nameless, TODAY));
    assert_eq!(time, AppTime::default());
}

#[test]
fn it_names_the_devices_in_use_and_where_this_ones_days_start() {
    let mut time = AppTime::default();
    let named = |device: &str, day| AppReport {
        from: Some(Device {
            name: device.to_uppercase(),
            tablet: device == "tablet",
            pc: device == "pc",
        }),
        ..report(device, day, &[("chat", 9, 20)])
    };
    let week = date(2026, 12, 10);
    for (device, day) in [("phone", week), ("old", week), ("tablet", TODAY)] {
        assert!(keep(&mut time, named(device, day), TODAY));
    }
    keep(&mut time, report("phone", TODAY, &[("chat", 9, 20)]), TODAY);
    let phone = time.of_device("phone", TODAY, TODAY, TODAY);
    assert_eq!(phone.first, Some(week));
    // One not heard from in a week is left out; a report without a name keeps the last one.
    assert_eq!(
        phone.devices.keys().collect::<Vec<_>>(),
        ["phone", "tablet"]
    );
    assert_eq!(phone.devices["phone"].name, "PHONE");
    assert!(phone.devices["tablet"].tablet);
}

#[test]
fn a_saved_file_loads_again() {
    let saved = r#"{"days":{"2026-12-18":{"phone":{"chat":[0,0,0,0,0,0,0,0,0,20,0,0,0,0,0,0,0,0,0,0,0,0,0,0]}}},"apps":{"chat":{"label":"Chat"}}}"#;
    let time: AppTime = serde_json::from_str(saved).unwrap();
    assert_eq!(
        time.of_device("phone", TODAY, TODAY, TODAY).days[&TODAY]["chat"][9],
        20
    );
    assert_eq!(serde_json::to_string(&time).unwrap(), saved);

    // A saved file with devices from before `pc` existed loads with `pc: false` and keeps it omitted.
    let with_device = r#"{"days":{"2026-12-18":{"phone":{"chat":[0,0,0,0,0,0,0,0,0,20,0,0,0,0,0,0,0,0,0,0,0,0,0,0]}}},"apps":{"chat":{"label":"Chat"}},"devices":{"phone":{"name":"Phone","tablet":false}}}"#;
    let loaded: AppTime = serde_json::from_str(with_device).unwrap();
    let device = &loaded.of_device("phone", TODAY, TODAY, TODAY).devices["phone"];
    assert_eq!(
        device,
        &Device {
            name: "Phone".into(),
            tablet: false,
            pc: false,
        }
    );
    assert_eq!(serde_json::to_string(&loaded).unwrap(), with_device);
}

#[test]
fn a_saved_file_with_times_loads_again() {
    let saved = r#"{"days":{"2026-12-18":{"phone":{"chat":[0,0,0,0,0,0,0,0,0,20,0,0,0,0,0,0,0,0,0,0,0,0,0,0]}}},"apps":{"chat":{"label":"Chat"}},"timelines":{"2026-12-18":{"phone":{"front":{"chat":[[1797584400,1797585600]]},"touched":[[1797584400,1797584460]]}}}}"#;
    let time: AppTime = serde_json::from_str(saved).unwrap();
    assert_eq!(together(&time), [is("chat", 20)]);
    assert_eq!(serde_json::to_string(&time).unwrap(), saved);
}
