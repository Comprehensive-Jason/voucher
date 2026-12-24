use std::collections::BTreeMap;

use ed25519_dalek::SigningKey;
use jiff::{Timestamp, civil::time, tz::TimeZone};
use voucher_ledger::{
    BlockedApp, BlockedSite, Blocklist, Change, Effect, Ledger, Settings, YOUTUBE_IN_SEARCH,
    default_blocklists, default_sources,
};

fn settings() -> Settings {
    Settings {
        time_zone: TimeZone::get("America/Los_Angeles").unwrap(),
        bank_limit: 24,
        unlock_minutes: 10,
        curfew_start: time(22, 0, 0, 0),
        curfew_end: time(6, 0, 0, 0),
        morning_boundary: time(6, 0, 0, 0),
        daily_goal: 16,
        earn_in_curfew: true,
        sources: default_sources(),
        blocklists: default_blocklists(),
        released_devices: Default::default(),
    }
}

fn at(moment: &str) -> Timestamp {
    moment.parse().unwrap()
}

const NOON: &str = "2026-10-07T12:00-07:00";
const NEXT_MORNING: &str = "2026-10-08T06:00-07:00";

fn fresh() -> Ledger {
    Ledger::new(
        settings(),
        SigningKey::from_bytes(&[7; 32]),
        at("2026-10-01T00:00-07:00"),
    )
}

fn app(package: &str, on: bool) -> BlockedApp {
    BlockedApp {
        package: package.into(),
        label: package.into(),
        note: None,
        on,
        added: true,
    }
}

fn blocks(ledger: &mut Ledger, moment: &str, what: &str) -> bool {
    let blocked = ledger.blocked(at(moment));
    blocked.apps.iter().chain(&blocked.sites).any(|b| b == what)
}

#[test]
fn the_premade_lists_block_their_apps_and_sites_from_the_start() {
    let mut ledger = fresh();

    assert!(blocks(&mut ledger, NOON, "com.instagram.android"));
    assert!(blocks(&mut ledger, NOON, "youtube.com"));
    assert!(blocks(&mut ledger, NOON, "list:invidious"));
}

#[test]
fn adding_an_app_blocks_it_now_and_switching_it_off_waits_for_morning() {
    let mut ledger = fresh();
    let add = Change::BlockApp {
        list: "reddit".into(),
        app: app("com.example.reader", true),
    };

    assert_eq!(ledger.request(add, at(NOON)), Effect::Now);
    assert!(blocks(&mut ledger, NOON, "com.example.reader"));

    let off = Change::BlockApp {
        list: "reddit".into(),
        app: app("com.example.reader", false),
    };
    assert!(matches!(ledger.request(off, at(NOON)), Effect::At(_)));
    assert!(blocks(
        &mut ledger,
        "2026-10-07T23:00-07:00",
        "com.example.reader"
    ));
    assert!(!blocks(&mut ledger, NEXT_MORNING, "com.example.reader"));
}

#[test]
fn switching_a_blocklist_off_waits_and_switching_it_on_is_immediate() {
    let mut ledger = fresh();

    let off = ledger.request(
        Change::BlocklistOn {
            id: "instagram".into(),
            on: false,
        },
        at(NOON),
    );
    assert!(matches!(off, Effect::At(_)));
    assert!(blocks(&mut ledger, NOON, "instagram.com"));
    assert!(!blocks(&mut ledger, NEXT_MORNING, "instagram.com"));

    let on = ledger.request(
        Change::BlocklistOn {
            id: "instagram".into(),
            on: true,
        },
        at(NEXT_MORNING),
    );
    assert_eq!(on, Effect::Now);
    assert!(blocks(&mut ledger, NEXT_MORNING, "instagram.com"));
}

#[test]
fn a_new_blocklist_and_a_rename_apply_now() {
    let mut ledger = fresh();
    let games = Blocklist {
        name: "Games".into(),
        color: "#7d8cff".into(),
        premade: false,
        on: true,
        apps: vec![app("com.example.game", true)],
        sites: vec![BlockedSite {
            site: "example-games.com".into(),
            note: None,
            on: true,
            added: true,
            allowed: false,
        }],
    };

    assert_eq!(
        ledger.request(
            Change::NewBlocklist {
                id: "puzzles".into(),
                list: games
            },
            at(NOON)
        ),
        Effect::Now
    );
    assert_eq!(
        ledger.request(
            Change::RenameBlocklist {
                id: "puzzles".into(),
                name: "Play".into()
            },
            at(NOON)
        ),
        Effect::Now
    );

    assert!(blocks(&mut ledger, NOON, "example-games.com"));
    assert_eq!(ledger.settings(at(NOON)).blocklists["puzzles"].name, "Play");
}

#[test]
fn deleting_a_blocklist_waits_for_morning() {
    let mut ledger = fresh();

    let effect = ledger.request(Change::DeleteBlocklist("reddit".into()), at(NOON));

    assert!(matches!(effect, Effect::At(_)));
    assert!(blocks(&mut ledger, NOON, "reddit.com"));
    assert!(!blocks(&mut ledger, NEXT_MORNING, "reddit.com"));
}

#[test]
fn resetting_a_premade_list_that_only_restores_entries_applies_now() {
    let mut ledger = fresh();
    let off = Change::BlockSite {
        list: "youtube".into(),
        site: BlockedSite {
            site: "youtu.be".into(),
            note: None,
            on: false,
            added: false,
            allowed: false,
        },
    };
    ledger.request(off, at("2026-10-06T12:00-07:00"));
    assert!(!blocks(&mut ledger, NOON, "youtu.be"));

    assert_eq!(
        ledger.request(Change::ResetBlocklist("youtube".into()), at(NOON)),
        Effect::Now
    );
    assert!(blocks(&mut ledger, NOON, "youtu.be"));
}

#[test]
fn a_new_blocklist_never_replaces_an_existing_one() {
    let mut ledger = fresh();
    let empty = Blocklist {
        name: "Games".into(),
        color: "#7d8cff".into(),
        premade: false,
        on: true,
        apps: vec![],
        sites: vec![],
    };

    ledger.request(
        Change::NewBlocklist {
            id: "games".into(),
            list: empty,
        },
        at(NOON),
    );

    assert!(blocks(&mut ledger, NOON, "category:game"));
}

#[test]
fn games_and_browsers_without_site_blocking_are_premade_lists() {
    let mut ledger = fresh();

    assert!(blocks(&mut ledger, NOON, "category:game"));
    assert!(blocks(&mut ledger, NOON, "com.sec.android.app.sbrowser"));
    assert!(blocks(&mut ledger, NOON, "com.futo.platformplayer"));
}

#[test]
fn a_lower_workout_heart_rate_waits_for_morning_and_a_higher_one_applies_now() {
    let mut ledger = fresh();
    let rate = |ledger: &mut Ledger, moment| ledger.settings(at(moment)).sources["workout"].workout_heart_rate;
    assert_eq!(rate(&mut ledger, NOON), Some(150));

    assert_eq!(ledger.request(Change::WorkoutHeartRate(155), at(NOON)), Effect::Now);
    assert!(matches!(ledger.request(Change::WorkoutHeartRate(140), at(NOON)), Effect::At(_)));
    assert_eq!(rate(&mut ledger, NOON), Some(155));
    assert_eq!(rate(&mut ledger, NEXT_MORNING), Some(140));
}

#[test]
fn a_maximum_heart_rate_from_an_older_app_sets_the_workout_heart_rate_it_implies() {
    let mut ledger = fresh();

    // 77% of 210 is 161.7: higher than 150, so it applies now.
    assert_eq!(ledger.request(Change::MaxHeartRate(210), at(NOON)), Effect::Now);
    let workout = &ledger.settings(at(NOON)).sources["workout"];
    assert_eq!((workout.max_heart_rate, workout.workout_heart_rate), (None, Some(162)));
    // 77% of 190 is 146: lower, so it waits.
    assert!(matches!(ledger.request(Change::MaxHeartRate(190), at(NOON)), Effect::At(_)));
    assert_eq!(ledger.settings(at(NEXT_MORNING)).sources["workout"].workout_heart_rate, Some(146));
}

#[test]
fn a_higher_workout_heart_rate_cancels_a_lower_maximum_an_older_app_left_waiting() {
    let mut ledger = fresh();

    assert!(matches!(ledger.request(Change::MaxHeartRate(180), at(NOON)), Effect::At(_)));
    assert_eq!(ledger.request(Change::WorkoutHeartRate(155), at(NOON)), Effect::Now);
    assert_eq!(ledger.settings(at(NEXT_MORNING)).sources["workout"].workout_heart_rate, Some(155));
}

#[test]
fn a_ledger_saved_with_a_maximum_heart_rate_loads_with_the_workout_heart_rate_it_implies() {
    // A Ledger from before 2026-12-23, its maximum 198 and a lower 180 waiting.
    let mut saved: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/state-before-planned.json")).unwrap();
    let workout = &mut saved["settings"]["sources"]["workout"];
    assert!(workout.get("workout_heart_rate").is_none());
    workout["max_heart_rate"] = 198.into();
    saved["pending"] = serde_json::json!([[{ "MaxHeartRate": 180 }, "2026-10-12T13:00:00Z"]]);

    let mut ledger = Ledger::load(&saved.to_string(), SigningKey::from_bytes(&[7; 32])).unwrap();
    let rate = |ledger: &mut Ledger, moment| ledger.settings(at(moment)).sources["workout"].workout_heart_rate;
    assert_eq!(rate(&mut ledger, "2026-10-11T12:00-07:00"), Some(152));
    assert_eq!(rate(&mut ledger, "2026-10-12T07:00-07:00"), Some(139));
    // Older phones keep the maximum they had.
    assert_eq!(ledger.settings(at("2026-10-12T07:00-07:00")).sources["workout"].max_heart_rate, Some(198));

    // Saved and loaded again, it keeps its own.
    let mut again = Ledger::load(&ledger.save(), SigningKey::from_bytes(&[7; 32])).unwrap();
    assert_eq!(rate(&mut again, "2026-10-12T07:00-07:00"), Some(139));
}

#[test]
fn colours_change_at_once_and_only_take_hex_values() {
    let mut ledger = fresh();
    let now = at("2026-10-07T12:00-07:00");
    ledger.setup(vec![], true, now);

    ledger.request(
        Change::SourceColor {
            id: "obsidian".into(),
            color: Some("#7fe6d2".into()),
        },
        now,
    );
    ledger.request(
        Change::BlocklistColor {
            id: "reddit".into(),
            color: "#9cc2ff".into(),
        },
        now,
    );
    ledger.request(
        Change::BlocklistColor {
            id: "reddit".into(),
            color: "red; drop".into(),
        },
        now,
    );

    let settings = ledger.settings(now);
    assert_eq!(
        settings.sources["obsidian"].color.as_deref(),
        Some("#7fe6d2")
    );
    assert_eq!(settings.blocklists["reddit"].color, "#9cc2ff");
    assert!(ledger.pending(now).is_empty());

    ledger.request(
        Change::SourceColor {
            id: "obsidian".into(),
            color: None,
        },
        now,
    );
    assert_eq!(ledger.settings(now).sources["obsidian"].color, None);
}

#[test]
fn colours_saved_in_an_old_swatch_load_as_the_new_one() {
    let ledger = fresh();
    let mut saved: serde_json::Value = serde_json::from_str(&ledger.save()).unwrap();
    // Dusty violet, now Light orchid; the old Instagram default; the old
    // Games default, Curfew's own indigo; and a colour no swatch ever had.
    saved["settings"]["sources"]["obsidian"]["color"] = "#9890D0".into();
    saved["settings"]["sources"]["anki"]["color"] = "#123456".into();
    saved["settings"]["blocklists"]["instagram"]["color"] = "#e5609b".into();
    saved["settings"]["blocklists"]["games"]["color"] = "#7d8cff".into();

    let mut ledger = Ledger::load(&saved.to_string(), SigningKey::from_bytes(&[7; 32])).unwrap();
    let settings = ledger.settings(at(NOON)).clone();
    assert_eq!(
        settings.sources["obsidian"].color.as_deref(),
        Some("#f698fe")
    );
    assert_eq!(settings.sources["anki"].color.as_deref(), Some("#123456"));
    assert_eq!(settings.blocklists["instagram"].color, "#e6688d");
    assert_eq!(settings.blocklists["games"].color, "#d26ec1");
    // A fresh Ledger's premade blocklists are on the palette already.
    assert_eq!(default_blocklists()["browsers"].color, "#7dd9fb");
}

#[test]
fn games_on_mobile_and_games_in_launchers_are_separate_entries() {
    let mut ledger = fresh();
    let games = &ledger.settings(at(NOON)).blocklists["games"].apps;
    assert_eq!(games[0].label, "Every game on mobile");
    assert_eq!(games[1].label, "Games in launchers");

    assert!(blocks(&mut ledger, NOON, "category:game"));
    assert!(blocks(&mut ledger, NOON, "category:launcher-game"));
}

#[test]
fn a_ledger_saved_with_one_every_game_entry_gets_games_in_launchers_once() {
    let ledger = fresh();
    let mut saved: serde_json::Value = serde_json::from_str(&ledger.save()).unwrap();
    saved.as_object_mut().unwrap().remove("launcher_games");
    let old = serde_json::json!({ "package": "category:game", "label": "Every game", "note": "Apps marked as games", "on": false, "added": false });
    saved["settings"]["blocklists"]["games"]["apps"] = serde_json::json!([old, { "package": "win:steam.exe", "label": "Steam", "on": true, "added": false }]);
    saved["settings"]["blocklists"]["mine"] = serde_json::json!({ "name": "Mine", "color": "#d26ec1", "premade": false, "on": true,
        "apps": [{ "package": "category:game", "label": "Every game", "on": true, "added": true }], "sites": [] });

    let key = || SigningKey::from_bytes(&[7; 32]);
    let mut ledger = Ledger::load(&saved.to_string(), key()).unwrap();
    let lists = ledger.settings(at(NOON)).blocklists.clone();
    let entries = |id: &str| lists[id].apps.iter().map(|a| (a.package.clone(), a.label.clone(), a.on, a.added)).collect::<Vec<_>>();

    // Beside the old entry, on or off as it was; the old one is renamed.
    assert_eq!(entries("games")[..2], [
        ("category:game".into(), "Every game on mobile".into(), false, false),
        ("category:launcher-game".into(), "Games in launchers".into(), false, false),
    ]);
    assert_eq!(entries("mine"), [
        ("category:game".into(), "Every game on mobile".into(), true, true),
        ("category:launcher-game".into(), "Games in launchers".into(), true, true),
    ]);
    assert!(blocks(&mut ledger, NOON, "category:launcher-game"));

    // Once: removing the new entry later isn't undone by the next load.
    let mut saved: serde_json::Value = serde_json::from_str(&ledger.save()).unwrap();
    saved["settings"]["blocklists"]["mine"]["apps"].as_array_mut().unwrap().truncate(1);
    let mut ledger = Ledger::load(&saved.to_string(), key()).unwrap();
    assert_eq!(ledger.settings(at(NOON)).blocklists["mine"].apps.len(), 1);
}

fn allowed(ledger: &mut Ledger, moment: &str, site: &str) -> bool {
    ledger.blocked(at(moment)).allowed_sites.iter().any(|s| s == site)
}

fn site(site: &str, on: bool, allowed: bool) -> BlockedSite {
    BlockedSite {
        site: site.into(),
        note: None,
        on,
        added: true,
        allowed,
    }
}

#[test]
fn youtube_music_is_allowed_inside_the_premade_youtube_list() {
    let mut ledger = fresh();

    assert!(blocks(&mut ledger, NOON, "youtube.com"));
    assert!(allowed(&mut ledger, NOON, "music.youtube.com"));
    assert!(!blocks(&mut ledger, NOON, "music.youtube.com"));
}

#[test]
fn google_sign_in_passes_through_the_premade_youtube_list() {
    let mut ledger = fresh();

    // Signing in to Google redirects through accounts.youtube.com.
    assert!(allowed(&mut ledger, NOON, "accounts.youtube.com"));
    assert!(!blocks(&mut ledger, NOON, "accounts.youtube.com"));
    assert!(blocks(&mut ledger, NOON, "youtube.com"));
}

#[test]
fn allowing_a_site_waits_for_morning_and_taking_it_away_is_immediate() {
    let mut ledger = fresh();
    let allow = Change::BlockSite {
        list: "reddit".into(),
        site: site("old.reddit.com", true, true),
    };

    assert!(matches!(ledger.request(allow, at(NOON)), Effect::At(_)));
    assert!(!allowed(&mut ledger, NOON, "old.reddit.com"));
    assert!(allowed(&mut ledger, NEXT_MORNING, "old.reddit.com"));

    let off = Change::BlockSite {
        list: "reddit".into(),
        site: site("old.reddit.com", false, true),
    };
    assert_eq!(ledger.request(off, at(NEXT_MORNING)), Effect::Now);
    assert!(!allowed(&mut ledger, NEXT_MORNING, "old.reddit.com"));

    let back_on = Change::BlockSite {
        list: "reddit".into(),
        site: site("old.reddit.com", true, true),
    };
    assert!(matches!(
        ledger.request(back_on, at(NEXT_MORNING)),
        Effect::At(_)
    ));
    let remove = Change::RemoveSite {
        list: "reddit".into(),
        site: "old.reddit.com".into(),
    };
    assert_eq!(ledger.request(remove, at(NEXT_MORNING)), Effect::Now);
}

#[test]
fn a_site_one_list_blocks_stays_blocked_when_another_allows_it() {
    let mut ledger = fresh();
    let mut music = Blocklist {
        name: "Music".into(),
        color: "#7d8cff".into(),
        premade: false,
        on: true,
        apps: vec![],
        sites: vec![site("music.youtube.com", true, false)],
    };

    // Blocking it outright is a Tightening, so it applies now.
    let new = Change::NewBlocklist {
        id: "music".into(),
        list: music.clone(),
    };
    assert_eq!(ledger.request(new, at(NOON)), Effect::Now);
    assert!(blocks(&mut ledger, NOON, "music.youtube.com"));
    assert!(!allowed(&mut ledger, NOON, "music.youtube.com"));

    // A maintained list can't be allowed.
    music.sites = vec![site("list:invidious", true, true)];
    ledger.request(
        Change::NewBlocklist {
            id: "viewers".into(),
            list: music,
        },
        at(NOON),
    );
    assert!(blocks(&mut ledger, NOON, "list:invidious"));
    assert!(!allowed(&mut ledger, NOON, "list:invidious"));
}

#[test]
fn a_ledger_saved_before_allowed_sites_loads_every_site_as_blocked() {
    let ledger = fresh();
    let mut saved: serde_json::Value = serde_json::from_str(&ledger.save()).unwrap();
    // As saved before 2026-12-09: no `allowed` on any site, and the
    // premade YouTube list without YouTube Music.
    saved["settings"]["blocklists"]["youtube"]["sites"] = serde_json::json!([
        { "site": "youtube.com", "note": "All subdomains", "on": true, "added": false },
        { "site": "youtu.be", "on": true, "added": false },
    ]);

    let mut ledger = Ledger::load(&saved.to_string(), SigningKey::from_bytes(&[7; 32])).unwrap();
    let sites = &ledger.settings(at(NOON)).blocklists["youtube"].sites;
    assert!(sites.iter().all(|s| !s.allowed));
    assert!(blocks(&mut ledger, NOON, "youtube.com"));
    assert!(ledger.blocked(at(NOON)).allowed_sites.is_empty());

    // Reset brings YouTube Music in, which opens it, so it waits.
    let reset = ledger.request(Change::ResetBlocklist("youtube".into()), at(NOON));
    assert!(matches!(reset, Effect::At(_)));
    assert!(allowed(&mut ledger, NEXT_MORNING, "music.youtube.com"));
    assert!(allowed(&mut ledger, NEXT_MORNING, "accounts.youtube.com"));
}

#[test]
fn switching_on_a_list_that_allows_sites_inside_it_is_immediate() {
    let mut ledger = fresh();
    let youtube = |on| Change::BlocklistOn {
        id: "youtube".into(),
        on,
    };
    ledger.request(youtube(false), at(NOON));
    assert!(!blocks(&mut ledger, NEXT_MORNING, "youtube.com"));

    // Its Allowed sites (music.youtube.com) open nothing that was blocked.
    assert_eq!(ledger.request(youtube(true), at(NEXT_MORNING)), Effect::Now);
    assert!(blocks(&mut ledger, NEXT_MORNING, "youtube.com"));
    assert!(!blocks(&mut ledger, NEXT_MORNING, "music.youtube.com"));
}

#[test]
fn firefox_on_windows_joins_the_other_browsers_once() {
    assert!(blocks(&mut fresh(), NOON, "win:firefox.exe"));

    let mut saved: serde_json::Value = serde_json::from_str(&fresh().save()).unwrap();
    saved.as_object_mut().unwrap().remove("windows_firefox");
    let apps = saved["settings"]["blocklists"]["browsers"]["apps"].as_array_mut().unwrap();
    apps.retain(|a| a["package"] != "win:firefox.exe");

    let key = || SigningKey::from_bytes(&[7; 32]);
    let mut ledger = Ledger::load(&saved.to_string(), key()).unwrap();
    assert!(blocks(&mut ledger, NOON, "win:firefox.exe"));

    // Once: taking it off later isn't undone by the next load.
    let mut saved: serde_json::Value = serde_json::from_str(&ledger.save()).unwrap();
    let apps = saved["settings"]["blocklists"]["browsers"]["apps"].as_array_mut().unwrap();
    apps.retain(|a| a["package"] != "win:firefox.exe");
    let mut ledger = Ledger::load(&saved.to_string(), key()).unwrap();
    assert!(!blocks(&mut ledger, NOON, "win:firefox.exe"));
}

#[test]
fn youtube_in_search_results_joins_the_youtube_list_once() {
    assert!(blocks(&mut fresh(), NOON, YOUTUBE_IN_SEARCH));

    let key = || SigningKey::from_bytes(&[7; 32]);
    let youtube_sites = |ledger: &Ledger| -> Vec<serde_json::Value> {
        let saved: serde_json::Value = serde_json::from_str(&ledger.save()).unwrap();
        saved["settings"]["blocklists"]["youtube"]["sites"].as_array().unwrap().clone()
    };
    // An older state.json: no entry, and youtube.com on, off, or taken off
    // the list (None).
    let older_with = |youtube_on: Option<bool>| {
        let mut saved: serde_json::Value = serde_json::from_str(&fresh().save()).unwrap();
        saved.as_object_mut().unwrap().remove("youtube_in_search");
        let sites = saved["settings"]["blocklists"]["youtube"]["sites"].as_array_mut().unwrap();
        sites.retain(|s| s["site"] != YOUTUBE_IN_SEARCH);
        match youtube_on {
            Some(on) => sites.iter_mut().filter(|s| s["site"] == "youtube.com").for_each(|s| s["on"] = on.into()),
            None => sites.retain(|s| s["site"] != "youtube.com"),
        }
        Ledger::load(&saved.to_string(), key()).unwrap()
    };
    let older = |youtube_on: bool| older_with(Some(youtube_on));

    let mut ledger = older(true);
    assert!(blocks(&mut ledger, NOON, YOUTUBE_IN_SEARCH));
    // After the list's domains, before its maintained lists and Allowed sites.
    let order: Vec<_> = youtube_sites(&ledger).iter().map(|s| s["site"].as_str().unwrap().to_string()).collect();
    assert_eq!(order[..4], ["youtube.com", "youtu.be", YOUTUBE_IN_SEARCH, "list:invidious"]);

    // Off where youtube.com is off, so nothing new is blocked.
    let mut ledger = older(false);
    assert!(!blocks(&mut ledger, NOON, YOUTUBE_IN_SEARCH));
    // Off where youtube.com was taken off the list, too.
    let mut ledger = older_with(None);
    assert!(youtube_sites(&ledger).iter().any(|s| s["site"] == YOUTUBE_IN_SEARCH));
    assert!(!blocks(&mut ledger, NOON, YOUTUBE_IN_SEARCH));

    // Once: taking it off later isn't undone by the next load.
    let mut saved: serde_json::Value = serde_json::from_str(&older(true).save()).unwrap();
    let sites = saved["settings"]["blocklists"]["youtube"]["sites"].as_array_mut().unwrap();
    sites.retain(|s| s["site"] != YOUTUBE_IN_SEARCH);
    let mut ledger = Ledger::load(&saved.to_string(), key()).unwrap();
    assert!(!youtube_sites(&ledger).iter().any(|s| s["site"] == YOUTUBE_IN_SEARCH));
    assert!(!blocks(&mut ledger, NOON, YOUTUBE_IN_SEARCH));
}

#[test]
fn allowing_a_site_inside_a_maintained_list_waits_for_morning() {
    let mut ledger = fresh();
    // The premade YouTube list blocks the Invidious instances, whose
    // domains the Ledger only learns from their list.
    let allow = Change::BlockSite {
        list: "youtube".into(),
        site: site("www.yewtu.be", true, true),
    };
    assert!(matches!(ledger.request(allow, at(NOON)), Effect::At(_)));
}

#[test]
fn a_new_list_allowing_a_site_outside_the_maintained_lists_is_immediate() {
    let news = Blocklist {
        name: "News".into(),
        color: "#7d8cff".into(),
        premade: false,
        on: true,
        apps: vec![],
        sites: vec![
            site("news.example", true, false),
            site("local.news.example", true, true),
        ],
    };
    let new = || Change::NewBlocklist {
        id: "news".into(),
        list: news.clone(),
    };
    // Before the maintained lists are fetched, any site might be one of theirs.
    assert!(matches!(fresh().request(new(), at(NOON)), Effect::At(_)));

    let mut ledger = fresh();
    ledger.set_lists(BTreeMap::from([
        ("invidious".to_string(), vec!["yewtu.be".to_string()]),
        ("piped".to_string(), vec!["piped.video".to_string()]),
    ]));
    assert_eq!(ledger.request(new(), at(NOON)), Effect::Now);
    assert!(blocks(&mut ledger, NOON, "news.example"));

    // One inside a maintained list still waits for morning.
    let allow = Change::BlockSite {
        list: "youtube".into(),
        site: site("www.yewtu.be", true, true),
    };
    assert!(matches!(ledger.request(allow, at(NOON)), Effect::At(_)));
}
