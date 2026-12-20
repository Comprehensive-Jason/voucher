// Every app's minutes on each device, for the All apps view.
use jiff::civil::{Date, date};
use std::collections::BTreeMap;
use voucher_ledger::apps::{App, AppReport, AppTime, Device};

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
    }
}

#[test]
fn a_device_reads_back_only_its_own_days() {
    let mut time = AppTime::default();
    assert!(time.report(
        report("phone", TODAY, &[("chat", 9, 20), ("chess", 21, 5)]),
        TODAY
    ));
    assert!(time.report(report("tablet", TODAY, &[("reader", 9, 45)]), TODAY));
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
    time.report(
        report("phone", TODAY, &[("chat", 9, 20), ("old", 9, 1)]),
        TODAY,
    );
    time.report(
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
    time.report(report("phone", TODAY, &[("chess", 9, 20)]), TODAY);
    let mut gone = report("phone", TODAY, &[("chess", 9, 25)]);
    let package_only = App {
        label: "chess".into(),
        game: false,
        part: false,
    };
    gone.apps.insert("chess".into(), package_only);
    time.report(gone, TODAY);
    let phone = time.of_device("phone", TODAY, TODAY, TODAY);
    assert_eq!(phone.days[&TODAY]["chess"][9], 25);
    assert_eq!(phone.apps["chess"].label, "CHESS");
    assert!(phone.apps["chess"].game);
}

#[test]
fn days_android_still_has_are_taken_and_old_ones_go_with_the_log() {
    let mut time = AppTime::default();
    let week = date(2026, 12, 10);
    assert!(time.report(report("phone", week, &[("chat", 9, 20)]), TODAY));
    assert!(!time.report(
        report("phone", TODAY.tomorrow().unwrap(), &[("chat", 9, 1)]),
        TODAY
    ));
    assert!(!time.report(report("phone", date(2026, 5, 1), &[("chat", 9, 1)]), TODAY));
    // Half a year on, the first Day is past the log's reach.
    let later = date(2027, 6, 18);
    assert!(time.report(report("phone", later, &[("maps", 9, 5)]), later));
    let all = time.of_device("phone", week, later, later);
    assert_eq!(all.days.keys().collect::<Vec<_>>(), [&later]);
    assert_eq!(all.apps.keys().collect::<Vec<_>>(), ["maps"]);
}

#[test]
fn a_report_that_cannot_be_true_is_refused() {
    let mut time = AppTime::default();
    assert!(!time.report(report("phone", TODAY, &[("chat", 9, 61)]), TODAY));
    let mut short = report("phone", TODAY, &[("chat", 9, 1)]);
    short.minutes.insert("chat".into(), vec![1]);
    assert!(!time.report(short, TODAY));
    let mut nameless = report("phone", TODAY, &[("chat", 9, 1)]);
    nameless.apps = BTreeMap::new();
    assert!(!time.report(nameless, TODAY));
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
        assert!(time.report(named(device, day), TODAY));
    }
    time.report(report("phone", TODAY, &[("chat", 9, 20)]), TODAY);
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
