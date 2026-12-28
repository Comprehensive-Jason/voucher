// Sick Days: the Streak steps over them, only a few Vouchers can be torn on
// one, and none can be undone before its Day is over (ADR 0025).
use jiff::civil::date;
use voucher_ledger::{Change, Completion, Effect, Ledger, Refusal, SICK_DAY_VOUCHERS, SickRefusal};

mod common;
use common::{at, key};

/// A Ledger with a Daily goal of 3, started on 2026-10-01.
fn fresh() -> Ledger {
    Ledger::new(common::settings(24, 3), key(), at("2026-10-01T00:00-07:00"))
}

fn earn(ledger: &mut Ledger, prefix: &str, n: u32, moment: &str) {
    let batch: Vec<Completion> = (0..n)
        .map(|i| Completion {
            task: format!("todoist:{prefix}{i}"),
            title: format!("Title of {prefix}{i}"),
            at: at(moment),
            minutes: 30,
        })
        .collect();
    ledger.record(&batch, at(moment));
}

/// Goal Days on the 5th and 6th, and 14 Vouchers in the Bank on the 7th.
fn on_a_streak() -> Ledger {
    let mut ledger = fresh();
    earn(&mut ledger, "mon", 7, "2026-10-05T10:00-07:00");
    earn(&mut ledger, "tue", 7, "2026-10-06T10:00-07:00");
    ledger
}

#[test]
fn the_streak_steps_over_a_sick_day() {
    let mut ledger = on_a_streak();
    let sick = date(2026, 10, 7);
    ledger.mark_sick(sick, at("2026-10-07T09:00-07:00")).unwrap();
    assert_eq!(ledger.today(at("2026-10-07T09:00-07:00")).streak, 2);

    // The Day after: still 2, and the next goal Day makes it 3.
    assert_eq!(ledger.today(at("2026-10-08T09:00-07:00")).streak, 2);
    earn(&mut ledger, "thu", 3, "2026-10-08T10:00-07:00");
    let now = at("2026-10-08T11:00-07:00");
    assert_eq!(ledger.today(now).streak, 3);
    // Looked back on, the sick Day itself still stands on the Streak before it.
    let day = ledger.day(sick, now);
    assert_eq!((day.streak, day.goal_met), (2, false));
    assert!(day.sick.is_some());
}

#[test]
fn meeting_the_goal_on_a_sick_day_adds_nothing_to_the_streak() {
    let mut ledger = on_a_streak();
    ledger.mark_sick(date(2026, 10, 7), at("2026-10-07T09:00-07:00")).unwrap();
    earn(&mut ledger, "wed", 3, "2026-10-07T10:00-07:00");
    let today = ledger.today(at("2026-10-07T11:00-07:00"));
    assert_eq!((today.earned, today.goal_met, today.streak), (3, true, 2));
    assert_eq!(ledger.today(at("2026-10-08T09:00-07:00")).streak, 2);
}

#[test]
fn several_sick_days_in_a_row_are_all_stepped_over() {
    let mut ledger = on_a_streak();
    for (day, now) in [(7, "2026-10-07T09:00-07:00"), (8, "2026-10-08T09:00-07:00")] {
        ledger.mark_sick(date(2026, 10, day), at(now)).unwrap();
    }
    assert_eq!(ledger.today(at("2026-10-09T09:00-07:00")).streak, 2);
    // A missed Day after them still ends it.
    assert_eq!(ledger.today(at("2026-10-10T09:00-07:00")).streak, 0);
}

#[test]
fn only_today_and_yesterday_can_be_marked() {
    let mut ledger = on_a_streak();
    // 02:00 on the 8th still belongs to the 7th.
    let now = at("2026-10-08T02:00-07:00");
    assert_eq!(ledger.mark_sick(date(2026, 10, 8), now), Err(SickRefusal::OtherDay));
    assert_eq!(ledger.mark_sick(date(2026, 10, 5), now), Err(SickRefusal::OtherDay));
    assert!(ledger.mark_sick(date(2026, 10, 7), now).is_ok());
    assert!(ledger.mark_sick(date(2026, 10, 6), now).is_ok());
}

#[test]
fn a_sick_day_tears_six_at_most_however_they_are_asked_for() {
    let mut ledger = on_a_streak();
    ledger.redeem_many(2, at("2026-10-07T08:00-07:00")).unwrap();
    ledger.mark_sick(date(2026, 10, 7), at("2026-10-07T09:00-07:00")).unwrap();
    assert_eq!(ledger.sick_left(at("2026-10-07T09:00-07:00")), Some(4));

    // Asked for more than is left, it tears what is left and no more.
    let unlock = ledger.redeem_once("a", 9, at("2026-10-07T09:01-07:00")).unwrap();
    assert_eq!(unlock.vouchers, 4);
    assert_eq!(unlock.ends_at, at("2026-10-07T09:41-07:00"));
    assert_eq!(ledger.bank(), 14 - 6);
    assert_eq!(ledger.sick_left(at("2026-10-07T09:02-07:00")), Some(0));
    assert_eq!(ledger.redeem_many(1, at("2026-10-07T15:00-07:00")), Err(Refusal::SickDay));
    // A lost reply asked for again is still answered, and spends nothing.
    assert_eq!(ledger.redeem_once("a", 9, at("2026-10-07T15:00-07:00")), Ok(unlock));
    assert_eq!((ledger.bank(), ledger.today(at("2026-10-07T16:00-07:00")).redeemed), (8, 6));

    // The next Day is an ordinary one.
    assert_eq!(ledger.sick_left(at("2026-10-08T09:00-07:00")), None);
    assert_eq!(ledger.redeem_many(8, at("2026-10-08T09:00-07:00")).unwrap().vouchers, 8);
}

#[test]
fn a_day_with_more_than_six_torn_is_no_sick_day() {
    let mut ledger = on_a_streak();
    let day = date(2026, 10, 7);
    ledger.redeem_many(SICK_DAY_VOUCHERS, at("2026-10-07T08:00-07:00")).unwrap();
    assert!(ledger.mark_sick(day, at("2026-10-07T08:01-07:00")).is_ok());

    let mut ledger = on_a_streak();
    ledger.redeem_many(SICK_DAY_VOUCHERS + 1, at("2026-10-07T08:00-07:00")).unwrap();
    assert_eq!(ledger.mark_sick(day, at("2026-10-07T21:00-07:00")), Err(SickRefusal::TooManyTorn));
    // Nor the Day after, looking back.
    assert_eq!(ledger.mark_sick(day, at("2026-10-08T09:00-07:00")), Err(SickRefusal::TooManyTorn));
    assert!(ledger.day(day, at("2026-10-08T09:00-07:00")).sick.is_none());
}

#[test]
fn undoing_waits_for_the_day_to_end() {
    let mut ledger = on_a_streak();
    let day = date(2026, 10, 7);
    let marked = ledger.mark_sick(day, at("2026-10-07T09:00-07:00")).unwrap();
    assert_eq!(marked.undo_from, at("2026-10-08T06:00-07:00"));
    // Marked again, it keeps the first moment.
    assert_eq!(ledger.mark_sick(day, at("2026-10-07T12:00-07:00")), Ok(marked));
    assert_eq!(ledger.undo_sick(day, at("2026-10-07T21:00-07:00")), Err(SickRefusal::TooSoon));
    assert_eq!(ledger.undo_sick(day, at("2026-10-08T05:59-07:00")), Err(SickRefusal::TooSoon));
    assert_eq!(ledger.sick_left(at("2026-10-08T05:59-07:00")), Some(6));

    assert_eq!(ledger.undo_sick(day, at("2026-10-08T06:00-07:00")), Ok(()));
    let now = at("2026-10-08T09:00-07:00");
    assert!(ledger.day(day, now).sick.is_none());
    // Without it, the Day missed its goal, so the Streak ends there.
    assert_eq!(ledger.today(now).streak, 0);
    // Undoing what isn't there changes nothing.
    assert_eq!(ledger.undo_sick(day, now), Ok(()));
}

#[test]
fn yesterday_marked_in_the_morning_also_waits_until_the_next_one() {
    let mut ledger = on_a_streak();
    let day = date(2026, 10, 7);
    let marked = ledger.mark_sick(day, at("2026-10-08T09:00-07:00")).unwrap();
    assert_eq!(marked.undo_from, at("2026-10-09T06:00-07:00"));
    assert_eq!(ledger.undo_sick(day, at("2026-10-08T23:00-07:00")), Err(SickRefusal::TooSoon));
    // Today itself is an ordinary Day.
    assert_eq!(ledger.sick_left(at("2026-10-08T09:00-07:00")), None);
}

#[test]
fn an_early_curfew_end_gives_no_early_undo() {
    // Curfew ends an hour before the Morning boundary, so the new Day has
    // begun when that boundary comes.
    let settings = voucher_ledger::Settings {
        curfew_end: jiff::civil::time(5, 0, 0, 0),
        ..common::settings(24, 3)
    };
    let mut ledger = Ledger::new(settings, key(), at("2026-10-01T00:00-07:00"));
    let day = date(2026, 10, 7);
    ledger.mark_sick(day, at("2026-10-07T05:30-07:00")).unwrap();
    assert_eq!(ledger.undo_sick(day, at("2026-10-07T06:30-07:00")), Err(SickRefusal::TooSoon));
    assert_eq!(ledger.undo_sick(day, at("2026-10-08T05:00-07:00")), Ok(()));
}

#[test]
fn the_history_and_the_exports_say_which_days_were_sick() {
    let mut ledger = on_a_streak();
    ledger.mark_sick(date(2026, 10, 7), at("2026-10-07T09:00-07:00")).unwrap();
    let now = at("2026-10-08T09:00-07:00");
    let sick: Vec<bool> = ledger.history(3, now).iter().map(|d| d.sick).collect();
    assert_eq!(sick, [false, true, false]);

    let csv = ledger.days_csv(now);
    let header: Vec<&str> = csv.lines().next().unwrap().split(',').collect();
    let column = header.iter().position(|h| *h == "sick_day").unwrap();
    let cell = |day: &str| {
        let row = csv.lines().find(|l| l.starts_with(day)).unwrap();
        row.split(',').nth(column).unwrap().to_string()
    };
    assert_eq!((cell("2026-10-07").as_str(), cell("2026-10-06").as_str()), ("true", "false"));
    assert_eq!(ledger.export_json(now)["days"][8]["sick"], serde_json::json!(false));
}

#[test]
fn a_state_saved_before_sick_days_loads_with_none_and_they_survive_a_restart() {
    let saved = include_str!("fixtures/state-before-planned.json");
    assert!(!saved.contains("sick_days"));
    let mut ledger = Ledger::load(saved, key()).unwrap();
    let now = at("2026-12-28T09:00-08:00");
    assert_eq!(ledger.sick_left(now), None);
    assert!(!saved.contains("sick_day_vouchers"));
    assert_eq!(ledger.settings(now).sick_day_vouchers, SICK_DAY_VOUCHERS);
    assert!(ledger.history(200, now).iter().all(|d| !d.sick));

    let marked = ledger.mark_sick(date(2026, 12, 28), now).unwrap();
    let mut again = Ledger::load(&ledger.save(), key()).unwrap();
    assert_eq!(again.day(date(2026, 12, 28), now).sick, Some(marked));
    assert_eq!(again.sick_left(now), Some(6));
}

/// The route itself, on a running Ledger.
#[test]
fn over_http_a_sick_day_is_marked_once_and_not_undone_the_same_day() {
    use common::server::{self, read, send};
    const CODE: &str = "VCHR-AAAA-AAAA-AAAA-AAAA";
    let ledger = server::start(CODE, None);
    let call = |method: &str, path: &str, body: &str| {
        let (code, text) = read(send(ledger.port, method, path, CODE, body));
        (code, serde_json::from_str::<serde_json::Value>(&text).unwrap())
    };
    let (_, before) = call("GET", "/status", "");
    assert_eq!((&before["sick_day_vouchers"], &before["sick_left"]), (&6.into(), &serde_json::Value::Null));
    let day = before["today"]["day"].as_str().unwrap().to_string();

    let (code, marked) = call("POST", "/sick", &format!(r#"{{"day":"{day}","sick":true}}"#));
    assert_eq!(code, 200, "{marked}");
    let (_, after) = call("GET", "/status", "");
    assert_eq!((&after["today"]["sick"], &after["sick_left"]), (&marked, &6.into()));

    let undo = format!(r#"{{"day":"{day}","sick":false}}"#);
    assert_eq!(call("POST", "/sick", &undo), (409, "TooSoon".into()));
    assert_eq!(call("POST", "/sick", r#"{"day":"2020-01-01","sick":true}"#), (409, "OtherDay".into()));
    assert_eq!(call("POST", "/sick", "{}").0, 400);
}

/// Curfew from 22:00 to `end`.
fn curfew_until(end: jiff::civil::Time) -> Change {
    Change::Curfew { start: jiff::civil::time(22, 0, 0, 0), end }
}

#[test]
fn a_morning_given_back_to_yesterday_counts_against_it() {
    let mut ledger = on_a_streak();
    let day = date(2026, 10, 7);
    ledger.redeem_many(SICK_DAY_VOUCHERS, at("2026-10-07T12:00-07:00")).unwrap();
    ledger.redeem_many(3, at("2026-10-08T06:10-07:00")).unwrap();
    // With Curfew ending at 08:00, 06:10 belongs to the Day before.
    ledger.request(curfew_until(jiff::civil::time(8, 0, 0, 0)), at("2026-10-08T07:00-07:00"));
    let now = at("2026-10-08T09:00-07:00");
    assert_eq!(ledger.mark_sick(day, now), Err(SickRefusal::TooManyTorn));
    // And the Day says so, for the sheet that offers to mark it.
    assert_eq!(ledger.day(day, now).redeemed, SICK_DAY_VOUCHERS + 3);
}

#[test]
fn a_curfew_end_moved_past_now_brings_the_undo_no_closer() {
    let mut ledger = on_a_streak();
    let day = date(2026, 10, 7);
    ledger.mark_sick(day, at("2026-10-07T06:30-07:00")).unwrap();
    // At 07:00, a Curfew until 08:00 makes it the Day before again, for an hour.
    ledger.request(curfew_until(jiff::civil::time(8, 0, 0, 0)), at("2026-10-07T07:00-07:00"));
    let resumed = at("2026-10-07T08:00-07:00");
    assert_eq!(ledger.sick_left(resumed), Some(SICK_DAY_VOUCHERS));
    assert_eq!(ledger.undo_sick(day, resumed), Err(SickRefusal::TooSoon));
    assert_eq!(ledger.undo_sick(day, at("2026-10-08T07:59-07:00")), Err(SickRefusal::TooSoon));
    assert_eq!(ledger.undo_sick(day, at("2026-10-08T08:00-07:00")), Ok(()));
}

/// A Ledger from `start`, with Curfew from 22:00 to `end` and work done at `work`.
fn with_curfew_until(end: jiff::civil::Time, start: &str, work: &str) -> Ledger {
    let settings = voucher_ledger::Settings { curfew_end: end, ..common::settings(24, 3) };
    let mut ledger = Ledger::new(settings, key(), at(start));
    earn(&mut ledger, "work", 14, work);
    ledger
}

#[test]
fn a_curfew_end_moved_across_midnight_brings_the_undo_no_closer() {
    let mut ledger = with_curfew_until(jiff::civil::time(23, 30, 0, 0), "2026-10-01T00:00-07:00", "2026-10-06T10:00-07:00");
    // With Curfew ending at 23:30, 20:00 on the 7th belongs to the 6th.
    let day = date(2026, 10, 6);
    ledger.mark_sick(day, at("2026-10-07T20:00-07:00")).unwrap();
    ledger.request(curfew_until(jiff::civil::time(0, 30, 0, 0)), at("2026-10-07T20:01-07:00"));
    assert_eq!(ledger.undo_sick(day, at("2026-10-07T20:02-07:00")), Err(SickRefusal::TooSoon));
    assert_eq!(ledger.undo_sick(day, at("2026-10-07T23:30-07:00")), Ok(()));
}

#[test]
fn the_clocks_changing_neither_shortens_nor_stretches_the_wait() {
    // Forward: 02:30 doesn't happen on 2026-03-08, so 03:30 stands in for it.
    let half_past = jiff::civil::time(2, 30, 0, 0);
    let mut ledger = with_curfew_until(half_past, "2026-03-01T00:00-08:00", "2026-03-07T10:00-08:00");
    let day = date(2026, 3, 8);
    ledger.mark_sick(day, at("2026-03-08T03:05-07:00")).unwrap();
    assert_eq!(ledger.undo_sick(day, at("2026-03-08T03:30-07:00")), Err(SickRefusal::TooSoon));
    assert_eq!(ledger.undo_sick(day, at("2026-03-09T02:30-07:00")), Ok(()));

    // Back: 01:30 comes twice on 2026-11-01, and 01:05 after the first one
    // belongs to the Day before again.
    let mut ledger = with_curfew_until(jiff::civil::time(1, 30, 0, 0), "2026-10-25T00:00-07:00", "2026-10-31T10:00-07:00");
    let day = date(2026, 10, 31);
    ledger.mark_sick(day, at("2026-11-01T01:05-08:00")).unwrap();
    assert_eq!(ledger.undo_sick(day, at("2026-11-01T01:06-08:00")), Err(SickRefusal::TooSoon));
    assert_eq!(ledger.undo_sick(day, at("2026-11-01T01:30-08:00")), Ok(()));
}

#[test]
fn a_later_curfew_end_puts_the_undo_off_too() {
    let mut ledger = on_a_streak();
    let day = date(2026, 10, 7);
    ledger.mark_sick(day, at("2026-10-07T09:00-07:00")).unwrap();
    ledger.request(curfew_until(jiff::civil::time(8, 0, 0, 0)), at("2026-10-07T10:00-07:00"));
    assert_eq!(ledger.undo_sick(day, at("2026-10-08T06:01-07:00")), Err(SickRefusal::TooSoon));
    assert_eq!(ledger.undo_sick(day, at("2026-10-08T08:00-07:00")), Ok(()));
}

#[test]
fn an_earlier_curfew_end_only_counts_once_it_applies() {
    let mut ledger = on_a_streak();
    let day = date(2026, 10, 7);
    let marked = ledger.mark_sick(day, at("2026-10-07T09:00-07:00")).unwrap();
    // A Loosening: it waits for the Day to end.
    ledger.request(curfew_until(jiff::civil::time(4, 0, 0, 0)), at("2026-10-07T10:00-07:00"));
    assert_eq!(ledger.undo_sick(day, at("2026-10-08T04:01-07:00")), Err(SickRefusal::TooSoon));
    assert_eq!(ledger.undo_sick(day, marked.undo_from), Ok(()));
}

#[test]
fn the_bank_need_only_cover_what_a_sick_day_tears() {
    let mut ledger = on_a_streak();
    ledger.redeem_many(5, at("2026-10-07T08:00-07:00")).unwrap();
    ledger.mark_sick(date(2026, 10, 7), at("2026-10-07T09:00-07:00")).unwrap();
    assert_eq!(ledger.bank(), 9);
    assert_eq!(ledger.redeem_many(10, at("2026-10-07T10:00-07:00")).unwrap().vouchers, 1);
    // Any other Day still tears all of them or none.
    assert_eq!(ledger.redeem_many(9, at("2026-10-08T10:00-07:00")), Err(Refusal::EmptyBank));
}

#[test]
fn a_new_ledger_exports_the_day_before_it_if_that_was_sick() {
    let mut ledger = fresh();
    let now = at("2026-10-01T09:00-07:00");
    ledger.mark_sick(date(2026, 9, 30), now).unwrap();
    assert_eq!(ledger.first_day(now), date(2026, 9, 30));
}

#[test]
fn lowering_the_limit_applies_at_once_even_on_a_sick_day() {
    let mut ledger = on_a_streak();
    let day = date(2026, 10, 7);
    let now = at("2026-10-07T09:00-07:00");
    ledger.mark_sick(day, now).unwrap();
    ledger.redeem_many(2, now).unwrap();
    assert_eq!(ledger.request(Change::SickDayVouchers(3), now), Effect::Now);
    assert_eq!((ledger.sick_left(now), ledger.day(day, now).sick_most), (Some(1), 3));
    assert_eq!(ledger.request(Change::SickDayVouchers(1), now), Effect::Now);
    assert_eq!(ledger.sick_left(now), Some(0));
    assert_eq!(ledger.redeem_many(1, now), Err(Refusal::SickDay));
    // Never none: that would close the Bank.
    ledger.request(Change::SickDayVouchers(0), now);
    assert_eq!(ledger.settings(now).sick_day_vouchers, 1);
}

#[test]
fn raising_the_limit_waits_for_the_next_day() {
    let mut ledger = on_a_streak();
    let now = at("2026-10-07T09:00-07:00");
    let next = at("2026-10-08T06:00-07:00");
    ledger.mark_sick(date(2026, 10, 7), now).unwrap();
    assert_eq!(ledger.request(Change::SickDayVouchers(10), now), Effect::At(next));
    assert_eq!(ledger.sick_left(now), Some(6));
    // The new limit outlives a restart, for the Day that starts with it.
    let mut ledger = Ledger::load(&ledger.save(), key()).unwrap();
    ledger.mark_sick(date(2026, 10, 8), next).unwrap();
    assert_eq!(ledger.sick_left(next), Some(10));
}

#[test]
fn a_raised_limit_never_reaches_back() {
    let mut ledger = on_a_streak();
    let day = date(2026, 10, 7);
    ledger.redeem_many(9, at("2026-10-07T12:00-07:00")).unwrap();
    ledger.request(Change::SickDayVouchers(12), at("2026-10-07T21:00-07:00"));
    let morning = at("2026-10-08T09:00-07:00");
    assert_eq!(ledger.settings(morning).sick_day_vouchers, 12);
    let mut ledger = Ledger::load(&ledger.save(), key()).unwrap();
    assert_eq!(ledger.mark_sick(day, morning), Err(SickRefusal::TooManyTorn));
    assert_eq!((ledger.day(day, morning).sick_most, ledger.today(morning).sick_most), (6, 12));
    // Nor when Curfew's end moves later, giving the morning back to that Day.
    ledger.request(curfew_until(jiff::civil::time(8, 0, 0, 0)), morning);
    assert_eq!(ledger.mark_sick(day, morning), Err(SickRefusal::TooManyTorn));
}

#[test]
fn a_raise_waits_for_curfews_end_when_that_is_not_the_morning_boundary() {
    let mut settings = common::settings(24, 3);
    settings.curfew_end = jiff::civil::time(5, 0, 0, 0);
    let mut ledger = Ledger::new(settings, key(), at("2026-10-01T00:00-07:00"));
    ledger.mark_sick(date(2026, 10, 7), at("2026-10-07T05:10-07:00")).unwrap();
    let effect = ledger.request(Change::SickDayVouchers(10), at("2026-10-07T05:20-07:00"));
    assert_eq!(effect, Effect::At(at("2026-10-08T05:00-07:00")));
    assert_eq!(ledger.sick_left(at("2026-10-07T06:10-07:00")), Some(6));
}

#[test]
fn a_second_raise_never_reaches_back_either() {
    let mut ledger = on_a_streak();
    let day = date(2026, 10, 7);
    ledger.redeem_many(9, at("2026-10-07T12:00-07:00")).unwrap();
    ledger.request(Change::SickDayVouchers(10), at("2026-10-07T21:00-07:00"));
    // Curfew's end moves later, so 07:00 is that Day again, and a raise waits only an hour.
    let early = at("2026-10-08T07:00-07:00");
    ledger.request(curfew_until(jiff::civil::time(8, 0, 0, 0)), early);
    assert_eq!(ledger.request(Change::SickDayVouchers(12), early), Effect::At(at("2026-10-08T08:00-07:00")));
    assert_eq!(ledger.mark_sick(day, at("2026-10-08T08:01-07:00")), Err(SickRefusal::TooManyTorn));
}

#[test]
fn a_day_keeps_its_limit_when_curfews_end_moves_onto_the_raise() {
    let mut settings = common::settings(24, 3);
    settings.curfew_end = jiff::civil::time(8, 0, 0, 0);
    let mut ledger = Ledger::new(settings, key(), at("2026-10-01T00:00-07:00"));
    let evening = at("2026-10-06T20:00-07:00");
    ledger.request(Change::SickDayVouchers(12), evening);
    ledger.request(curfew_until(jiff::civil::time(6, 0, 0, 0)), evening);
    // The Day starts at 06:00, two hours before the raise.
    let day = date(2026, 10, 7);
    ledger.mark_sick(day, at("2026-10-07T06:30-07:00")).unwrap();
    assert_eq!(ledger.sick_left(at("2026-10-07T08:30-07:00")), Some(6));
    ledger.request(curfew_until(jiff::civil::time(8, 0, 0, 0)), at("2026-10-07T09:00-07:00"));
    assert_eq!(ledger.sick_left(at("2026-10-07T09:01-07:00")), Some(6));
}

#[test]
fn a_raise_on_the_morning_the_clocks_skip_curfews_end_waits_a_day() {
    let mut settings = common::settings(24, 3);
    settings.curfew_end = jiff::civil::time(2, 30, 0, 0);
    let mut ledger = Ledger::new(settings, key(), at("2026-03-01T00:00-08:00"));
    let now = at("2026-03-08T03:05-07:00");
    ledger.mark_sick(date(2026, 3, 8), now).unwrap();
    ledger.request(Change::SickDayVouchers(12), now);
    assert_eq!(ledger.sick_left(at("2026-03-08T12:00-07:00")), Some(6));
    assert_eq!(ledger.today(at("2026-03-09T12:00-07:00")).sick_most, 12);
}

#[test]
fn in_the_grace_period_a_raise_counts_today_but_not_yesterday() {
    let mut ledger = on_a_streak();
    ledger.redeem_many(9, at("2026-10-07T12:00-07:00")).unwrap();
    let now = at("2026-10-08T09:00-07:00");
    ledger.start_grace(at("2026-10-07T09:00-07:00"));
    assert_eq!(ledger.request(Change::SickDayVouchers(12), now), Effect::Now);
    assert_eq!(ledger.mark_sick(date(2026, 10, 7), now), Err(SickRefusal::TooManyTorn));
    ledger.mark_sick(date(2026, 10, 8), now).unwrap();
    assert_eq!(ledger.sick_left(now), Some(12));
}

#[test]
fn a_day_begun_and_then_given_back_keeps_its_limit() {
    let mut ledger = on_a_streak();
    let day = date(2026, 10, 7);
    ledger.redeem_many(9, at("2026-10-07T06:10-07:00")).unwrap();
    // Curfew's end moves later, so the Day begins again at 08:00.
    let early = at("2026-10-07T07:00-07:00");
    ledger.request(curfew_until(jiff::civil::time(8, 0, 0, 0)), early);
    ledger.request(Change::SickDayVouchers(12), early);
    let again = at("2026-10-07T08:01-07:00");
    assert_eq!(ledger.mark_sick(day, again), Err(SickRefusal::TooManyTorn));
    assert_eq!(ledger.today(at("2026-10-08T09:00-07:00")).sick_most, 12);
}

#[test]
fn changes_that_fell_due_while_the_ledger_was_off_apply_in_time_order() {
    let mut settings = common::settings(24, 3);
    settings.curfew_end = jiff::civil::time(8, 0, 0, 0);
    let mut ledger = Ledger::new(settings, key(), at("2026-10-01T00:00-07:00"));
    let evening = at("2026-10-06T20:00-07:00");
    ledger.request(Change::SickDayVouchers(12), evening);
    ledger.request(curfew_until(jiff::civil::time(6, 0, 0, 0)), evening);
    // Back on at 09:00: the Day began at 06:00, before the raise at 08:00.
    assert_eq!(ledger.today(at("2026-10-07T09:00-07:00")).sick_most, 6);
    assert_eq!(ledger.today(at("2026-10-08T09:00-07:00")).sick_most, 12);
}

#[test]
fn a_state_saved_before_the_limit_could_change_still_knows_which_days_began() {
    let mut ledger = on_a_streak();
    let day = date(2026, 10, 7);
    ledger.mark_sick(day, at("2026-10-07T06:10-07:00")).unwrap();
    ledger.request(curfew_until(jiff::civil::time(8, 0, 0, 0)), at("2026-10-07T07:00-07:00"));
    let mut saved: serde_json::Value = serde_json::from_str(&ledger.save()).unwrap();
    let state = saved.as_object_mut().unwrap();
    assert!(state.remove("last_begun").is_some() && state.remove("sick_limits").is_some());
    assert!(state["settings"].as_object_mut().unwrap().remove("sick_day_vouchers").is_some());

    let mut ledger = Ledger::load(&saved.to_string(), key()).unwrap();
    ledger.request(Change::SickDayVouchers(12), at("2026-10-07T07:10-07:00"));
    assert_eq!(ledger.sick_left(at("2026-10-07T08:01-07:00")), Some(6));
    ledger.today(at("2026-10-07T08:01-07:00"));
    assert_eq!(ledger.sick_left(at("2026-10-07T08:01-07:00")), Some(6));
}

#[test]
fn a_raise_and_an_earlier_curfew_end_due_together_both_start_the_next_day() {
    let evening = at("2026-10-07T20:00-07:00");
    let earlier = curfew_until(jiff::civil::time(5, 0, 0, 0));
    for changes in [[earlier.clone(), Change::SickDayVouchers(12)], [Change::SickDayVouchers(12), earlier]] {
        let mut ledger = on_a_streak();
        for change in changes {
            ledger.request(change, evening);
        }
        assert_eq!(ledger.today(at("2026-10-08T09:00-07:00")).sick_most, 12);
        assert_eq!(ledger.day(date(2026, 10, 7), at("2026-10-08T09:00-07:00")).sick_most, 6);
    }
}
