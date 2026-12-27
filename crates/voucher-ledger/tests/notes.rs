// Markers, the Curfew question, Unlock reasons, silences,
// and the export: what Trends uses to tell a rule change, a lapse, or a
// missing report apart from real behaviour.
use ed25519_dalek::SigningKey;
use jiff::{
    Timestamp,
    civil::{date, time},
    tz::TimeZone,
};
use voucher_ledger::{Change, Ledger, Redeemed, Settings, Verdict};

fn settings() -> Settings {
    Settings {
        time_zone: TimeZone::get("America/Los_Angeles").unwrap(),
        bank_limit: 24,
        unlock_minutes: 10,
        curfew_start: time(22, 0, 0, 0),
        curfew_end: time(6, 0, 0, 0),
        morning_boundary: time(6, 0, 0, 0),
        daily_goal: 3,
        earn_in_curfew: true,
        sources: voucher_ledger::default_sources(),
        blocklists: voucher_ledger::default_blocklists(),
        released_devices: Default::default(),
    }
}

fn at(moment: &str) -> Timestamp {
    moment.parse().unwrap()
}

fn set_up() -> Ledger {
    let mut ledger = Ledger::new(
        settings(),
        SigningKey::from_bytes(&[7; 32]),
        at("2026-10-01T00:00-07:00"),
    );
    ledger.setup(vec![], true, at("2026-10-01T09:00-07:00"));
    ledger
}

#[test]
fn a_rule_change_leaves_a_marker_and_cosmetic_ones_do_not() {
    let mut ledger = set_up();
    ledger.request(Change::DailyGoal(5), at("2026-10-01T10:00-07:00"));
    ledger.request(
        Change::SourceColor {
            id: "steps".into(),
            color: Some("#112233".into()),
        },
        at("2026-10-01T10:30-07:00"),
    );
    let markers = ledger.markers();
    assert_eq!(markers.len(), 1);
    assert!(markers[0].rule);
    assert_eq!(markers[0].text, "Daily goal 5");
}

#[test]
fn changes_minutes_apart_share_one_marker() {
    let mut ledger = set_up();
    ledger.request(Change::UnlockMinutes(15), at("2026-10-01T10:00-07:00"));
    ledger.request(Change::BankLimit(20), at("2026-10-01T10:03-07:00"));
    ledger.request(Change::BankLimit(18), at("2026-10-01T11:00-07:00"));
    let texts: Vec<_> = ledger.markers().iter().map(|m| m.text.as_str()).collect();
    assert_eq!(texts, ["Unlocks last 15 min; Bank holds 20", "Bank holds 18"]);
}

#[test]
fn setup_leaves_no_markers() {
    let mut ledger = Ledger::new(
        settings(),
        SigningKey::from_bytes(&[7; 32]),
        at("2026-10-01T00:00-07:00"),
    );
    ledger.setup(vec![Change::DailyGoal(4)], false, at("2026-10-01T09:00-07:00"));
    assert!(ledger.markers().is_empty());
}

#[test]
fn hand_written_markers_sort_and_only_they_can_be_removed() {
    let mut ledger = set_up();
    let now = at("2026-10-03T12:00-07:00");
    ledger.request(Change::DailyGoal(5), at("2026-10-02T08:00-07:00"));
    assert!(ledger.add_marker("New term", None, now).is_some());
    assert!(ledger.add_marker("  New desk ", Some(at("2026-10-01T20:00-07:00")), now).is_some());
    assert!(ledger.add_marker("", None, now).is_none());
    assert!(ledger.add_marker("later", Some(at("2026-10-04T12:00-07:00")), now).is_none());
    let texts: Vec<_> = ledger.markers().iter().map(|m| m.text.as_str()).collect();
    assert_eq!(texts, ["New desk", "Daily goal 5", "New term"]);
    assert!(!ledger.remove_marker(at("2026-10-02T08:00-07:00")));
    assert!(ledger.remove_marker(at("2026-10-01T20:00-07:00")));
    assert_eq!(ledger.markers().len(), 2);
    let day = ledger.day(date(2026, 10, 3), now);
    assert_eq!(day.markers.len(), 1);
}

#[test]
fn the_curfew_question_takes_the_last_week_only() {
    let mut ledger = set_up();
    let now = at("2026-10-09T22:30-07:00");
    assert!(ledger.set_verdict(date(2026, 10, 9), Some(Verdict::Mostly), now));
    assert!(ledger.set_verdict(date(2026, 10, 3), Some(Verdict::No), now));
    assert!(!ledger.set_verdict(date(2026, 10, 2), Some(Verdict::No), now));
    assert!(!ledger.set_verdict(date(2026, 10, 10), Some(Verdict::Yes), now));
    let history = ledger.history(7, now);
    assert_eq!(history.last().unwrap().verdict, Some(Verdict::Mostly));
    assert_eq!(history[0].verdict, Some(Verdict::No));
    // Today's own answer is in the status too, so every phone can clear its question.
    assert_eq!(ledger.today(now).verdict, Some(Verdict::Mostly));
    assert!(ledger.set_verdict(date(2026, 10, 9), None, now));
    assert_eq!(ledger.history(1, now)[0].verdict, None);
    assert_eq!(ledger.today(now).verdict, None);
}

#[test]
fn a_reason_changed_within_a_minute_replaces_the_first() {
    let mut ledger = set_up();
    assert!(ledger.add_reason("bored", at("2026-10-02T14:10:00-07:00")));
    assert!(ledger.add_reason("tired", at("2026-10-02T14:10:30-07:00")));
    assert!(ledger.add_reason("anxious", at("2026-10-02T16:00-07:00")));
    assert!(!ledger.add_reason(" ", at("2026-10-02T16:30-07:00")));
    let day = ledger.history(1, at("2026-10-02T20:00-07:00")).pop().unwrap();
    assert_eq!(day.reasons, [(14, "tired".to_string()), (16, "anxious".to_string())]);
}

/// A Ledger with plenty in the Bank on 2026-10-02; Unlocks last 10 minutes.
fn banked() -> Ledger {
    let mut ledger = set_up();
    ledger.credit(6, at("2026-10-02T09:05-07:00"));
    ledger
}

fn reasons(ledger: &mut Ledger) -> Vec<(u32, String)> {
    ledger.history(1, at("2026-10-02T20:00-07:00")).pop().unwrap().reasons
}

fn given(list: &[(u32, &str)]) -> Vec<(u32, String)> {
    list.iter().map(|(hour, reason)| (*hour, reason.to_string())).collect()
}

#[test]
fn a_tear_that_carries_on_an_unlock_keeps_its_reason_unless_answered() {
    let mut ledger = banked();
    ledger.redeem(at("2026-10-02T14:00-07:00")).unwrap();
    ledger.add_reason("bored", at("2026-10-02T14:00:10-07:00"));
    // During the Unlock, and again just after it ended: both ignored.
    let kept = |redeemed: Redeemed| redeemed.kept_reason;
    assert_eq!(kept(ledger.redeem(at("2026-10-02T14:08-07:00")).unwrap()).as_deref(), Some("bored"));
    ledger.redeem(at("2026-10-02T14:24-07:00")).unwrap();
    assert_eq!(reasons(&mut ledger), given(&[(14, "bored"), (14, "bored"), (14, "bored")]));

    // An answer takes the carried one's place, however late, across a save.
    ledger = Ledger::load(&ledger.save(), SigningKey::from_bytes(&[7; 32])).unwrap();
    let asked = at("2026-10-02T14:26:30-07:00");
    assert_eq!(ledger.current_unlock(asked).unwrap().kept_reason.as_deref(), Some("bored"));
    ledger.add_reason("tired", asked);
    assert_eq!(ledger.current_unlock(asked).unwrap().kept_reason, None);
    ledger.add_reason("anxious", at("2026-10-02T14:26:50-07:00"));
    assert_eq!(reasons(&mut ledger), given(&[(14, "bored"), (14, "bored"), (14, "anxious")]));

    // And is what the next one carries.
    ledger.redeem(at("2026-10-02T14:30-07:00")).unwrap();
    assert_eq!(
        reasons(&mut ledger),
        given(&[(14, "bored"), (14, "bored"), (14, "anxious"), (14, "anxious")])
    );
}

#[test]
fn answering_seconds_after_a_carried_reason_leaves_the_first_alone() {
    let mut ledger = banked();
    ledger.redeem(at("2026-10-02T14:00-07:00")).unwrap();
    ledger.add_reason("bored", at("2026-10-02T14:00:10-07:00"));
    ledger.redeem(at("2026-10-02T14:00:20-07:00")).unwrap();
    ledger.add_reason("tired", at("2026-10-02T14:00:30-07:00"));
    assert_eq!(reasons(&mut ledger), given(&[(14, "bored"), (14, "tired")]));
}

#[test]
fn a_separate_unlock_or_one_without_a_reason_carries_nothing() {
    let mut ledger = banked();
    ledger.redeem(at("2026-10-02T14:00-07:00")).unwrap();
    ledger.add_reason("bored", at("2026-10-02T14:00:10-07:00"));
    ledger.redeem(at("2026-10-02T14:05-07:00")).unwrap();
    // Ended 14:20. A new Unlock later is a new reason, and nobody gives one.
    assert_eq!(ledger.redeem(at("2026-10-02T15:30-07:00")).unwrap().kept_reason, None);
    ledger.redeem(at("2026-10-02T15:35-07:00")).unwrap();
    assert_eq!(reasons(&mut ledger), given(&[(14, "bored"), (14, "bored")]));
    // Its answer is its own, not a change to the one carried at 14:05.
    ledger.add_reason("waiting", at("2026-10-02T15:36-07:00"));
    assert_eq!(reasons(&mut ledger), given(&[(14, "bored"), (14, "bored"), (15, "waiting")]));
}

#[test]
fn a_state_saved_before_carried_reasons_loads_with_its_reasons_as_answers() {
    let saved = include_str!("fixtures/state-before-planned.json");
    let ledger = Ledger::load(saved, SigningKey::from_bytes(&[7; 32])).unwrap();
    let state: serde_json::Value = serde_json::from_str(&ledger.save()).unwrap();
    assert_eq!(state["reasons"][0]["reason"], "bored");
    assert_eq!(state["reasons"][0]["carried"], false);
}

#[test]
fn a_silence_is_spread_over_its_hours() {
    let mut ledger = set_up();
    ledger.check_in("phone", at("2026-10-02T13:40-07:00"));
    ledger.check_in("phone", at("2026-10-02T15:20-07:00"));
    let day = ledger.history(1, at("2026-10-02T20:00-07:00")).pop().unwrap();
    let hours = &day.silent["phone"];
    assert_eq!((hours[13], hours[14], hours[15]), (20, 60, 20));
    assert!(!day.reported);
}

#[test]
fn a_silence_over_the_morning_splits_between_days() {
    let mut ledger = set_up();
    ledger.check_in("phone", at("2026-10-02T05:30-07:00"));
    ledger.check_in("phone", at("2026-10-02T06:30-07:00"));
    let days = ledger.history(2, at("2026-10-02T20:00-07:00"));
    assert_eq!(days[0].silent["phone"][5], 30);
    assert_eq!(days[1].silent["phone"][6], 30);
}

#[test]
fn the_csv_has_a_row_per_day_with_the_unmeasured_left_blank() {
    let mut ledger = set_up();
    let now = at("2026-10-03T12:00-07:00");
    ledger.add_marker("New term, week 1", Some(at("2026-10-02T09:00-07:00")), now);
    ledger.set_verdict(date(2026, 10, 2), Some(Verdict::Yes), now);
    let csv = ledger.days_csv(now);
    let lines: Vec<_> = csv.lines().collect();
    assert!(lines[0].starts_with("day,goal,earned,goal_met,"));
    assert_eq!(lines.len(), 5, "header, then 2026-09-30 to 2026-10-03: {csv}");
    let oct2 = lines.iter().find(|l| l.starts_with("2026-10-02")).unwrap();
    assert!(oct2.contains(",yes,"), "{oct2}");
    assert!(oct2.contains("\"09:00 New term, week 1\""), "{oct2}");
    assert!(oct2.contains(",0,0,,false,"), "unmeasured minutes are blank: {oct2}");
}

#[test]
fn a_silence_on_the_days_the_clocks_change_keeps_its_hours() {
    let mut ledger = set_up();
    // 2026-11-01: the clocks go back at 02:00, so the Day has 25 hours.
    ledger.check_in("phone", at("2026-11-01T14:00-08:00"));
    ledger.check_in("phone", at("2026-11-01T16:00-08:00"));
    // 2026-03-08 is long past the log, so spring forward is 2027-03-14.
    ledger.check_in("tablet", at("2027-03-14T13:00-07:00"));
    ledger.check_in("tablet", at("2027-03-14T15:00-07:00"));
    let back = ledger.history(140, at("2027-03-14T20:00-07:00"));
    let day = |d: &str| back.iter().find(|x| x.day.to_string() == d).unwrap();
    let fall = &day("2026-11-01").silent["phone"];
    assert_eq!((fall[13], fall[14], fall[15], fall[16]), (0, 60, 60, 0));
    let spring = &day("2027-03-14").silent["tablet"];
    assert_eq!((spring[12], spring[13], spring[14], spring[15]), (0, 60, 60, 0));
}

#[test]
fn a_site_marker_names_entries_that_are_not_domains() {
    let mut ledger = set_up();
    let entry = |site: &str| voucher_ledger::BlockedSite {
        site: site.into(),
        note: None,
        on: true,
        added: false,
        allowed: false,
    };
    ledger.request(
        Change::BlockSite { list: "youtube".into(), site: entry(voucher_ledger::YOUTUBE_IN_SEARCH) },
        at("2026-10-01T10:00-07:00"),
    );
    ledger.request(
        Change::BlockSite { list: "youtube".into(), site: entry("list:piped") },
        at("2026-10-01T11:00-07:00"),
    );
    let texts: Vec<_> = ledger.markers().iter().map(|m| m.text.as_str()).collect();
    assert_eq!(texts, ["YouTube in search results blocked in YouTube", "Piped instances blocked in YouTube"]);
}
