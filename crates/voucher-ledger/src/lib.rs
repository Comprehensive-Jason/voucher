//! The Ledger's rules: crediting Vouchers to the Bank, Redeeming them for
//! signed Unlocks, Curfew, holding Loosenings until the Morning boundary, and
//! keeping score of each Day (the Daily goal, the Streak, and the log).
//! Pure logic: every method takes the current time, so tests can control it.

pub mod access;
pub mod apps;
pub mod clickup;
pub mod faults;
pub mod goals;
pub mod insights;
pub mod instances;
pub mod measures;
pub mod planned;
pub mod todoist;

use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet, VecDeque},
};

use ed25519_dalek::SigningKey;
use jiff::{
    SignedDuration, Timestamp,
    civil::{Date, Time},
    tz::TimeZone,
};
use serde::{Deserialize, Serialize};
use voucher_protocol::{Unlock, sign};

pub use goals::{Direction, Goal, GoalRefusal, GoalView, NewGoal, Period};
pub use insights::{Dismissal, Experiment, ExperimentRefusal, ExperimentStatus, ExperimentVerdict};
pub use measures::{
    CalendarChoice, CalendarDay, CalendarId, CalendarRefusal, Sleep, SleepSession, SleepSource,
};
use measures::{for_each_hour, moment};
pub use planned::{Planned, PlannedBlock, Scheduled, Split};

/// The tunable numbers and times the rules run on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    #[serde(with = "jiff::fmt::serde::tz::required")]
    pub time_zone: TimeZone,
    pub bank_limit: u32,
    pub unlock_minutes: u32,
    pub curfew_start: Time,
    pub curfew_end: Time,
    pub morning_boundary: Time,
    /// Vouchers to earn in a Day for it to count toward the Streak.
    #[serde(default = "default_daily_goal")]
    pub daily_goal: u32,
    /// Whether work done during Curfew earns Vouchers. Off, a task finished
    /// or minutes reported in Curfew count for nothing, so staying up late
    /// never pays. On by default, as every Ledger before it was.
    #[serde(default = "earn_in_curfew_default")]
    pub earn_in_curfew: bool,
    /// The most Vouchers a sick Day lets anyone tear (ADR 0025).
    #[serde(default = "default_sick_day_vouchers")]
    pub sick_day_vouchers: u32,
    /// Every Activity source, by id (`tasks`, `obsidian`, …). Each is a
    /// group: one counter and one Earning rate for all of its members.
    #[serde(default = "default_sources")]
    pub sources: BTreeMap<String, Source>,
    /// Every blocklist, by id. What they block, merged, is the Distractions.
    #[serde(default = "default_blocklists")]
    pub blocklists: BTreeMap<String, Blocklist>,
    /// Devices whose Enforcer may stop blocking and guarding, so Voucher can be uninstalled there.
    #[serde(default)]
    pub released_devices: std::collections::BTreeSet<String>,
}

/// A named set of apps and sites that stay blocked outside an Unlock.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Blocklist {
    pub name: String,
    pub color: String,
    /// Shipped with Voucher, so it can be reset to its original entries.
    pub premade: bool,
    pub on: bool,
    pub apps: Vec<BlockedApp>,
    pub sites: Vec<BlockedSite>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockedApp {
    /// The Android package name.
    pub package: String,
    pub label: String,
    #[serde(default)]
    pub note: Option<String>,
    pub on: bool,
    /// Added by the user rather than shipped with a premade list.
    #[serde(default)]
    pub added: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockedSite {
    /// A domain, which covers its subdomains; `list:<name>` for a
    /// maintained list of domains such as `list:invidious`; or
    /// [`YOUTUBE_IN_SEARCH`], which Android's Enforcer matches itself.
    pub site: String,
    #[serde(default)]
    pub note: Option<String>,
    pub on: bool,
    #[serde(default)]
    pub added: bool,
    /// An Allowed site: a domain kept open inside the sites this blocklist
    /// blocks, such as music.youtube.com inside youtube.com. The most
    /// specific entry wins, so it covers its own subdomains too.
    #[serde(default)]
    pub allowed: bool,
}

/// Everything blocked right now, merged across switched-on blocklists.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Blocked {
    /// Android package names.
    pub apps: Vec<String>,
    /// Domains, and `list:` names for maintained lists.
    pub sites: Vec<String>,
    /// Allowed sites: domains kept open although a domain in `sites` covers
    /// them. A host is blocked when the most specific of these and `sites`
    /// covering it is in `sites`. None is also in `sites`, so a site one
    /// list blocks and another allows stays blocked.
    pub allowed_sites: Vec<String>,
}

/// The blocklist entry for every app Android marks as a game.
pub const MOBILE_GAMES: &str = "category:game";
/// The blocklist entry for every Windows program in a game launcher's games
/// folder (Steam, Epic, GOG, and others); the guard holds the folder list.
pub const LAUNCHER_GAMES: &str = "category:launcher-game";

fn launcher_games(on: bool, added: bool) -> BlockedApp {
    BlockedApp {
        package: LAUNCHER_GAMES.into(),
        label: "Games in launchers".into(),
        note: Some("Steam, Epic, GOG, Xbox, and other launchers".into()),
        on,
        added,
    }
}

/// The blocklists a new Ledger starts with.
pub fn default_blocklists() -> BTreeMap<String, Blocklist> {
    ["instagram", "youtube", "reddit", "games", "browsers"]
        .into_iter()
        .filter_map(|id| Some((id.to_string(), premade_blocklist(id)?)))
        .collect()
}

/// A premade blocklist as shipped, for first runs and for "Reset".
pub fn premade_blocklist(id: &str) -> Option<Blocklist> {
    let app = |package: &str, label: &str, note: Option<&str>| BlockedApp {
        package: package.into(),
        label: label.into(),
        note: note.map(String::from),
        on: true,
        added: false,
    };
    let site = |site: &str, note: Option<&str>| BlockedSite {
        site: site.into(),
        note: note.map(String::from),
        on: true,
        added: false,
        allowed: false,
    };
    let allow = |domain: &str, note: Option<&str>| BlockedSite {
        allowed: true,
        ..site(domain, note)
    };
    let viewer = Some("Alternative viewer");
    let all = Some("All subdomains");
    let maintained = Some("Known public instances, kept up to date");
    let (name, color, apps, sites) = match id {
        "instagram" => (
            "Instagram",
            "#e6688d",
            vec![app("com.instagram.android", "Instagram", None)],
            vec![site("instagram.com", all)],
        ),
        "youtube" => (
            "YouTube",
            "#966973",
            vec![
                app("com.google.android.youtube", "YouTube", None),
                app("org.schabi.newpipe", "NewPipe", viewer),
                app("com.github.libretube", "LibreTube", viewer),
                app("com.futo.platformplayer", "Grayjay", viewer),
            ],
            vec![
                site("youtube.com", all),
                site("youtu.be", None),
                youtube_in_search(true),
                site("list:invidious", maintained),
                site("list:piped", maintained),
                allow("music.youtube.com", Some("YouTube Music")),
                // Google signs in to YouTube on every sign-in by passing
                // through here, so blocking it breaks signing in to Google.
                allow("accounts.youtube.com", Some("Google sign-in")),
            ],
        ),
        // One entry stands for every app Android marks as a game, and one
        // for every program in a Windows launcher's games folder, so new
        // games are covered without editing the list.
        "games" => (
            "Games",
            "#d26ec1",
            vec![
                app(MOBILE_GAMES, "Every game on mobile", Some("Apps marked as games")),
                launcher_games(true, false),
                // Windows: launchers, since games start from them.
                app("win:steam.exe", "Steam", Some("Windows")),
                app(
                    "win:EpicGamesLauncher.exe",
                    "Epic Games Launcher",
                    Some("Windows"),
                ),
                app("win:GalaxyClient.exe", "GOG Galaxy", Some("Windows")),
                app("win:Battle.net.exe", "Battle.net", Some("Windows")),
                app("win:EADesktop.exe", "EA app", Some("Windows")),
            ],
            vec![],
        ),
        // Browsers that ignore the site blocklist would get around it, so
        // they stay paused outside Unlocks like any Distraction.
        "browsers" => (
            "Other browsers",
            "#7dd9fb",
            vec![
                app(
                    "com.sec.android.app.sbrowser",
                    "Samsung Internet",
                    Some("Ignores the site blocklist"),
                ),
                app(
                    "org.mozilla.firefox",
                    "Firefox",
                    Some("Ignores the site blocklist"),
                ),
                app(
                    "org.mozilla.focus",
                    "Firefox Focus",
                    Some("Ignores the site blocklist"),
                ),
                app(
                    "com.duckduckgo.mobile.android",
                    "DuckDuckGo",
                    Some("Ignores the site blocklist"),
                ),
                app(
                    "com.opera.browser",
                    "Opera",
                    Some("Ignores the site blocklist"),
                ),
                app(
                    "com.microsoft.emmx",
                    "Edge",
                    Some("Ignores the site blocklist"),
                ),
                // Windows: Chrome, Brave, and Edge read policy as it changes; these don't.
                windows_firefox(),
                app("win:opera.exe", "Opera", Some("Windows")),
                app("win:vivaldi.exe", "Vivaldi", Some("Windows")),
                app("win:waterfox.exe", "Waterfox", Some("Windows")),
                app("win:librewolf.exe", "LibreWolf", Some("Windows")),
            ],
            vec![],
        ),
        "reddit" => (
            "Reddit",
            "#e2781f",
            vec![app("com.reddit.frontpage", "Reddit", None)],
            vec![site("reddit.com", all)],
        ),
        _ => return None,
    };
    Some(Blocklist {
        name: name.into(),
        color: color.into(),
        premade: true,
        on: true,
        apps,
        sites,
    })
}

/// How one Activity source earns. A source is a group: everything in it
/// shares one counter toward its next Voucher and one Earning rate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    /// What the source is called everywhere, such as "Reading".
    #[serde(default)]
    pub name: String,
    pub kind: SourceKind,
    pub on: bool,
    /// One Voucher per this many minutes: minutes of finished tasks
    /// (Tasks), zone minutes (Workout), or minutes on screen (Focus); or per
    /// this many steps (Steps). The Earning rate. Bigger is slower, so
    /// stricter.
    pub every: u32,
    /// The group's members. Focus: the Android packages, `win:` programs,
    /// and `site:` sites (`site:readwise.io`: a bare lowercase domain, which
    /// also covers its subdomains) whose on-screen time counts, added
    /// together; devices measure site time in the browser and add it to the
    /// group's minutes. Tasks: the services whose finished tasks count
    /// (`todoist`, `clickup`). Workout and Steps: none. No member belongs to
    /// two sources, so nothing earns twice.
    #[serde(default)]
    pub packages: Vec<String>,
    /// Each member's display name, such as "Moon+ Reader Pro".
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub labels: BTreeMap<String, String>,
    /// Workout only, before 2026-12-23: the maximum heart rate zone minutes
    /// were measured against. Only Voucher 0.1.43 and older still read it,
    /// and it no longer changes, so nothing loosens their rule early; it
    /// became [`Source::workout_heart_rate`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_heart_rate: Option<u32>,
    /// Workout only: the heart rate a minute must average to count as one
    /// zone minute, so running counts and a brisk walk (Steps' job) doesn't.
    /// Every Workout source has one once loaded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workout_heart_rate: Option<u32>,
    /// The colour the apps draw this source in, "#rrggbb"; unset means the
    /// app's own default for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceKind {
    /// Finished tasks, scored by Todoist duration or by ClickUp tracked time
    /// with the estimate as a fallback.
    Tasks,
    /// Heart-rate zone minutes, reported by the phone from Health Connect.
    Workout,
    /// Minutes an app is on screen and in use, reported by the phone.
    Focus,
    /// Steps walked, reported by the phone from Health Connect. A Steps
    /// source's rate counts steps, not minutes.
    Steps,
    /// Minutes of plans kept: timed events on its chosen calendars, counted
    /// once they end from the check-in on (in full if it was on time), if the
    /// phone checked in within reach of the event's place (ADR 0024). Each member is a calendar,
    /// `cal:<account>|<name>`. Each kept plan is reported once it ends, through `report_plan`.
    Plans,
}

/// The sources a new Ledger starts with.
pub fn default_sources() -> BTreeMap<String, Source> {
    let source = |name: &str, kind, every, members: &[&str]| Source {
        name: name.into(),
        kind,
        on: true,
        every,
        packages: members.iter().map(|p| p.to_string()).collect(),
        labels: members
            .iter()
            .filter_map(|p| Some((p.to_string(), known_label(p)?.to_string())))
            .collect(),
        max_heart_rate: None,
        workout_heart_rate: None,
        color: None,
    };
    BTreeMap::from([
        (
            "tasks".into(),
            source(
                "Tasks",
                SourceKind::Tasks,
                TASK_MINUTES,
                &["todoist", "clickup"],
            ),
        ),
        (
            "workout".into(),
            Source {
                workout_heart_rate: Some(DEFAULT_WORKOUT_HEART_RATE),
                ..source("Workout", SourceKind::Workout, 15, &[])
            },
        ),
        (
            "obsidian".into(),
            source(
                "Obsidian",
                SourceKind::Focus,
                30,
                &["md.obsidian", "win:Obsidian.exe"],
            ),
        ),
        (
            "reading".into(),
            source(
                "Reading",
                SourceKind::Focus,
                30,
                &[
                    "com.readermobile",
                    "com.flyersoft.moonreaderp",
                    "com.flyersoft.moonreader",
                ],
            ),
        ),
        (
            "anki".into(),
            source(
                "Anki",
                SourceKind::Focus,
                30,
                &["com.ichi2.anki", "win:anki.exe"],
            ),
        ),
        // Off until switched on: not everyone carries a phone that counts steps.
        (
            "steps".into(),
            Source {
                on: false,
                ..source("Steps", SourceKind::Steps, 2000, &[])
            },
        ),
        // Off until a calendar is chosen and it is switched on.
        ("plans".into(), plans_source()),
    ])
}

/// The name the Plans source ships with. It was "Plans" until 2026-12-23,
/// when Sources also gained a Busy time card for calendars, and a name for
/// what it rewards read more clearly beside it.
pub const PLANS_NAME: &str = "Showing up";

/// The Plans source a Ledger starts with: off, with no calendar yet, paying
/// as Tasks does, one Voucher per 30 minutes.
fn plans_source() -> Source {
    Source {
        name: PLANS_NAME.into(),
        kind: SourceKind::Plans,
        on: false,
        every: TASK_MINUTES,
        packages: Vec::new(),
        labels: BTreeMap::new(),
        max_heart_rate: None,
        workout_heart_rate: None,
        color: None,
    }
}

/// Gives a Ledger saved before Plans its Plans source, switched off, once
/// (2026-12-22). One that already has a Plans source keeps it as it is. A
/// group of apps already called `plans`, or one still waiting to start under
/// that id, keeps it, and Plans takes the next free id (`plans-2`).
fn upgrade_plans(state: &mut State) {
    if state.plans {
        return;
    }
    let sources = &state.settings.sources;
    if !sources.values().any(|s| s.kind == SourceKind::Plans) {
        let taken = |id: &str| {
            sources.contains_key(id)
                || state
                    .pending
                    .iter()
                    .any(|(c, _)| matches!(c, Change::AddSource { id: queued, .. } if queued == id))
        };
        let id = std::iter::once("plans".to_string())
            .chain((2..).map(|n| format!("plans-{n}")))
            .find(|id| !taken(id))
            .expect("a free id");
        state.settings.sources.insert(id, plans_source());
    }
    state.plans = true;
}

/// Gives a Workout source without a Workout heart rate one (2026-12-23):
/// the old vigorous line of the maximum heart rate it had, or the default.
/// Before, a minute counted from 64% of the maximum, which a brisk walk
/// reaches; Steps already pays for walking.
fn upgrade_workout_heart_rate(source: &mut Source) {
    if source.kind == SourceKind::Workout && source.workout_heart_rate.is_none() {
        source.workout_heart_rate = Some(
            source
                .max_heart_rate
                .map_or(DEFAULT_WORKOUT_HEART_RATE, workout_rate_from_max),
        );
    }
}

/// Renames a Plans source still called by its old shipped name, "Plans", to
/// [`PLANS_NAME`], once (2026-12-23), running or waiting to start. A name the
/// user chose stays, and so does "Plans" chosen again after the upgrade.
fn upgrade_showing_up(state: &mut State) {
    if state.showing_up {
        return;
    }
    let rename = |s: &mut Source| {
        if s.kind == SourceKind::Plans && s.name == "Plans" {
            s.name = PLANS_NAME.into();
        }
    };
    state.settings.sources.values_mut().for_each(rename);
    for (change, _) in &mut state.pending {
        if let Change::AddSource { source, .. } = change {
            rename(source);
        }
    }
    state.showing_up = true;
}

/// Display names for the members Voucher ships with.
fn known_label(member: &str) -> Option<&'static str> {
    Some(match member {
        "todoist" => "Todoist",
        "clickup" => "ClickUp",
        "md.obsidian" => "Obsidian",
        "win:Obsidian.exe" => "Obsidian for Windows",
        "com.readermobile" => "Readwise Reader",
        "com.flyersoft.moonreaderp" => "Moon+ Reader Pro",
        "com.flyersoft.moonreader" => "Moon+ Reader",
        "com.ichi2.anki" => "AnkiDroid",
        "win:anki.exe" => "Anki for Windows",
        _ => return None,
    })
}

/// Firefox on Windows reads its site policy only as it starts, so one
/// opened during an Unlock stays unblocked after it: it is paused outside
/// Unlocks like the other browsers that ignore the blocklist.
fn windows_firefox() -> BlockedApp {
    BlockedApp {
        package: "win:firefox.exe".into(),
        label: "Firefox".into(),
        note: Some("Windows".into()),
        on: true,
        added: false,
    }
}

/// YouTube videos a search engine plays inside its own results page,
/// which stays on the engine's own host: Google's, DuckDuckGo's, and Yahoo's. Not a
/// domain; Android's Enforcer tells these pages apart by their address.
pub const YOUTUBE_IN_SEARCH: &str = "search:youtube";

fn youtube_in_search(on: bool) -> BlockedSite {
    BlockedSite {
        site: YOUTUBE_IN_SEARCH.into(),
        note: Some("Google, DuckDuckGo, and Yahoo, on Android".into()),
        on,
        added: false,
        allowed: false,
    }
}

/// How a site entry reads in a Marker, as the apps show it: maintained lists
/// and YouTube in search results by name, a domain as itself.
fn site_name(site: &str) -> &str {
    match site {
        "list:invidious" => "Invidious instances",
        "list:piped" => "Piped instances",
        YOUTUBE_IN_SEARCH => "YouTube in search results",
        _ => site,
    }
}

/// Puts YouTube in search results on the premade YouTube list
/// (2026-12-23), after its domains, on where youtube.com is (off where it
/// was taken off the list). Run once, on
/// load: taking it off later stays off.
fn upgrade_youtube_in_search(state: &mut State) {
    if state.youtube_in_search {
        return;
    }
    if let Some(list) = state.settings.blocklists.get_mut("youtube")
        && list.premade
        && !list.sites.iter().any(|s| s.site == YOUTUBE_IN_SEARCH)
    {
        let on = list
            .sites
            .iter()
            .find(|s| s.site == "youtube.com" && !s.allowed)
            .is_some_and(|s| s.on);
        let at = list
            .sites
            .iter()
            .position(|s| s.allowed || s.site.starts_with("list:"))
            .unwrap_or(list.sites.len());
        list.sites.insert(at, youtube_in_search(on));
    }
    state.youtube_in_search = true;
}

/// Puts Firefox for Windows on the premade Other browsers list (2026-12-21),
/// on. Run once, on load: taking it off later stays off.
/// Fills `counted` (2026-12-21) from the log's payments, so a task paid
/// before it existed can't pay again when Curfew's end moves it to another
/// Day before the next poll. Runs on each load until something is counted.
fn upgrade_counted(state: &mut State) {
    if !state.counted.is_empty() {
        return;
    }
    state.counted = state
        .log
        .iter()
        .filter_map(|entry| match entry {
            Entry::Earned { at, task, .. } => Some((task.clone(), *at)),
            _ => None,
        })
        .collect();
}

fn upgrade_windows_firefox(state: &mut State) {
    if state.windows_firefox {
        return;
    }
    if let Some(list) = state.settings.blocklists.get_mut("browsers")
        && list.premade
        && !list.apps.iter().any(|a| a.package == "win:firefox.exe")
    {
        let at = list
            .apps
            .iter()
            .position(|a| a.package.starts_with("win:"))
            .unwrap_or(list.apps.len());
        list.apps.insert(at, windows_firefox());
    }
    state.windows_firefox = true;
}

/// Splits "Every game" (2026-12-07). It stood for Android's games and, on
/// Windows, programs in launchers' games folders; now "Every game on mobile"
/// is Android's alone and "Games in launchers" is Windows'. Each list with
/// the old entry gets the new one beside it, on or off as the old one was,
/// so nothing blocked before goes unblocked. Run once, on load.
fn upgrade_launcher_games(state: &mut State) {
    if state.launcher_games {
        return;
    }
    for list in state.settings.blocklists.values_mut() {
        let Some(i) = list.apps.iter().position(|a| a.package == MOBILE_GAMES) else {
            continue;
        };
        let old = &mut list.apps[i];
        if old.label == "Every game" {
            old.label = "Every game on mobile".into();
        }
        let (on, added) = (old.on, old.added);
        if !list.apps.iter().any(|a| a.package == LAUNCHER_GAMES) {
            list.apps.insert(i + 1, launcher_games(on, added));
        }
    }
    state.launcher_games = true;
}

/// Brings sources saved before source groups up to date: Todoist and
/// ClickUp, once two sources, become one Tasks group, and every source gets
/// a name and labels for its members.
fn upgrade_sources(sources: &mut BTreeMap<String, Source>) {
    let grouped = sources
        .values()
        .any(|s| s.kind == SourceKind::Tasks && !s.packages.is_empty());
    let services: Vec<(String, Source)> = ["todoist", "clickup"]
        .into_iter()
        .filter_map(|id| Some((id.to_string(), sources.remove(id)?)))
        .collect();
    if !grouped && !services.is_empty() {
        let on: Vec<&(String, Source)> = services.iter().filter(|(_, s)| s.on).collect();
        // Only the services that were earning join, unless none were.
        let members = if on.is_empty() {
            services.iter().collect()
        } else {
            on.clone()
        };
        sources.insert(
            "tasks".into(),
            Source {
                name: "Tasks".into(),
                kind: SourceKind::Tasks,
                on: !on.is_empty(),
                every: members.iter().map(|(_, s)| s.every).min().unwrap_or(1),
                packages: members.iter().map(|(id, _)| id.clone()).collect(),
                labels: BTreeMap::new(),
                max_heart_rate: None,
                workout_heart_rate: None,
                color: services.iter().find_map(|(_, s)| s.color.clone()),
            },
        );
    }
    for (id, source) in sources.iter_mut() {
        for package in &source.packages {
            if let (false, Some(label)) =
                (source.labels.contains_key(package), known_label(package))
            {
                source.labels.insert(package.clone(), label.into());
            }
        }
        if source.name.is_empty() && source.kind == SourceKind::Plans {
            source.name = PLANS_NAME.into();
        } else if source.name.is_empty() {
            source.name = match id.as_str() {
                "tasks" => "Tasks".into(),
                "workout" => "Workout".into(),
                "steps" => "Steps".into(),
                "obsidian" => "Obsidian".into(),
                "readwise" => "Readwise Reader".into(),
                "moonreader" => "Moon+ Reader".into(),
                "anki" => "Anki".into(),
                // An app added on its own before groups: name it after the app.
                other => source
                    .packages
                    .first()
                    .and_then(|p| source.labels.get(p).cloned())
                    .unwrap_or_else(|| other.trim_start_matches("app.").to_string()),
            };
        }
    }
}

pub const DEFAULT_DAILY_GOAL: u32 = 16;

/// The most Days `/history` answers: about three years, the same as the
/// history grid asks for (`historyDays` in packages/core/src/time.ts).
pub const HISTORY_DAYS_MAX: u32 = 1100;

/// What one task was worth before Tasks scored planned minutes (2026-12-05),
/// and the planned minutes a Voucher takes on a new Ledger: half an hour, as
/// for the Focus sources.
pub const TASK_MINUTES: u32 = 30;

/// Brings a Ledger saved while Tasks paid per task up to planned minutes:
/// "one Voucher per N tasks" becomes "per N × 30 minutes", for its sources,
/// any waiting rate change, and any part-way progress. Run once, on load.
fn upgrade_tasks_to_minutes(state: &mut State) {
    if state.task_minutes {
        return;
    }
    let tasks: Vec<String> = state
        .settings
        .sources
        .iter()
        .filter(|(_, s)| s.kind == SourceKind::Tasks)
        .map(|(id, _)| id.clone())
        .collect();
    let scale = |n: &mut u32| *n = n.saturating_mul(TASK_MINUTES);
    for id in &tasks {
        if let Some(source) = state.settings.sources.get_mut(id) {
            scale(&mut source.every);
        }
        for score in state.days.values_mut() {
            if let Some(progress) = score.progress.get_mut(id) {
                scale(progress);
            }
        }
    }
    for (change, _) in &mut state.pending {
        match change {
            Change::Source { id, every, .. } if tasks.contains(id) => scale(every),
            Change::AddSource { source, .. } if source.kind == SourceKind::Tasks => {
                scale(&mut source.every)
            }
            _ => {}
        }
    }
    state.task_minutes = true;
}

fn default_daily_goal() -> u32 {
    DEFAULT_DAILY_GOAL
}

fn default_sick_day_vouchers() -> u32 {
    SICK_DAY_VOUCHERS
}

fn earn_in_curfew_default() -> bool {
    true
}

/// One finished task reported by an Activity source. `task` is prefixed with
/// its source (`todoist:`, `clickup:`) so IDs from different sources never clash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Completion {
    pub task: String,
    /// The task's name, for the log.
    pub title: String,
    pub at: Timestamp,
    /// Minutes credited when first counted. A task with zero minutes still
    /// marks its time block done.
    pub minutes: u32,
}

/// A Completion since undone: its task was ticked off at `at`, then unticked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Undone {
    pub task: String,
    pub at: Timestamp,
}

/// What a Completion counted for, in the order they counted, so undoing one
/// can count its Day again without it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct TaskCredit {
    task: String,
    title: String,
    at: Timestamp,
    /// The Day it counted on.
    day: Date,
    source: String,
    /// Minutes it added toward the source's next Voucher.
    minutes: u32,
    /// The source's rate then, or 0 if it wasn't counted at all (the source
    /// was off, or Curfew didn't pay).
    every: u32,
    /// The source's progress just before it counted.
    before: u32,
}

/// Counts `credits` (one source's on one Day) from the first one's `before`,
/// setting each one's `before`: how many Vouchers each earned, and the
/// progress left.
fn recount(credits: &mut [&mut TaskCredit]) -> (Vec<u64>, u32) {
    let mut progress = credits.first().map_or(0, |c| c.before);
    let mut earned = Vec::new();
    for credit in credits {
        credit.before = progress;
        if credit.every == 0 {
            earned.push(0);
            continue;
        }
        let total = u64::from(progress) + u64::from(credit.minutes);
        let every = u64::from(credit.every);
        earned.push(total / every);
        progress = (total % every) as u32;
    }
    (earned, progress)
}

/// What happened to a batch of earned Vouchers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Credited {
    pub kept: u32,
    /// Lost because the Bank was full.
    pub forfeited: u32,
}

/// A successful Redemption: the signed Unlock to hand to Enforcers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Redeemed {
    pub wire: String,
    pub ends_at: Timestamp,
    /// When this run of stacked Vouchers began.
    #[serde(default)]
    pub started_at: Timestamp,
    /// How many Vouchers this run has torn. Stored as `tickets`, the old name.
    #[serde(default, rename = "tickets")]
    pub vouchers: u32,
    /// The reason its last tear kept from the one before (`carry_reason`),
    /// until an answer takes its place: "Why now?" asks "Still bored?"
    /// instead. Added 2026-12-26; none in an older state.json.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept_reason: Option<String>,
}

/// Why a Redemption was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Refusal {
    /// The Bank holds fewer Vouchers than asked for.
    EmptyBank,
    /// Asked to tear zero Vouchers.
    NoVouchers,
    /// It is Curfew, or the Unlock already runs up to Curfew's start.
    Curfew,
    /// Today is a sick Day, and its limit is already torn.
    SickDay,
}

/// A requested change to one setting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Change {
    UnlockMinutes(u32),
    BankLimit(u32),
    Curfew {
        start: Time,
        end: Time,
    },
    /// Always waits for the next Day: a Day's goal is fixed once it starts.
    DailyGoal(u32),
    /// The most Vouchers a sick Day tears, at least 1. Raising it waits for
    /// the next Day and never reaches back to an earlier one.
    SickDayVouchers(u32),
    /// Switches an existing source on or off and sets its Earning rate.
    Source {
        id: String,
        on: bool,
        every: u32,
    },
    /// A new source. Always a Loosening.
    AddSource {
        id: String,
        source: Source,
    },
    /// Cosmetic, so it applies at once.
    RenameSource {
        id: String,
        name: String,
    },
    /// Fewer ways to earn, so it applies at once.
    DeleteSource(String),
    // Blocklist changes. Each is a Tightening when everything blocked before
    // is still blocked after it, and a Loosening otherwise.
    NewBlocklist {
        id: String,
        list: Blocklist,
    },
    BlocklistOn {
        id: String,
        on: bool,
    },
    RenameBlocklist {
        id: String,
        name: String,
    },
    /// Adds an app to a blocklist, or switches an existing entry on or off.
    BlockApp {
        list: String,
        app: BlockedApp,
    },
    BlockSite {
        list: String,
        site: BlockedSite,
    },
    RemoveApp {
        list: String,
        package: String,
    },
    RemoveSite {
        list: String,
        site: String,
    },
    /// Puts a premade blocklist back to its shipped entries.
    ResetBlocklist(String),
    DeleteBlocklist(String),
    /// Replaces the apps a Focused time source measures. Adding an app is a
    /// Loosening (more ways to earn); only removing is a Tightening. A list
    /// that does both takes the removed ones out now and waits whole.
    SourceApps {
        id: String,
        packages: Vec<String>,
        /// Names for the members, as in `Source::labels`.
        #[serde(default)]
        labels: BTreeMap<String, String>,
    },
    /// Before 2026-12-23: the maximum heart rate Workout zone minutes were
    /// measured against. Still taken from Voucher 0.1.43 and older, as the
    /// `WorkoutHeartRate` it implies (see [`workout_rate_from_max`]), so it
    /// is never what waits.
    MaxHeartRate(u32),
    /// The heart rate a minute must average to count as a Workout zone
    /// minute. Lower makes zone minutes easier, so it is a Loosening.
    WorkoutHeartRate(u32),
    /// Whether work done during Curfew earns. Switching it on is a
    /// Loosening (more ways to earn); switching it off applies at once.
    EarnInCurfew(bool),
    /// Lets one device stop enforcing, so Voucher can be removed from it.
    /// Always a Loosening.
    ReleaseDevice(String),
    /// Withdraws a release. Always a Tightening.
    KeepDevice(String),
    /// The colour a source is drawn in ("#rrggbb"), or None for its default.
    /// Cosmetic, so it applies at once.
    SourceColor {
        id: String,
        color: Option<String>,
    },
    /// The colour a blocklist is drawn in ("#rrggbb"). Cosmetic, so it
    /// applies at once.
    BlocklistColor {
        id: String,
        color: String,
    },
}

/// One line of the log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Entry {
    /// A task earned a Voucher. `kept` is false when the Bank was full.
    Earned {
        at: Timestamp,
        task: String,
        #[serde(default)]
        title: String,
        kept: bool,
    },
    /// An Enforcer stopped checking in from `at` until `until`.
    Gap {
        at: Timestamp,
        device: String,
        until: Timestamp,
    },
    Redeemed {
        at: Timestamp,
        /// Stored as `tickets`, the old name.
        #[serde(rename = "tickets")]
        vouchers: u32,
        /// Minutes the Vouchers actually added; Curfew can cut the last one short.
        #[serde(default)]
        minutes: u32,
    },
}

impl Entry {
    pub fn at(&self) -> Timestamp {
        match self {
            Entry::Earned { at, .. } | Entry::Redeemed { at, .. } | Entry::Gap { at, .. } => *at,
        }
    }
}

/// A dated note on the timeline: one written by hand ("new term",
/// "new desk"), or one the Ledger wrote when a rule changed, so charts can
/// show what was different before and after.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Marker {
    pub at: Timestamp,
    pub text: String,
    /// Written by the Ledger for a rule change, not by hand.
    #[serde(default)]
    pub rule: bool,
}

/// The answer to "Did today go the way you wanted?", asked at Curfew.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Yes,
    Mostly,
    No,
}

/// The most Vouchers a sick Day lets anyone tear, until Rules says otherwise
/// (ADR 0025).
pub const SICK_DAY_VOUCHERS: u32 = 6;

/// A Day marked sick: the Streak steps over it, and it tears at most
/// [`Settings::sick_day_vouchers`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SickDay {
    pub marked_at: Timestamp,
    /// The Day it was marked in, which has to end before undoing it is
    /// allowed: nobody marks a Day, keeps the Streak, and then plays on. Kept
    /// as a Day, since Curfew's end can move and take the moment with it.
    pub marked_on: Date,
    /// When that Day ends, for showing. A Curfew end moved later puts it off;
    /// nothing brings it closer.
    pub undo_from: Timestamp,
}

/// Why a Day can't be marked sick, or a sick Day can't be undone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum SickRefusal {
    /// Only today and yesterday can be marked.
    OtherDay,
    /// More than a sick Day allows were torn that Day.
    TooManyTorn,
    /// Undone before the Day it was marked in was over.
    TooSoon,
}

/// Why an Unlock happened, tapped just after it (bored, tired, …).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reason {
    pub at: Timestamp,
    pub reason: String,
    /// Carried over from the tear before it, and not answered since
    /// (2026-12-26). False in an older state.json; an older Ledger reading a
    /// newer file ignores it and keeps the reason.
    #[serde(default)]
    pub carried: bool,
}

/// One Day's score and log.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DaySummary {
    pub day: Date,
    /// Vouchers earned this Day, forfeited ones included: the goal measures
    /// work done, not what fitted in the Bank.
    pub earned: u32,
    /// Vouchers torn this Day.
    pub redeemed: u32,
    pub unlocked_minutes: u32,
    pub goal: u32,
    pub goal_met: bool,
    /// The earning that met the goal, if the log still holds it.
    pub goal_met_at: Option<Timestamp>,
    /// Goal Days in a row ending this Day. For today, the Streak still stands
    /// on yesterday until today's goal is met, then includes today. A sick Day
    /// neither adds to it nor ends it, whatever it earned.
    pub streak: u32,
    /// Set if this is a sick Day. `goal_met` still says what was earned.
    pub sick: Option<SickDay>,
    /// The most Vouchers this Day can tear, or have torn, as a sick Day.
    pub sick_most: u32,
    /// Vouchers earned this Day per Activity source (`todoist`, `clickup`).
    pub by_source: BTreeMap<String, u32>,
    /// This Day's entries, newest first.
    pub log: Vec<Entry>,
    /// Each source's progress toward its next Voucher this Day.
    pub sources: Vec<SourceProgress>,
    /// Minutes in each Distraction app per clock hour (24 of them, midnight
    /// first), every device's added together: empty for Days older than the
    /// log keeps.
    pub usage: BTreeMap<String, Vec<u32>>,
    /// The blocklist each of those apps belongs to, where a device said.
    pub usage_lists: BTreeMap<String, String>,
    /// Markers that fall in this Day, oldest first.
    pub markers: Vec<Marker>,
    /// Minutes in each clock hour each device was silent (not enforcing).
    pub silent: BTreeMap<String, Vec<u32>>,
    /// The night that ended on this Day's morning (see `measures`).
    pub sleep: Option<Sleep>,
    /// The reporting device's calendar load; None if it sent none.
    pub calendar: Option<CalendarDay>,
    /// The answer to "How was your energy today?", 1 to 5. Deprecated: no
    /// longer asked, but answers already kept are still sent.
    pub energy: Option<u8>,
    /// Time blocks planned in a task manager that start in this Day, oldest
    /// first, with how their minutes went (see `planned`).
    pub planned: Vec<Planned>,
    /// The answer to the Curfew question. In `/status`, it tells each phone
    /// to clear its notification asking it, wherever the answer was given.
    pub verdict: Option<Verdict>,
}

/// One source's standing for a Day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SourceProgress {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    pub kind: SourceKind,
    pub on: bool,
    pub every: u32,
    /// Tasks or minutes counted toward the next Voucher.
    pub progress: u32,
    /// Vouchers this source earned this Day.
    pub earned: u32,
}

/// One Day in the history, for Trends.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DayTotal {
    pub day: Date,
    pub earned: u32,
    pub redeemed: u32,
    pub goal_met: bool,
    /// A sick Day: left out of the Streak and of every goal statistic.
    pub sick: bool,
    /// Vouchers earned per source, from the log: empty for Days older than
    /// the log keeps (their totals above still stand).
    pub by_source: BTreeMap<String, u32>,
    pub unlocked_minutes: u32,
    /// Minutes in each Distraction app, every device's added together:
    /// empty for Days older than the log keeps.
    pub used: BTreeMap<String, u32>,
    /// The blocklist each of those apps belongs to, where a device said.
    pub used_lists: BTreeMap<String, String>,
    /// The Day's Daily goal.
    pub goal: u32,
    /// Vouchers earned in each clock hour (24, midnight first), from the log:
    /// all zero for a Day that earned none, empty for one with no record
    /// (older than the log keeps, or before its first Voucher).
    pub hours: Vec<u32>,
    /// The Day's first tear, if the log still holds it.
    pub first_tear: Option<Timestamp>,
    /// How many times Vouchers were torn this Day (each tear is one Unlock,
    /// or one extension of it, however many Vouchers it spent), from the log.
    #[serde(default)]
    pub tears: u32,
    /// Vouchers earned per clock hour for each source, from the log.
    pub source_hours: BTreeMap<String, Vec<u32>>,
    /// Every unbroken stretch in a focus app, in minutes, all devices together.
    pub stretches: Vec<u32>,
    /// The stretches whose Enforcer said when each started and in which
    /// source, oldest first. Older Enforcers send lengths only, so these can
    /// be fewer than `stretches`; empty past the log.
    pub timed_stretches: Vec<Stretch>,
    /// Unlocks that ran this Day, [from, to], oldest first, from the log (an
    /// Unlock stacked onto a running one continues it): empty past the log.
    pub unlocks: Vec<(Timestamp, Timestamp)>,
    /// When Distraction apps and sites were in use, [from, to], every
    /// device's merged, oldest first. None unless every device that reported
    /// Distraction minutes for the Day also sent its spans (older Enforcers
    /// send minutes per hour only), and past the log.
    pub distraction_spans: Option<Vec<(Timestamp, Timestamp)>>,
    /// Opens of a blocked app, all devices together.
    pub opens: u32,
    /// Of those, the ones that ended without an Unlock.
    pub walked: u32,
    /// Whether any device reported Distraction minutes for this Day: without
    /// a report, zero minutes means "not measured", not "none".
    pub reported: bool,
    /// Minutes in each clock hour each device was silent (not enforcing).
    pub silent: BTreeMap<String, Vec<u32>>,
    /// The Day's answer to "Did today go the way you wanted?".
    pub verdict: Option<Verdict>,
    /// Why each Unlock happened, where one was given: (clock hour, reason).
    pub reasons: Vec<(u32, String)>,
    /// The night that ended on this Day's morning (see `measures`).
    pub sleep: Option<Sleep>,
    /// The reporting device's calendar load; None if it sent none.
    pub calendar: Option<CalendarDay>,
    /// The answer to "How was your energy today?", 1 to 5. Deprecated: no
    /// longer asked, but answers already kept are still sent.
    pub energy: Option<u8>,
    /// Time blocks planned in a task manager that start in this Day, oldest
    /// first, with how their minutes went (see `planned`): empty past the log.
    pub planned: Vec<Planned>,
}

/// One unbroken stretch in a focus source, as an Enforcer measured it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stretch {
    pub start: Timestamp,
    pub minutes: u32,
    /// The focus source's id, such as `obsidian`.
    pub source: String,
}

/// What one Day earned, and the goal it had.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct DayScore {
    earned: u32,
    goal: u32,
    #[serde(default)]
    redeemed: u32,
    #[serde(default)]
    unlocked_minutes: u32,
    /// Tasks or minutes counted toward each source's next Voucher.
    #[serde(default)]
    progress: BTreeMap<String, u32>,
    /// The last running total of minutes the phone reported, per source.
    #[serde(default)]
    reported: BTreeMap<String, u32>,
    /// Distraction minutes per clock hour, by device, then by app. Each
    /// device's latest report replaces its last one.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    usage: BTreeMap<String, BTreeMap<String, Vec<u32>>>,
    /// Which blocklist each of those apps belongs to, as the device that
    /// measured it saw it (by package, or Android's game category).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    usage_lists: BTreeMap<String, String>,
    /// Unbroken stretches in focus apps, by device: their lengths in minutes.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    stretches: BTreeMap<String, Vec<u32>>,
    /// The same stretches with their starts and sources, by device, from
    /// Enforcers that send them.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    timed_stretches: BTreeMap<String, Vec<Stretch>>,
    /// When Distraction apps and sites were in use, [from, to], by device,
    /// merged, from Enforcers that send them.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    distraction_spans: BTreeMap<String, Vec<(Timestamp, Timestamp)>>,
    /// Blocked opens and how many ended without an Unlock, by device.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    blocked: BTreeMap<String, (u32, u32)>,
    /// Minutes per clock hour each device was silent, from its Gaps.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    silent: BTreeMap<String, Vec<u32>>,
}

impl DayScore {
    fn new(goal: u32) -> Self {
        DayScore { goal, ..DayScore::default() }
    }
}

/// When a requested change takes effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Effect {
    /// A Tightening: applied immediately.
    Now,
    /// A Loosening: held until this Morning boundary.
    At(Timestamp),
}

pub struct Ledger {
    /// Never saved with the state: it lives in its own locked-down file.
    key: SigningKey,
    state: State,
    /// Domains of each maintained list (`list:invidious`) as last fetched,
    /// so a Loosening can be told from a Tightening. Never saved here.
    lists: BTreeMap<String, Vec<String>>,
}

/// Everything the Ledger remembers, saved to disk after every change.
///
/// Each field added later has a serde default, so an older state.json still
/// loads. Unknown fields are ignored, so an older Ledger can read a newer
/// file, and fields since dropped (`activity`, `external_goals`) go at the
/// next save.
#[derive(Serialize, Deserialize)]
struct State {
    settings: Settings,
    /// When this Ledger was first started. Work done before then never
    /// earns, so a new Ledger starts with an empty Bank instead of back-paying
    /// the last few days.
    #[serde(default)]
    started_at: Timestamp,
    bank: u32,
    /// The most recent Unlock, kept so Enforcers can fetch it.
    unlock: Option<Redeemed>,
    /// Loosenings waiting for their Morning boundary, oldest first.
    pending: Vec<(Change, Timestamp)>,
    /// Which tasks have already earned on which Day. In order, so the same
    /// state saves as the same text after a restart.
    earned: BTreeSet<(String, Date)>,
    /// Each Completion already counted, by task and time: moving Curfew's
    /// end moves a Completion to another Day, where `earned` alone would
    /// pay it again.
    #[serde(default)]
    counted: BTreeSet<(String, Timestamp)>,
    // Added 2026-12-27, empty when an older state.json loads; an older
    // Ledger reading a newer file ignores them.
    /// What each recent Completion counted for, kept as long as `counted`.
    /// One counted before this existed has none, and stays counted if undone.
    #[serde(default)]
    task_credits: Vec<TaskCredit>,
    /// Vouchers from undone tasks that were torn before the undoing: the next
    /// ones earned pay these back before any reach the Bank.
    #[serde(default)]
    owed: u32,
    /// The last few Redemptions, by the id the device sent, so a device
    /// that never got the reply can ask again without spending twice.
    #[serde(default)]
    redeemed: Vec<(String, Redeemed)>,
    /// Every Day that earned anything, for the goal, the Streak, and Trends.
    #[serde(default)]
    days: BTreeMap<Date, DayScore>,
    /// The last month of entries, oldest first.
    #[serde(default)]
    log: Vec<Entry>,
    /// Until first-run setup finishes, changes apply at once, Loosenings
    /// included. Ledgers saved before setup existed count as set up.
    #[serde(default = "set_up_already")]
    setup_complete: bool,
    /// When each Enforcer last checked in.
    #[serde(default)]
    last_seen: BTreeMap<String, Timestamp>,
    /// Until then, every change applies at once, Loosenings included: the
    /// first two days after setup, while the rules are still being tuned.
    #[serde(default)]
    grace_until: Option<Timestamp>,
    /// Every Marker, oldest first. Kept for good, like the Day scores.
    #[serde(default)]
    markers: Vec<Marker>,
    /// Each Day's answer to the Curfew question.
    #[serde(default)]
    verdicts: BTreeMap<Date, Verdict>,
    /// Every sick Day, kept for good like the Day scores (2026-12-28). Empty
    /// when an older state.json loads; an older Ledger reading a newer file
    /// ignores it, and its Streak ends on those Days again.
    #[serde(default)]
    sick_days: BTreeMap<Date, SickDay>,
    /// Days that began before the sick Day limit was raised, and the limit
    /// each keeps: otherwise a Day with too many torn could be marked sick
    /// the morning after, by raising the limit that evening. By Day, not by
    /// moment, since Curfew's end can move a Day's start.
    #[serde(default)]
    sick_limits: BTreeMap<Date, u32>,
    /// The latest Day seen to begin. Curfew's end moved later can make it the
    /// Day before again, but it has still begun.
    #[serde(default)]
    last_begun: Option<Date>,
    /// Why Unlocks happened, oldest first.
    #[serde(default)]
    reasons: Vec<Reason>,
    /// Each Day's answer to "How was your energy today?", 1 to 5.
    /// Deprecated 2026-10-11: no longer asked, but kept so older states
    /// load and older apps' answers still land.
    #[serde(default)]
    energy: BTreeMap<Date, u8>,
    /// Health Connect sleep sessions, by the device that read them, oldest first.
    #[serde(default)]
    sleep: BTreeMap<String, Vec<SleepSession>>,
    /// Which calendars count, and the device that reports them.
    #[serde(default)]
    calendars: CalendarChoice,
    /// Each Day's calendar load from the reporting device.
    #[serde(default)]
    calendar: BTreeMap<Date, CalendarDay>,
    /// Time blocks from task managers, by the Day they start in, as they
    /// were planned (see `planned`). Kept as long as the log.
    #[serde(default)]
    planned: BTreeMap<Date, Vec<PlannedBlock>>,
    /// Findings dismissed from the Insights card, by finding id.
    #[serde(default)]
    dismissed: BTreeMap<String, Dismissal>,
    /// Every Experiment, oldest first. Kept for good, like Markers.
    #[serde(default)]
    experiments: Vec<Experiment>,
    /// Every goal but the Daily goal (see `goals`), oldest first.
    #[serde(default)]
    goals: Vec<Goal>,
    /// The last goal id given out, so none is ever reused.
    #[serde(default)]
    goal_ids: u32,
    /// Whether the Tasks rate is in planned minutes (since 2026-12-05) rather
    /// than tasks. False in an older state.json, which `load` converts once.
    /// An older Ledger reading a newer file ignores it and reads the minutes
    /// as tasks, which only makes Tasks slower to pay.
    #[serde(default)]
    task_minutes: bool,
    /// Whether "Every game" has been split into its Android and Windows
    /// entries (2026-12-07). False in an older state.json, which `load`
    /// upgrades once.
    #[serde(default)]
    launcher_games: bool,
    /// Whether Firefox for Windows is on the Other browsers list
    /// (2026-12-21). False in an older state.json, which `load` upgrades once.
    #[serde(default)]
    windows_firefox: bool,
    /// Whether YouTube in search results is on the YouTube list
    /// (2026-12-23). False in an older state.json, which `load` upgrades once.
    #[serde(default)]
    youtube_in_search: bool,
    /// Whether this Ledger has been given its Plans source (2026-12-22).
    /// False in an older state.json, which `load` upgrades once, so a Plans
    /// source deleted later never comes back.
    #[serde(default)]
    plans: bool,
    /// Whether a Plans source still named "Plans" has been renamed to
    /// [`PLANS_NAME`] (2026-12-23). False in an older state.json, which
    /// `load` upgrades once, so "Plans" chosen again later stays.
    #[serde(default)]
    showing_up: bool,
    /// Plans already paid, by the id their device gave them, with the Day
    /// each counted on (ADR 0024). Each id pays once, ever, whichever device
    /// sends it and however the Days' edges move. Kept a week: only today's
    /// and yesterday's plans pay, so an older one sent again is refused anyway.
    #[serde(default)]
    plans_paid: BTreeMap<String, Date>,
    /// The minutes each plan in `plans_paid` paid for, so an earlier check-in
    /// from a second device adds only what the first one missed. An id paid
    /// before 2026-12-25, or first reported in an unpaid Curfew, has none
    /// here, and is never added to.
    #[serde(default)]
    plans_minutes: BTreeMap<String, u32>,
}

impl State {
    /// `day`'s score, started with the current Daily goal if it has none.
    fn score_of(&mut self, day: Date) -> &mut DayScore {
        let goal = self.settings.daily_goal;
        self.days.entry(day).or_insert_with(|| DayScore::new(goal))
    }
}

fn set_up_already() -> bool {
    true
}

impl Ledger {
    pub fn new(mut settings: Settings, key: SigningKey, started_at: Timestamp) -> Self {
        upgrade_sources(&mut settings.sources);
        upgrade_colors(&mut settings);
        Ledger {
            key,
            state: State {
                settings,
                started_at,
                bank: 0,
                unlock: None,
                pending: Vec::new(),
                earned: BTreeSet::new(),
                counted: BTreeSet::new(),
                task_credits: Vec::new(),
                owed: 0,
                redeemed: Vec::new(),
                days: BTreeMap::new(),
                log: Vec::new(),
                setup_complete: false,
                last_seen: BTreeMap::new(),
                grace_until: None,
                markers: Vec::new(),
                verdicts: BTreeMap::new(),
                sick_days: BTreeMap::new(),
                sick_limits: BTreeMap::new(),
                last_begun: None,
                reasons: Vec::new(),
                energy: BTreeMap::new(),
                sleep: BTreeMap::new(),
                calendars: CalendarChoice::default(),
                calendar: BTreeMap::new(),
                planned: BTreeMap::new(),
                dismissed: BTreeMap::new(),
                experiments: Vec::new(),
                goals: Vec::new(),
                goal_ids: 0,
                task_minutes: true,
                launcher_games: true,
                windows_firefox: true,
                youtube_in_search: true,
                plans: true,
                showing_up: true,
                plans_paid: BTreeMap::new(),
                plans_minutes: BTreeMap::new(),
            },
            lists: BTreeMap::new(),
        }
    }

    /// Takes the maintained lists' domains as last fetched, so allowing a
    /// site outside every list is known not to open anything.
    pub fn set_lists(&mut self, lists: BTreeMap<String, Vec<String>>) {
        self.lists = lists;
    }

    /// The Ledger's state as JSON, for saving to disk.
    pub fn save(&self) -> String {
        serde_json::to_string_pretty(&self.state).expect("the state always serializes")
    }

    /// Names the Ledger as it is now: another name means something changed.
    /// An Enforcer checking in doesn't count, as every one does every minute
    /// or two.
    pub fn revision(&self) -> String {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut state = serde_json::to_value(&self.state).expect("the state always serializes");
        if let Some(state) = state.as_object_mut() {
            state.remove("last_seen");
        }
        let mut hash = DefaultHasher::new();
        state.to_string().hash(&mut hash);
        format!("{:016x}", hash.finish())
    }

    /// Rebuilds a Ledger from saved JSON and its signing key.
    pub fn load(saved: &str, key: SigningKey) -> Result<Self, serde_json::Error> {
        let mut state: State = serde_json::from_str(saved)?;
        upgrade_sources(&mut state.settings.sources);
        upgrade_colors(&mut state.settings);
        // Waiting changes to Todoist or ClickUp now belong to the Tasks group.
        for (change, _) in &mut state.pending {
            if let Change::Source { id, .. } | Change::SourceColor { id, .. } = change {
                if id == "todoist" || id == "clickup" {
                    *id = "tasks".into();
                }
            }
        }
        upgrade_tasks_to_minutes(&mut state);
        upgrade_launcher_games(&mut state);
        upgrade_windows_firefox(&mut state);
        upgrade_youtube_in_search(&mut state);
        upgrade_plans(&mut state);
        upgrade_showing_up(&mut state);
        upgrade_counted(&mut state);
        state.settings.sources.values_mut().for_each(upgrade_workout_heart_rate);
        // A lower maximum still waiting becomes the Workout heart rate it implies.
        for (change, _) in &mut state.pending {
            if let Change::MaxHeartRate(bpm) = *change {
                *change = Change::WorkoutHeartRate(workout_rate_from_max(bpm));
            }
        }
        Ok(Ledger {
            key,
            state,
            lists: BTreeMap::new(),
        })
    }

    /// The public half of the signing key, base64url, for Enforcers to check Unlocks with.
    pub fn public_key(&self) -> String {
        use base64::Engine;
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(self.key.verifying_key().to_bytes())
    }

    /// Vouchers currently held.
    pub fn bank(&self) -> u32 {
        self.state.bank
    }

    /// The Workout heart rate in force: the Workout source's, or the default.
    fn workout_heart_rate(&self) -> u32 {
        self.state
            .settings
            .sources
            .get("workout")
            .and_then(|s| s.workout_heart_rate)
            .unwrap_or(DEFAULT_WORKOUT_HEART_RATE)
    }

    /// The settings in force right now.
    pub fn settings(&mut self, now: Timestamp) -> &Settings {
        self.settle(now);
        &self.state.settings
    }

    /// Loosenings still waiting for their Morning boundary.
    pub fn pending(&mut self, now: Timestamp) -> &[(Change, Timestamp)] {
        self.settle(now);
        &self.state.pending
    }

    /// The Unlock that is running right now, if any.
    pub fn current_unlock(&self, now: Timestamp) -> Option<&Redeemed> {
        self.state
            .unlock
            .as_ref()
            .filter(|unlock| now < unlock.ends_at)
    }

    /// Adds earned Vouchers to the Bank, forfeiting any past the Bank limit.
    /// Ones owed for undone tasks are paid back first, and count as kept.
    pub fn credit(&mut self, vouchers: u32, now: Timestamp) -> Credited {
        self.settle(now);
        let repaid = vouchers.min(self.state.owed);
        self.state.owed -= repaid;
        let vouchers = vouchers - repaid;
        let room = self
            .state
            .settings
            .bank_limit
            .saturating_sub(self.state.bank);
        let kept = vouchers.min(room);
        self.state.bank += kept;
        Credited {
            kept: repaid + kept,
            forfeited: vouchers - kept,
        }
    }

    /// Whether `record` could still pay for a task done at `at`: it falls in
    /// the earning window, belongs to a switched-on source, and hasn't
    /// counted on its Day yet. Lets a poll look up the planned minutes of
    /// those completions only, each once. `undone` are the ones about to be
    /// taken back (see `undo`), which free their task to count again.
    pub fn would_earn(
        &self,
        task: &str,
        at: Timestamp,
        undone: &[Undone],
        now: Timestamp,
    ) -> bool {
        let settings = &self.state.settings;
        let day = day_of(settings, at);
        let oldest = days_before(day_of(settings, now), EARNING_WINDOW_DAYS);
        let on = group_of(settings, task)
            .and_then(|id| settings.sources.get(id))
            .is_some_and(|s| s.on);
        let freed = || {
            self.state.task_credits.iter().any(|c| {
                c.task == task && c.day == day && undone.iter().any(|u| u.task == task && u.at == c.at)
            })
        };
        on && day >= oldest
            && at >= self.state.started_at
            && (!self.state.earned.contains(&(task.to_string(), day)) || freed())
            && !self.state.counted.contains(&(task.to_string(), at))
            && !self.curfew_unpaid(at)
    }

    /// Takes back what undone Completions counted for: their minutes, the
    /// Vouchers those earned (out of the Bank, the Day's score, and the log),
    /// and their time blocks' done marks. A Voucher already torn is owed
    /// instead. Each is taken back once, so seeing the same undoing again
    /// changes nothing. Its task is then free to count again that Day.
    pub fn undo(&mut self, undone: &[Undone], now: Timestamp) {
        self.settle(now);
        for u in undone {
            let found = self
                .state
                .task_credits
                .iter()
                .position(|c| c.task == u.task && c.at == u.at);
            // None if never counted here, taken back already, or too old.
            self.unmark_done(&u.task, u.at);
            if let Some(found) = found {
                self.uncount(found, now);
            }
        }
    }

    /// Takes back one of `task_credits`, by counting its source's Day again
    /// without it. Subtracting its minutes instead would go wrong once the
    /// rate had changed during the Day.
    fn uncount(&mut self, index: usize, now: Timestamp) {
        let credits = &mut self.state.task_credits;
        let (day, source) = (credits[index].day, credits[index].source.clone());
        let same = |c: &&mut TaskCredit| c.day == day && c.source == source;
        let (mut was, _) = recount(&mut credits.iter_mut().filter(same).collect::<Vec<_>>());
        let gone = credits[..index]
            .iter()
            .filter(|c| c.day == day && c.source == source)
            .count();
        let start = credits[index].before;
        let undone = credits.remove(index);
        let mut left: Vec<&mut TaskCredit> = credits.iter_mut().filter(same).collect();
        if gone == 0 && let Some(first) = left.first_mut() {
            first.before = start;
        }
        let (now_earned, progress) = recount(&mut left);
        // With none left, the Day is back where it was before this one.
        let progress = if left.is_empty() { start } else { progress };

        // Vouchers earned at tasks that no longer earn them come out of the
        // log. Those another task now earns instead go back in under its name.
        let mut freed = Vec::new();
        let log = &mut self.state.log;
        let mut free = |credit: &TaskCredit, count: u64| {
            for _ in 0..count {
                // One the full Bank lost goes before one that is in it.
                let find = |lost: bool| {
                    log.iter().rposition(|e| {
                        matches!(e, Entry::Earned { at, task, kept, .. }
                            if *task == credit.task && *at == credit.at && *kept != lost)
                    })
                };
                let entry = find(true).or_else(|| find(false));
                if let Some(entry) = entry {
                    freed.push(log.remove(entry));
                }
            }
        };
        free(&undone, was.remove(gone));
        for ((credit, was), now) in left.iter().zip(&was).zip(&now_earned) {
            free(credit, was.saturating_sub(*now));
        }
        // Ones the full Bank lost go last here, so they are the first to go.
        freed.sort_by_key(|e| matches!(e, Entry::Earned { kept: false, .. }));
        let mut freed = VecDeque::from(freed);
        let mut moved = Vec::new();
        for ((credit, was), now) in left.iter().zip(&was).zip(&now_earned) {
            for _ in 0..now.saturating_sub(*was) {
                moved.push((credit.at, credit.task.clone(), credit.title.clone()));
            }
        }
        self.state.earned.remove(&(undone.task, day));
        for (at, task, title) in moved {
            let kept = match freed.pop_front() {
                Some(Entry::Earned { kept: true, .. }) => true,
                // The full Bank lost it then, but may have room for it now.
                Some(_) => self.credit(1, now).kept == 1,
                // After the rate got easier, minutes carried further can earn
                // more than they did, so there can be more than were freed.
                None => {
                    if let Some(score) = self.state.days.get_mut(&day) {
                        score.earned += 1;
                    }
                    self.credit(1, now).kept == 1
                }
            };
            let log = &mut self.state.log;
            let after = log.iter().rposition(|e| e.at() <= at).map_or(0, |i| i + 1);
            log.insert(after, Entry::Earned { at, task, title, kept });
        }
        if let Some(score) = self.state.days.get_mut(&day) {
            score.earned = score.earned.saturating_sub(freed.len() as u32);
            score.progress.insert(source, progress);
        }
        for entry in freed {
            // One the full Bank lost was never in it.
            let Entry::Earned { at, kept: true, .. } = entry else {
                continue;
            };
            // It may have filled the Bank for a later one, which now takes its
            // place. Not past a tear, which would have made room anyway.
            let next = self.state.log.iter_mut().find(|e| {
                e.at() >= at && matches!(e, Entry::Earned { kept: false, .. } | Entry::Redeemed { .. })
            });
            if let Some(Entry::Earned { kept, .. }) = next {
                *kept = true;
                continue;
            }
            if self.state.bank > 0 {
                self.state.bank -= 1;
            } else {
                self.state.owed += 1;
            }
        }
    }

    /// Counts finished tasks' minutes toward their sources, but each
    /// task counts at most once per Day. Re-polling, or doing a task twice,
    /// counts nothing extra; a recurring habit done again
    /// tomorrow counts again. A source pays one Voucher per `every` task
    /// minutes, carrying the rest toward the next; a task with zero minutes
    /// earns nothing. A switched off source counts nothing, and its tasks
    /// never count later.
    ///
    /// Only today and the two Days before count. Older Completions are
    /// ignored and forgotten, which keeps the memory of what has counted from
    /// growing forever without ever letting an old Completion count twice.
    pub fn record(&mut self, completions: &[Completion], now: Timestamp) -> Credited {
        self.settle(now);
        let today = day_of(&self.state.settings, now);
        let oldest = days_before(today, EARNING_WINDOW_DAYS);
        self.state.earned.retain(|(_, day)| *day >= oldest);
        // A Day back further, since Curfew's end can move a Completion back one.
        let settings = &self.state.settings;
        let kept_from = days_before(oldest, 1);
        self.state
            .counted
            .retain(|(_, at)| day_of(settings, *at) >= kept_from);
        self.state.task_credits.retain(|c| c.day >= kept_from);
        let mut credited = Credited {
            kept: 0,
            forfeited: 0,
        };
        for completion in completions {
            let day = day_of(&self.state.settings, completion.at);
            let counts = day >= oldest && completion.at >= self.state.started_at;
            // A service in no Tasks group earns nothing, and stays free to
            // earn if it joins one within the earning window.
            let Some(source) = group_of(&self.state.settings, &completion.task).map(String::from)
            else {
                continue;
            };
            if !counts {
                continue;
            }
            // Remembered even when its Day has already earned, so one paid
            // before `counted` existed can't pay again on another Day.
            let new = self
                .state
                .counted
                .insert((completion.task.clone(), completion.at));
            if !new || !self.state.earned.insert((completion.task.clone(), day)) {
                continue;
            }
            // Done during Curfew with earning off there: it is marked as
            // counted, so it never pays later either.
            let unpaid = self.curfew_unpaid(completion.at);
            let config = self.state.settings.sources.get(&source);
            let score = self.state.days.get(&day);
            let before = score.and_then(|s| s.progress.get(&source)).copied();
            let every = config.filter(|s| s.on && !unpaid).map_or(0, |s| s.every.max(1));
            self.state.task_credits.push(TaskCredit {
                task: completion.task.clone(),
                title: completion.title.clone(),
                at: completion.at,
                day,
                source: source.clone(),
                minutes: completion.minutes,
                every,
                before: before.unwrap_or(0),
            });
            if unpaid {
                continue;
            }
            let paid = self.count(&source, day, completion.minutes, completion.at, now, |_| {
                (completion.task.clone(), completion.title.clone())
            });
            credited.kept += paid.kept;
            credited.forfeited += paid.forfeited;
        }
        self.mark_done(completions);
        self.forget_old_entries(today);
        credited
    }

    /// Takes the phone's running total of minutes for a Workout or Focus
    /// source on `day`, and pays one Voucher per `every` new minutes. Sending
    /// the same total again pays nothing. Only today and yesterday (for a
    /// report sent just after the Day turned) are accepted. `title` names
    /// the session for the log, such as a workout's name.
    ///
    /// Each device keeps its own running total, so a phone and a laptop both
    /// measuring Obsidian add up rather than overwrite each other.
    pub fn report_from(
        &mut self,
        device: &str,
        source: &str,
        day: Date,
        minutes: u32,
        title: Option<&str>,
        now: Timestamp,
    ) -> Credited {
        // Plans come one at a time through `report_plan`, never as a total.
        // Settled first, so a Plans source that starts now is seen as one.
        self.settle(now);
        if self.state.settings.sources.get(source).is_some_and(|s| s.kind == SourceKind::Plans) {
            return Credited { kept: 0, forfeited: 0 };
        }
        self.report_total(device, source, day, minutes, title, now)
    }

    /// One kept plan (ADR 0024): `id` is the device's name for it, the same
    /// on every device that has the event; it ran from `begin` to `end`.
    /// It pays from `checked_in` to its end, so arriving late costs the part
    /// missed; checked in by `begin`, or with no time given (a device older
    /// than 2026-12-25), it pays in full. It counts on the Day it began, by
    /// the Ledger's own rules, and each id's minutes pay once, ever, so
    /// neither a second device nor a moved Curfew end can pay it twice or
    /// swallow it; an earlier check-in from a second device adds the minutes
    /// the first one missed. Only a plan that has ended, began today or
    /// yesterday, and lasted at most a day counts.
    pub fn report_plan(
        &mut self,
        source: &str,
        id: &str,
        begin: Timestamp,
        end: Timestamp,
        checked_in: Option<Timestamp>,
        now: Timestamp,
    ) -> Credited {
        self.settle(now);
        let nothing = Credited { kept: 0, forfeited: 0 };
        let is_plans = self.state.settings.sources.get(source).is_some_and(|s| s.kind == SourceKind::Plans);
        let length = end.as_second() - begin.as_second();
        if !is_plans || id.is_empty() || length <= 0 || length > 24 * 3600 || end > now {
            return nothing;
        }
        // By id alone: a plan paid once never pays again, even under a Plans source made later.
        let key = id.to_string();
        let from = checked_in.unwrap_or(begin).max(begin);
        let minutes = ((end.as_second() - from.as_second()).max(0) / 60) as u32;
        let first = self.state.plans_paid.get(&key).copied();
        let paid = match first {
            Some(_) => self.state.plans_minutes.get(&key).copied().unwrap_or(u32::MAX),
            None => 0,
        };
        if minutes <= paid {
            return nothing;
        }
        let today = day_of(&self.state.settings, now);
        // A plan already paid stays on the Day it was paid on.
        let day = first.unwrap_or_else(|| day_of(&self.state.settings, begin));
        if day != today && Some(day) != today.yesterday().ok() {
            return nothing;
        }
        self.state.plans_paid.insert(key.clone(), day);
        // Reported in an unpaid Curfew, it pays nothing and is never added to.
        if self.curfew_unpaid(now) {
            self.state.plans_minutes.remove(&key);
        } else {
            self.state.plans_minutes.insert(key, minutes);
        }
        let oldest = days_before(today, 7);
        self.state.plans_paid.retain(|_, d| *d >= oldest);
        let kept = &self.state.plans_paid;
        self.state.plans_minutes.retain(|id, _| kept.contains_key(id));
        let before = self.state.days.get(&day).and_then(|s| s.reported.get(source)).copied().unwrap_or(0);
        self.report_total("", source, day, before + (minutes - paid), None, now)
    }

    /// A running total of minutes for `source` on `day`, from `device`:
    /// pays what it adds to the last one.
    fn report_total(
        &mut self,
        device: &str,
        source: &str,
        day: Date,
        minutes: u32,
        title: Option<&str>,
        now: Timestamp,
    ) -> Credited {
        self.settle(now);
        let nothing = Credited {
            kept: 0,
            forfeited: 0,
        };
        let today = day_of(&self.state.settings, now);
        let fresh_day = day == today || Some(day) == today.yesterday().ok();
        let Some(kind) = self.state.settings.sources.get(source).map(|s| s.kind) else {
            return nothing;
        };
        if !fresh_day || kind == SourceKind::Tasks {
            return nothing;
        }
        let score = self.state.score_of(day);
        let key = if device.is_empty() {
            source.to_string()
        } else {
            format!("{source}@{device}")
        };
        // Health Connect's data belongs to the account, not the device: a
        // phone and a tablet both reading one watch report the same minutes
        // and steps, so for those only the highest total pays. Focus devices
        // each measure their own screen, so theirs add up.
        let shared = matches!(kind, SourceKind::Workout | SourceKind::Steps);
        let others = format!("{source}@");
        let before = if shared {
            score
                .reported
                .iter()
                .filter(|(k, _)| *k == source || k.starts_with(&others))
                .map(|(_, &n)| n)
                .max()
                .unwrap_or(0)
        } else {
            score.reported.get(&key).copied().unwrap_or(0)
        };
        let own = score.reported.get(&key).copied().unwrap_or(0);
        score.reported.insert(key, own.max(minutes));
        if minutes <= before {
            return nothing;
        }
        // Minutes reported during Curfew with earning off there are taken
        // into the running total above, so they never pay later either.
        if self.curfew_unpaid(now) {
            self.forget_old_entries(today);
            return nothing;
        }
        // Yesterday's minutes, sent just after the Day turned, are logged on
        // yesterday, so its log and totals agree.
        let logged_at = if day == today {
            now
        } else {
            day_end(&self.state.settings, day).min(now)
        };
        let paid = self.count(source, day, minutes - before, logged_at, now, |n| {
            let label = match (title, kind) {
                (Some(title), _) => title.to_string(),
                (None, SourceKind::Workout) => format!("{n} zone min"),
                (None, SourceKind::Steps) => format!("{n} steps"),
                (None, SourceKind::Plans) => format!("{n} min of showing up"),
                (None, _) => format!("{n} min focused"),
            };
            (format!("{source}:{day}#{}", now.as_second()), label)
        });
        self.forget_old_entries(today);
        paid
    }

    /// One device's Distraction minutes for `day`: per app, the minutes in
    /// each clock hour (24, midnight first). It replaces that device's last
    /// report for the Day. Only today and yesterday are accepted, and no hour
    /// can hold more than 60 minutes. `lists` says which blocklist (by id)
    /// each app is on, so Trends can count Distraction time by blocklist.
    /// False if refused.
    pub fn report_usage(
        &mut self,
        device: &str,
        day: Date,
        apps: BTreeMap<String, Vec<u32>>,
        lists: BTreeMap<String, String>,
        now: Timestamp,
    ) -> bool {
        self.settle(now);
        let today = day_of(&self.state.settings, now);
        let fresh_day = day == today || Some(day) == today.yesterday().ok();
        let sane = apps
            .values()
            .all(|hours| hours.len() <= 24 && hours.iter().all(|&m| m <= 60));
        if !fresh_day || !sane {
            return false;
        }
        let apps = apps
            .into_iter()
            .filter(|(_, hours)| hours.iter().any(|&m| m > 0))
            .map(|(app, mut hours)| {
                hours.resize(24, 0);
                (app, hours)
            })
            .collect();
        let score = self.state.score_of(day);
        score.usage.insert(device.to_string(), apps);
        score.usage_lists.extend(lists);
        self.forget_old_entries(today);
        true
    }

    /// One device's blocked opens for `day` (today or yesterday), and how many
    /// ended without an Unlock, replacing its last report. False if refused.
    pub fn report_opens(
        &mut self,
        device: &str,
        day: Date,
        opens: (u32, u32),
        now: Timestamp,
    ) -> bool {
        self.settle(now);
        let today = day_of(&self.state.settings, now);
        if day != today && Some(day) != today.yesterday().ok() {
            return false;
        }
        self.state.score_of(day).blocked.insert(device.to_string(), opens);
        true
    }

    /// One device's focus stretches for `day` (today or yesterday), each with
    /// when it started and its source, replacing its last report. Their
    /// lengths replace the device's plain lengths too, so the two always
    /// agree. A stretch counts if it starts in the Day and runs 1 to 1440
    /// minutes; others are dropped. False if refused.
    pub fn report_timed_stretches(
        &mut self,
        device: &str,
        day: Date,
        list: Vec<Stretch>,
        now: Timestamp,
    ) -> bool {
        self.settle(now);
        let settings = &self.state.settings;
        let today = day_of(settings, now);
        if (day != today && Some(day) != today.yesterday().ok()) || list.len() > MAX_SPANS {
            return false;
        }
        let mut list: Vec<Stretch> = list
            .into_iter()
            .filter(|s| {
                (1..=24 * 60).contains(&s.minutes)
                    && day_of(settings, s.start) == day
                    && !s.source.trim().is_empty()
                    && s.source.len() <= 64
            })
            .collect();
        list.sort_by_key(|s| s.start);
        let score = self.state.score_of(day);
        score
            .stretches
            .insert(device.to_string(), list.iter().map(|s| s.minutes).collect());
        score.timed_stretches.insert(device.to_string(), list);
        true
    }

    /// One device's Distraction spans for `day` (today or yesterday): when
    /// its Distraction apps and sites were in use, [from, to], replacing its
    /// last report. Each span must start in the Day; it is cut at the Day's
    /// end and at `now`, and overlapping ones are merged. False if refused.
    pub fn report_distraction_spans(
        &mut self,
        device: &str,
        day: Date,
        spans: Vec<(Timestamp, Timestamp)>,
        now: Timestamp,
    ) -> bool {
        self.settle(now);
        let settings = &self.state.settings;
        let today = day_of(settings, now);
        if (day != today && Some(day) != today.yesterday().ok()) || spans.len() > MAX_SPANS {
            return false;
        }
        let Some(end) = day
            .tomorrow()
            .ok()
            .and_then(|next| moment(&settings.time_zone, next, settings.curfew_end))
            .map(|end| end.min(now))
        else {
            return false;
        };
        let spans = spans
            .into_iter()
            .filter(|(a, _)| day_of(settings, *a) == day)
            .map(|(a, b)| (a, b.min(end)))
            .filter(|(a, b)| a < b)
            .collect();
        let score = self.state.score_of(day);
        score
            .distraction_spans
            .insert(device.to_string(), merge_spans(spans));
        true
    }

    /// Adds `units` (tasks or minutes) to a source's progress on `day`,
    /// paying a Voucher each time it reaches the source's `every`. Each
    /// Voucher is logged under the name `entry` gives it.
    fn count(
        &mut self,
        source: &str,
        day: Date,
        units: u32,
        at: Timestamp,
        now: Timestamp,
        entry: impl Fn(u32) -> (String, String),
    ) -> Credited {
        let mut credited = Credited {
            kept: 0,
            forfeited: 0,
        };
        let Some(config) = self.state.settings.sources.get(source).cloned() else {
            return credited;
        };
        if !config.on {
            return credited;
        }
        let every = config.every.max(1);
        let score = self.state.score_of(day);
        let progress = score.progress.entry(source.to_string()).or_insert(0);
        *progress += units;
        let vouchers = *progress / every;
        *progress %= every;
        for _ in 0..vouchers {
            // One at a time, so the log can say which ones the full Bank lost.
            let kept = self.credit(1, now).kept == 1;
            if kept {
                credited.kept += 1;
            } else {
                credited.forfeited += 1;
            }
            self.state.days.get_mut(&day).expect("created above").earned += 1;
            let (task, title) = entry(every);
            self.state.log.push(Entry::Earned {
                at,
                task,
                title,
                kept,
            });
        }
        credited
    }

    /// As `redeem_many`, once per `id`: asked again with an id it has
    /// already spent for, it gives that Redemption back and spends nothing.
    pub fn redeem_once(
        &mut self,
        id: &str,
        count: u32,
        now: Timestamp,
    ) -> Result<Redeemed, Refusal> {
        if let Some((_, done)) = self.state.redeemed.iter().find(|(seen, _)| seen == id) {
            return Ok(done.clone());
        }
        let redeemed = self.redeem_many(count, now)?;
        self.state.redeemed.push((id.to_string(), redeemed.clone()));
        let extra = self.state.redeemed.len().saturating_sub(REDEMPTIONS_KEPT);
        self.state.redeemed.drain(..extra);
        Ok(redeemed)
    }

    /// Spends `count` Vouchers and signs an Unlock: starting now, or stacked
    /// onto the end of the Unlock that is already running. All or nothing:
    /// if the Bank can't cover every Voucher, none is torn.
    ///
    /// An Unlock never runs into Curfew. Vouchers that would only add time
    /// past Curfew's start stay in the Bank; a Voucher that adds no time at
    /// all is refused. A sick Day's last Vouchers go the same way: it tears
    /// what the Day has left, and refuses once that is none.
    pub fn redeem_many(&mut self, count: u32, now: Timestamp) -> Result<Redeemed, Refusal> {
        self.settle(now);
        if count == 0 {
            return Err(Refusal::NoVouchers);
        }
        if self.in_curfew(now) {
            return Err(Refusal::Curfew);
        }
        // First, so the Bank only has to cover what a sick Day lets anyone tear.
        let count = match self.sick_left(now) {
            Some(0) => return Err(Refusal::SickDay),
            Some(left) => count.min(left),
            None => count,
        };
        if self.state.bank < count {
            return Err(Refusal::EmptyBank);
        }
        let running = self.current_unlock(now).cloned();
        let starts_from = running.as_ref().map_or(now, |unlock| unlock.ends_at);
        let curfew = self.next_local(now, self.state.settings.curfew_start);
        let room = starts_from.duration_until(curfew).as_secs();
        if room <= 0 {
            return Err(Refusal::Curfew);
        }
        let length = i64::from(self.state.settings.unlock_minutes) * 60;
        // Vouchers needed to reach Curfew, rounding up: the last may be cut short.
        let fit = u32::try_from((room + length - 1) / length).unwrap_or(u32::MAX);
        let vouchers = count.min(fit);
        let ends_at = starts_from
            .checked_add(SignedDuration::from_secs(length * i64::from(vouchers)))
            .expect("an Unlock never ends past the year 9999")
            .min(curfew);
        self.state.bank -= vouchers;
        let wire = sign(
            &Unlock {
                ends_at: ends_at.as_second(),
            },
            &self.key,
        );
        let kept_reason = self.carry_reason(now);
        let redeemed = Redeemed {
            wire,
            ends_at,
            started_at: running.as_ref().map_or(now, |unlock| unlock.started_at),
            vouchers: running.as_ref().map_or(0, |unlock| unlock.vouchers) + vouchers,
            kept_reason,
        };
        self.state.unlock = Some(redeemed.clone());
        let minutes = (starts_from.duration_until(ends_at).as_secs() + 30) / 60;
        let minutes = u32::try_from(minutes).unwrap_or(u32::MAX);
        let today = self.state.score_of(day_of(&self.state.settings, now));
        today.redeemed += vouchers;
        today.unlocked_minutes += minutes;
        self.state.log.push(Entry::Redeemed {
            at: now,
            vouchers,
            minutes,
        });
        Ok(redeemed)
    }

    /// The current Day's score, Streak, and log.
    pub fn today(&mut self, now: Timestamp) -> DaySummary {
        self.settle(now);
        let today = day_of(&self.state.settings, now);
        self.day(today, now)
    }

    /// Any Day's score and log. The log covers the last month; older Days
    /// keep their totals only.
    pub fn day(&mut self, day: Date, now: Timestamp) -> DaySummary {
        self.settle(now);
        let settings = &self.state.settings;
        let is_today = day == day_of(settings, now);
        let score = self
            .state
            .days
            .get(&day)
            .cloned()
            // Today's goal is the one in force; a Day that earned nothing never stored one.
            .unwrap_or(DayScore::new(settings.daily_goal));
        let goal = if is_today {
            settings.daily_goal
        } else {
            score.goal
        };
        let goal_met = score.earned >= goal;
        let before = self.streak_ending(day.yesterday().expect("not the year -9999"));
        let sick = self.state.sick_days.get(&day).copied();
        let streak = match (goal_met, is_today) {
            _ if sick.is_some() => before,
            (true, _) => before + 1,
            (false, true) => before,
            (false, false) => 0,
        };
        // Newest first; reversing before the stable sort keeps same-moment
        // entries newest-recorded first too.
        let mut log: Vec<Entry> = self
            .state
            .log
            .iter()
            .rev()
            .filter(|entry| day_of(settings, entry.at()) == day)
            .cloned()
            .collect();
        log.sort_by_key(|entry| Reverse(entry.at()));
        let mut by_source = BTreeMap::new();
        let mut so_far = 0;
        let mut goal_met_at = None;
        for entry in log.iter().rev() {
            if let Entry::Earned { task, at, .. } = entry {
                // Earnings from sources since removed keep their own prefix.
                let source = group_of(settings, task).unwrap_or(source_of(task));
                *by_source.entry(source.to_string()).or_insert(0) += 1;
                so_far += 1;
                if so_far == goal && goal > 0 {
                    goal_met_at = Some(*at);
                }
            }
        }
        let sources = settings
            .sources
            .iter()
            .map(|(id, source)| SourceProgress {
                id: id.clone(),
                name: source.name.clone(),
                color: source.color.clone(),
                kind: source.kind,
                on: source.on,
                every: source.every,
                progress: score.progress.get(id).copied().unwrap_or(0),
                earned: by_source.get(id).copied().unwrap_or(0),
            })
            .collect();
        let usage = usage_of(&score);
        DaySummary {
            day,
            verdict: self.state.verdicts.get(&day).copied(),
            sources,
            usage,
            usage_lists: score.usage_lists.clone(),
            earned: score.earned,
            redeemed: self.torn_on(day),
            unlocked_minutes: score.unlocked_minutes,
            goal,
            goal_met,
            goal_met_at,
            streak,
            sick,
            sick_most: self.sick_most(day),
            by_source,
            log,
            markers: self
                .state
                .markers
                .iter()
                .filter(|m| day_of(settings, m.at) == day)
                .cloned()
                .collect(),
            silent: score.silent.clone(),
            sleep: self.sleep_between(day, day).remove(&day),
            calendar: self.calendar_of(day),
            energy: self.energy_of(day),
            planned: if self.state.planned.contains_key(&day) {
                self.planned_on(&[day], &self.unlocks_by_day(), now)
                    .remove(&day)
                    .unwrap_or_default()
            } else {
                Vec::new()
            },
        }
    }

    /// Unlocks from the log's tears, by the Day each starts in, [from, to],
    /// oldest first. One starts when torn, or where the running one ends if
    /// it was stacked on, and runs the minutes it added; one stacked onto a
    /// running one continues it.
    fn unlocks_by_day(&self) -> BTreeMap<Date, Vec<(Timestamp, Timestamp)>> {
        let settings = &self.state.settings;
        let mut unlocks: BTreeMap<Date, Vec<(Timestamp, Timestamp)>> = BTreeMap::new();
        let mut tears_in_order: Vec<(Timestamp, u32)> = self
            .state
            .log
            .iter()
            .filter_map(|e| match e {
                Entry::Redeemed { at, minutes, .. } if *minutes > 0 => Some((*at, *minutes)),
                _ => None,
            })
            .collect();
        tears_in_order.sort();
        let mut running_until: Option<Timestamp> = None;
        for (at, minutes) in tears_in_order {
            let from = running_until.filter(|end| *end > at).unwrap_or(at);
            let Ok(to) = from.checked_add(SignedDuration::from_mins(i64::from(minutes))) else {
                continue;
            };
            running_until = Some(to);
            let list = unlocks.entry(day_of(settings, from)).or_default();
            match list.last_mut() {
                Some(last) if last.1 >= from => last.1 = to,
                _ => list.push((from, to)),
            }
        }
        unlocks
    }

    /// The last `days` Days, oldest first, today included.
    pub fn history(&mut self, days: u32, now: Timestamp) -> Vec<DayTotal> {
        self.settle(now);
        let today = day_of(&self.state.settings, now);
        let goal_today = self.state.settings.daily_goal;
        // Each Day's earnings per source and per hour, and its first tear,
        // in one pass over the log.
        let settings = &self.state.settings;
        let tz = settings.time_zone.clone();
        let mut sources: BTreeMap<Date, BTreeMap<String, u32>> = BTreeMap::new();
        let mut hours: BTreeMap<Date, Vec<u32>> = BTreeMap::new();
        let mut source_hours: BTreeMap<Date, BTreeMap<String, Vec<u32>>> = BTreeMap::new();
        let mut first_tears: BTreeMap<Date, Timestamp> = BTreeMap::new();
        let mut tears: BTreeMap<Date, u32> = BTreeMap::new();
        let mut reasons: BTreeMap<Date, Vec<(u32, String)>> = BTreeMap::new();
        for r in &self.state.reasons {
            let hour = u32::try_from(r.at.to_zoned(tz.clone()).hour()).unwrap_or(0);
            reasons
                .entry(day_of(settings, r.at))
                .or_default()
                .push((hour, r.reason.clone()));
        }
        for entry in &self.state.log {
            match entry {
                Entry::Earned { task, at, .. } => {
                    let day = day_of(settings, *at);
                    let source = group_of(settings, task).unwrap_or(source_of(task));
                    *sources
                        .entry(day)
                        .or_default()
                        .entry(source.to_string())
                        .or_insert(0) += 1;
                    let hour = usize::try_from(at.to_zoned(tz.clone()).hour()).unwrap_or(0);
                    hours.entry(day).or_insert_with(|| vec![0; 24])[hour] += 1;
                    source_hours
                        .entry(day)
                        .or_default()
                        .entry(source.to_string())
                        .or_insert_with(|| vec![0; 24])[hour] += 1;
                }
                Entry::Redeemed { at, .. } => {
                    let first = first_tears.entry(day_of(settings, *at)).or_insert(*at);
                    *first = (*first).min(*at);
                    *tears.entry(day_of(settings, *at)).or_insert(0) += 1;
                }
                _ => {}
            }
        }
        // Entries past the kept log don't count, though only a write lets them go.
        let mut hours = hours.split_off(&days_before(today, LOG_DAYS));
        // The log's oldest Voucher: from its Day on, a Day with none earned none.
        // Before it there is no telling, whether the log has let those Days
        // go or nobody was earning yet.
        let record_from = hours.keys().next().copied();
        let unlocks = self.unlocks_by_day();
        let all_days: Vec<Date> = (0..i64::from(days))
            .map(|back| days_before(today, back))
            .collect();
        let mut planned = self.planned_on(&all_days, &unlocks, now);
        let sleeps = match days {
            0 => BTreeMap::new(),
            n => self.sleep_between(days_before(today, i64::from(n) - 1), today),
        };
        (0..i64::from(days))
            .rev()
            .map(|back| {
                let day = days_before(today, back);
                let score = self.state.days.get(&day);
                let goal = if back == 0 {
                    goal_today
                } else {
                    score.map_or(goal_today, |s| s.goal)
                };
                let earned = score.map_or(0, |s| s.earned);
                let redeemed = score.map_or(0, |s| s.redeemed);
                DayTotal {
                    day,
                    earned,
                    redeemed,
                    goal_met: earned >= goal,
                    sick: self.state.sick_days.contains_key(&day),
                    by_source: sources.remove(&day).unwrap_or_default(),
                    unlocked_minutes: score.map_or(0, |s| s.unlocked_minutes),
                    goal,
                    hours: hours.remove(&day).unwrap_or_else(|| {
                        let none = earned == 0 && record_from.is_some_and(|from| day >= from);
                        vec![0; if none { 24 } else { 0 }]
                    }),
                    first_tear: first_tears.remove(&day),
                    tears: tears.remove(&day).unwrap_or(0),
                    source_hours: source_hours.remove(&day).unwrap_or_default(),
                    stretches: score
                        .map(|s| s.stretches.values().flatten().copied().collect())
                        .unwrap_or_default(),
                    timed_stretches: score.map(timed_stretches_of).unwrap_or_default(),
                    unlocks: unlocks.get(&day).cloned().unwrap_or_default(),
                    distraction_spans: score.and_then(distraction_spans_of),
                    opens: score.map_or(0, |s| s.blocked.values().map(|b| b.0).sum()),
                    walked: score.map_or(0, |s| s.blocked.values().map(|b| b.1.min(b.0)).sum()),
                    used: score
                        .map(usage_of)
                        .unwrap_or_default()
                        .into_iter()
                        .map(|(app, hours)| (app, hours.iter().sum()))
                        .collect(),
                    used_lists: score.map(|s| s.usage_lists.clone()).unwrap_or_default(),
                    reported: score.is_some_and(|s| !s.usage.is_empty()),
                    silent: score.map(|s| s.silent.clone()).unwrap_or_default(),
                    verdict: self.state.verdicts.get(&day).copied(),
                    reasons: reasons.remove(&day).unwrap_or_default(),
                    sleep: sleeps.get(&day).cloned(),
                    calendar: self.calendar_of(day),
                    energy: self.energy_of(day),
                    planned: planned.remove(&day).unwrap_or_default(),
                }
            })
            .collect()
    }

    /// Goal Days in a row ending with `day`, stepping over sick Days.
    fn streak_ending(&self, mut day: Date) -> u32 {
        let mut streak = 0;
        loop {
            // First, because a sick Day that earned nothing has no score.
            if !self.state.sick_days.contains_key(&day) {
                match self.state.days.get(&day) {
                    Some(score) if score.earned >= score.goal => streak += 1,
                    _ => return streak,
                }
            }
            day = day.yesterday().expect("not the year -9999");
        }
    }

    /// Vouchers today still lets anyone tear, if today is a sick Day.
    pub fn sick_left(&self, now: Timestamp) -> Option<u32> {
        let today = day_of(&self.state.settings, now);
        self.state.sick_days.get(&today)?;
        Some(self.sick_most(today).saturating_sub(self.torn_on(today)))
    }

    /// The most Vouchers `day` can tear as a sick Day: the limit in Rules, or
    /// the lower one from before a raise that came after the Day began.
    pub fn sick_most(&self, day: Date) -> u32 {
        let most = self.state.settings.sick_day_vouchers;
        self.state.sick_limits.get(&day).map_or(most, |&kept| most.min(kept))
    }

    /// Before the sick Day limit is raised, has the Days up to `last` keep
    /// the limit they have: only the latest few can still be marked or torn on.
    fn keep_sick_limits(&mut self, last: Date) {
        for back in 0..3 {
            let day = days_before(last, back);
            let most = self.sick_most(day);
            self.state.sick_limits.insert(day, most);
        }
        self.state.sick_limits.retain(|&day, _| day >= days_before(last, 7));
    }

    /// Vouchers torn on `day`: its score's count, or the log's if that is
    /// more. A Curfew end moved later gives a morning's tears back to the Day
    /// before, in the log but not in the scores.
    fn torn_on(&self, day: Date) -> u32 {
        let logged = self.state.log.iter().map(|entry| match entry {
            Entry::Redeemed { at, vouchers, .. } if day_of(&self.state.settings, *at) == day => *vouchers,
            _ => 0,
        });
        let scored = self.state.days.get(&day).map_or(0, |score| score.redeemed);
        scored.max(logged.sum())
    }

    /// Marks today or yesterday as a sick Day. One already marked stays as
    /// it was. It applies at once: all it changes for the Day is what can
    /// still be torn, and only downwards.
    pub fn mark_sick(&mut self, day: Date, now: Timestamp) -> Result<SickDay, SickRefusal> {
        self.settle(now);
        let today = day_of(&self.state.settings, now);
        if day > today || day < days_before(today, 1) {
            return Err(SickRefusal::OtherDay);
        }
        if let Some(sick) = self.state.sick_days.get(&day) {
            return Ok(*sick);
        }
        if self.torn_on(day) > self.sick_most(day) {
            return Err(SickRefusal::TooManyTorn);
        }
        let sick = SickDay {
            marked_at: now,
            marked_on: today,
            undo_from: next_day_start(&self.state.settings, today),
        };
        self.state.sick_days.insert(day, sick);
        Ok(sick)
    }

    /// Makes a sick Day an ordinary one again, once the Day it was marked in
    /// is over. Any past one can be undone; a Day that isn't sick stays as it is.
    pub fn undo_sick(&mut self, day: Date, now: Timestamp) -> Result<(), SickRefusal> {
        self.settle(now);
        if let Some(sick) = self.state.sick_days.get(&day) {
            // The moment alone isn't enough on the night the clocks go back,
            // nor the Day alone when Curfew's end moves across midnight.
            if now < sick.undo_from || day_of(&self.state.settings, now) <= sick.marked_on {
                return Err(SickRefusal::TooSoon);
            }
            self.state.sick_days.remove(&day);
        }
        Ok(())
    }

    /// The first Day this Ledger knows: the earlier of the Day it started
    /// and its oldest scored or sick Day (a migrated Ledger can hold Days from before
    /// its start; one too old to have recorded its start has only those).
    pub fn first_day(&self, now: Timestamp) -> Date {
        let settings = &self.state.settings;
        let started = (self.state.started_at != Timestamp::UNIX_EPOCH)
            .then(|| day_of(settings, self.state.started_at));
        let oldest = self.state.days.keys().next().copied();
        // Yesterday can be marked sick on the Day a Ledger starts.
        let sick = self.state.sick_days.keys().next().copied();
        [started, oldest, sick]
            .into_iter()
            .flatten()
            .min()
            .unwrap_or_else(|| day_of(settings, now))
    }

    /// The oldest Day whose log entries are kept: a month back, or the first
    /// Day if that is later.
    pub fn log_first_day(&self, now: Timestamp) -> Date {
        let today = day_of(&self.state.settings, now);
        self.first_day(now).max(days_before(today, LOG_DAYS))
    }

    /// How long an Unlock torn now could still run before Curfew starts:
    /// from the end of the running Unlock (or now) to the next Curfew.
    fn curfew_room(&self, now: Timestamp) -> SignedDuration {
        let starts_from = self.current_unlock(now).map_or(now, |unlock| unlock.ends_at);
        let curfew = self.next_local(now, self.state.settings.curfew_start);
        starts_from.duration_until(curfew)
    }

    /// Whole minutes a tear now could still add before Curfew; zero during
    /// Curfew or once the running Unlock already reaches it.
    pub fn room_before_curfew(&self, now: Timestamp) -> u32 {
        if self.in_curfew(now) {
            return 0;
        }
        u32::try_from(self.curfew_room(now).as_secs().max(0) / 60).unwrap_or(u32::MAX)
    }

    /// Keeps a month of log entries; the Day scores keep the longer history.
    fn forget_old_entries(&mut self, today: Date) {
        let oldest = days_before(today, LOG_DAYS);
        let settings = &self.state.settings;
        self.state
            .log
            .retain(|entry| day_of(settings, entry.at()) >= oldest);
        // Distraction minutes go with the log.
        for (_, score) in self.state.days.range_mut(..oldest) {
            score.usage.clear();
            score.usage_lists.clear();
            score.stretches.clear();
            score.timed_stretches.clear();
            score.distraction_spans.clear();
            score.silent.clear();
        }
        self.forget_old_measures(oldest);
    }

    /// Whether work at `at` earns nothing because it falls in Curfew and
    /// the rules say Curfew doesn't pay.
    fn curfew_unpaid(&self, at: Timestamp) -> bool {
        !self.state.settings.earn_in_curfew && self.in_curfew(at)
    }

    /// Whether `now`, in local time, falls in the Curfew window. The window
    /// usually crosses midnight (22:00 to 06:00), so it is "after the start OR
    /// before the end" rather than "between".
    pub fn in_curfew(&self, now: Timestamp) -> bool {
        let local = now.to_zoned(self.state.settings.time_zone.clone()).time();
        let (start, end) = (
            self.state.settings.curfew_start,
            self.state.settings.curfew_end,
        );
        if start <= end {
            start <= local && local < end
        } else {
            local >= start || local < end
        }
    }

    /// The next moment, strictly after `now`, when the local clock reads `time`.
    fn next_local(&self, now: Timestamp, time: Time) -> Timestamp {
        let tz = &self.state.settings.time_zone;
        let today = now.to_zoned(tz.clone()).date();
        let on = |date: jiff::civil::Date| {
            date.to_datetime(time)
                .to_zoned(tz.clone())
                .expect("a local time always maps to some moment")
                .timestamp()
        };
        let candidate = on(today);
        if candidate > now {
            candidate
        } else {
            on(today.tomorrow().expect("not the year 9999"))
        }
    }

    /// Requests a settings change. Tightenings apply now; Loosenings wait
    /// for the next Morning boundary, however urgently they are wanted.
    pub fn request(&mut self, mut change: Change, now: Timestamp) -> Effect {
        self.settle(now);
        // One setting, one kind of change, so a newer request replaces an older one.
        if let Change::MaxHeartRate(bpm) = change {
            change = Change::WorkoutHeartRate(workout_rate_from_max(bpm));
        }
        if let Change::DeleteSource(id) = &change {
            // A deleted source's waiting changes have nothing left to change.
            self.state
                .pending
                .retain(|(queued, _)| source_changed(queued) != Some(id.as_str()));
        }
        if self.grace_until(now).is_some() {
            self.drop_pending(&change, now);
            if matches!(change, Change::SickDayVouchers(_)) && self.loosens(&change) {
                // Today may change in the grace period, but not a Day that is over.
                self.keep_sick_limits(days_before(day_of(&self.state.settings, now), 1));
            }
            self.apply(change, now);
            return Effect::Now;
        }
        if let Change::DailyGoal(_) = change {
            // A Day's goal is fixed once it starts, so raising or lowering it
            // waits for the next Day. The newest request replaces older ones.
            let effective_at = self.next_local(now, self.state.settings.curfew_end);
            self.drop_pending(&change, now);
            self.state.pending.push((change, effective_at));
            return Effect::At(effective_at);
        }
        if self.loosens(&change) {
            // A sick Day's limit is a Day's, so raising it waits for the next one.
            let from = match change {
                Change::SickDayVouchers(_) => self.state.settings.curfew_end,
                _ => self.state.settings.morning_boundary,
            };
            let effective_at = self.next_local(now, from);
            // A new source edited before it starts keeps its place, so new
            // sources start in the order they were made.
            if let Some(index) = self.keep_place_of_new_source(&mut change) {
                self.state.pending[index] = (change, effective_at);
                return Effect::At(effective_at);
            }
            // The newest request replaces one still waiting for the same
            // setting, so cancelling it leaves nothing older to apply. It
            // goes last, as the newest, so an earlier request from another
            // group keeps its claim to an app; a Review that hasn't seen the
            // move is caught by cancel_pending_of.
            self.drop_pending(&change, now);
            // Members a source's new list both drops and adds: the ones it
            // drops go now, a Tightening, and the whole list waits. One
            // request, so nothing is lost if a second never arrives, and
            // the list is judged against what runs after settling.
            if let Some(kept) = self.dropped_now(&change) {
                self.apply(kept, now);
            }
            self.state.pending.push((change, effective_at));
            Effect::At(effective_at)
        } else {
            // Whatever is queued for this setting would undo this decision.
            self.drop_pending(&change, now);
            self.apply(change, now);
            Effect::Now
        }
    }

    /// Drops the waiting changes for the setting `change` is about, which it
    /// takes the place of, and ends any Experiment waiting for one that
    /// differs from it: that one can never start now.
    fn drop_pending(&mut self, change: &Change, now: Timestamp) {
        let (dropped, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut self.state.pending)
            .into_iter()
            .partition(|(queued, _)| same_setting(queued, change));
        self.state.pending = kept;
        for (queued, _) in dropped.iter().filter(|(queued, _)| queued != change) {
            self.end_waiting_experiment(queued, now);
        }
    }

    /// Where a new source still waiting waits, when `change` edits it. Apps
    /// the edit adds that another waiting change already asked for are left
    /// out of it: kept in its earlier place, it would otherwise take them
    /// from the change that asked first.
    fn keep_place_of_new_source(&self, change: &mut Change) -> Option<usize> {
        let Change::AddSource { id, source } = change else {
            return None;
        };
        let index = self.state.pending.iter().position(
            |(queued, _)| matches!(queued, Change::AddSource { id: queued, .. } if queued == id),
        )?;
        let Change::AddSource { source: before, .. } = &self.state.pending[index].0 else {
            return None;
        };
        // Only waiting changes that will apply count: a new source whose id
        // is already running is ignored, as is a running source's apps
        // change left behind after the source was deleted.
        let running = &self.state.settings.sources;
        let asked_for = |package: &String| {
            self.state.pending.iter().any(|(queued, _)| match queued {
                Change::AddSource { id: other, source } => {
                    other != id && !running.contains_key(other) && source.packages.contains(package)
                }
                Change::SourceApps { id: other, packages, .. } => {
                    other != id && running.contains_key(other) && packages.contains(package)
                }
                _ => false,
            })
        };
        let kept: Vec<String> = source
            .packages
            .iter()
            .filter(|p| before.packages.contains(p) || !asked_for(p))
            .cloned()
            .collect();
        source.labels.retain(|package, _| kept.contains(package));
        source.packages = kept;
        Some(index)
    }

    /// For a source's new member list that also takes running members out:
    /// the running members it keeps, to apply now.
    fn dropped_now(&self, change: &Change) -> Option<Change> {
        let Change::SourceApps { id, packages, labels } = change else {
            return None;
        };
        let running = &self.state.settings.sources.get(id)?.packages;
        if running.iter().all(|p| packages.contains(p)) {
            return None;
        }
        let kept: Vec<String> = running.iter().filter(|p| packages.contains(p)).cloned().collect();
        let labels = labels.iter().filter(|(p, _)| kept.contains(p)).map(|(p, l)| (p.clone(), l.clone())).collect();
        Some(Change::SourceApps { id: id.clone(), packages: kept, labels })
    }

    /// Whether a change would increase access compared with current settings.
    fn loosens(&self, change: &Change) -> bool {
        match *change {
            Change::UnlockMinutes(minutes) => minutes > self.state.settings.unlock_minutes,
            Change::BankLimit(limit) => limit > self.state.settings.bank_limit,
            Change::Curfew { start, end } => {
                // Shrinking Curfew at either end frees time, so it loosens.
                let (old_start, old_end) = (
                    self.state.settings.curfew_start,
                    self.state.settings.curfew_end,
                );
                from_noon(start) > from_noon(old_start) || from_noon(end) < from_noon(old_end)
            }
            Change::DailyGoal(goal) => goal < self.state.settings.daily_goal,
            Change::SickDayVouchers(most) => most > self.state.settings.sick_day_vouchers,
            Change::EarnInCurfew(on) => on && !self.state.settings.earn_in_curfew,
            Change::Source { ref id, on, every } => match self.state.settings.sources.get(id) {
                // Switching on, or earning faster, frees time.
                Some(old) => on && (!old.on || every < old.every),
                None => false,
            },
            Change::AddSource { .. } => true,
            Change::RenameSource { .. } | Change::DeleteSource(_) => false,
            Change::ReleaseDevice(ref device) => {
                !self.state.settings.released_devices.contains(device)
            }
            Change::KeepDevice(_) => false,
            // Colours change how things look, never what is blocked or earned.
            Change::SourceColor { .. } | Change::BlocklistColor { .. } => false,
            Change::SourceApps {
                ref id,
                ref packages,
                ..
            } => {
                let old = self.state.settings.sources.get(id).map(|s| &s.packages);
                packages
                    .iter()
                    .any(|p| !old.is_some_and(|old| old.contains(p)))
            }
            Change::MaxHeartRate(bpm) => workout_rate_from_max(bpm) < self.workout_heart_rate(),
            Change::WorkoutHeartRate(bpm) => bpm < self.workout_heart_rate(),
            // Blocklist changes: try it on a copy and see if anything stops being blocked.
            ref blocklist_change => {
                let mut after = self.state.settings.clone();
                apply_to(&mut after, blocklist_change.clone());
                let (before, after) = (blocked_by(&self.state.settings), blocked_by(&after));
                // A new Allowed site opens something, even inside a site
                // that stays listed; one taken away only closes things. One
                // inside nothing blocked before (a list switched on with its
                // Allowed sites) opens nothing.
                let covers = |site: &str, allowed: &str| {
                    allowed == site || allowed.ends_with(&format!(".{site}"))
                };
                let opens = |allowed: &String| {
                    !before.allowed_sites.contains(allowed)
                        && before
                            .sites
                            .iter()
                            .any(|site| match site.strip_prefix("list:") {
                                // A maintained list not fetched yet may cover anything.
                                Some(name) => self.lists.get(name).is_none_or(|domains| {
                                    domains.iter().any(|d| covers(d, allowed))
                                }),
                                None => covers(site, allowed),
                            })
                };
                !(before.apps.iter().all(|a| after.apps.contains(a))
                    && before.sites.iter().all(|s| after.sites.contains(s))
                    && !after.allowed_sites.iter().any(opens))
            }
        }
    }

    /// Applies a change, leaving a rule Marker for any that changes what is
    /// blocked or earned (cosmetic ones leave none). Changes a minute or so
    /// apart, such as several apps added in one sitting, share one Marker.
    ///
    /// The change an Experiment is waiting for leaves its Marker in the
    /// Experiment's words instead ("Trying Curfew at 21:30"), so the
    /// Experiment has one Marker, shared like any other.
    fn apply(&mut self, change: Change, at: Timestamp) {
        let experiment = self.experiment_marker(&change);
        let text = describe(&self.state.settings, &change);
        let curfew_end = self.state.settings.curfew_end;
        apply_to(&mut self.state.settings, change);
        let settings = &self.state.settings;
        if settings.curfew_end != curfew_end {
            // The Day a sick Day was marked in may now end later.
            for sick in self.state.sick_days.values_mut().filter(|sick| sick.undo_from > at) {
                sick.undo_from = sick.undo_from.max(next_day_start(settings, sick.marked_on));
            }
        }
        let text = match experiment {
            Some((_, ref words)) => Some(words.clone()),
            None => text.filter(|_| self.state.setup_complete),
        };
        let Some(text) = text else {
            return;
        };
        let marked = match self.state.markers.last_mut() {
            Some(last)
                if last.rule
                    && last.at.duration_until(at) < SignedDuration::from_mins(10)
                    && last.text.len() < 400 =>
            {
                if !last.text.split("; ").any(|t| t == text) {
                    last.text = format!("{}; {text}", last.text);
                }
                last.at
            }
            _ => {
                self.state.markers.push(Marker {
                    at,
                    text,
                    rule: true,
                });
                at
            }
        };
        if let Some((id, _)) = experiment {
            self.mark_experiment(id, marked);
        }
    }

    /// What is blocked right now, merged across switched-on blocklists.
    /// Maintained lists stay named, and their current domains follow them.
    pub fn blocked(&mut self, now: Timestamp) -> Blocked {
        self.settle(now);
        let mut blocked = blocked_by(&self.state.settings);
        let named = blocked.sites.iter().filter_map(|s| s.strip_prefix("list:"));
        let domains: Vec<String> =
            named.filter_map(|name| self.lists.get(name)).flatten().cloned().collect();
        blocked.sites.extend(domains);
        // A list's domain is blocked even where a blocklist allows it.
        let sites = &blocked.sites;
        blocked.allowed_sites.retain(|s| !sites.contains(s));
        blocked
    }

    /// First-run setup: applies `changes` at once, Loosenings included, and
    /// with `finish` closes setup for good. Returns false, changing nothing,
    /// once setup is closed.
    pub fn setup(&mut self, changes: Vec<Change>, finish: bool, now: Timestamp) -> bool {
        self.settle(now);
        if self.state.setup_complete {
            return false;
        }
        for change in changes {
            self.apply(change, now);
        }
        self.state.setup_complete = finish;
        if finish {
            self.start_grace(now);
        }
        true
    }

    /// Starts the grace period: changes apply at once until the first
    /// Morning boundary at least two full days (48 hours) from now.
    pub fn start_grace(&mut self, now: Timestamp) {
        let two_days = now + SignedDuration::from_hours(48);
        self.state.grace_until =
            Some(self.next_local(two_days, self.state.settings.morning_boundary));
    }

    /// Ends the grace period early, at the user's request. From now on
    /// Loosenings wait for the Morning boundary.
    pub fn end_grace(&mut self) {
        self.state.grace_until = None;
    }

    /// When the grace period ends, while it is running.
    pub fn grace_until(&self, now: Timestamp) -> Option<Timestamp> {
        self.state.grace_until.filter(|&until| now < until)
    }

    /// An Enforcer saying it is running. A silence longer than
    /// `GAP_MINUTES` before this check-in is logged as a Gap, unless the
    /// device has been released.
    pub fn check_in(&mut self, device: &str, now: Timestamp) {
        self.settle(now);
        let previous = self.state.last_seen.insert(device.to_string(), now);
        let released = self.state.settings.released_devices.contains(device);
        if let Some(previous) = previous {
            let silence = previous.duration_until(now);
            if silence > SignedDuration::from_mins(GAP_MINUTES) && !released {
                self.state.log.push(Entry::Gap {
                    at: previous,
                    device: device.to_string(),
                    until: now,
                });
                self.note_silence(device, previous, now);
            }
        }
    }

    /// When each Enforcer last checked in.
    pub fn last_seen(&self) -> &BTreeMap<String, Timestamp> {
        &self.state.last_seen
    }

    /// Whether first-run setup has finished.
    pub fn setup_complete(&self) -> bool {
        self.state.setup_complete
    }

    /// Withdraws a pending change before it takes effect. Withdrawing a
    /// Loosening only tightens, so it is immediate. Returns false if there is
    /// no pending change at `index`.
    pub fn cancel_pending(&mut self, index: usize, now: Timestamp) -> bool {
        self.settle(now);
        if index >= self.state.pending.len() {
            return false;
        }
        let (change, _) = self.state.pending.remove(index);
        self.end_waiting_experiment(&change, now);
        true
    }

    /// Cancels the waiting change at `index` only if it is still `expected`,
    /// so a Review that hasn't seen the queue change (a replacement moved
    /// one, or one applied) can't cancel a different rule.
    pub fn cancel_pending_of(&mut self, index: usize, expected: &Change, now: Timestamp) -> bool {
        self.settle(now);
        self.state.pending.get(index).is_some_and(|(change, _)| change == expected)
            && self.cancel_pending(index, now)
    }

    /// Applies every pending Loosening whose Morning boundary has passed.
    fn settle(&mut self, now: Timestamp) {
        let (mut due, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut self.state.pending)
            .into_iter()
            .partition(|&(_, effective_at)| effective_at <= now);
        self.state.pending = waiting;
        // In the order they fell due, as when the Ledger runs all along. A
        // raised sick Day limit goes before a Curfew change due with it, since
        // which Days had begun depends on the Curfew until then.
        due.sort_by_key(|(change, effective_at)| (*effective_at, !matches!(change, Change::SickDayVouchers(_))));
        // A state saved before this was kept says which Days it has seen.
        if self.state.last_begun.is_none() {
            self.state.last_begun = self.state.days.keys().chain(self.state.sick_days.keys()).max().copied();
        }
        for (change, at) in due {
            if matches!(change, Change::SickDayVouchers(_)) && self.loosens(&change) {
                // The Day it interrupts, if it isn't one's start, counts as begun.
                let last = day_of(&self.state.settings, at - SignedDuration::from_secs(1));
                self.keep_sick_limits(self.state.last_begun.map_or(last, |begun| begun.max(last)));
            }
            self.apply(change, at);
        }
        let today = day_of(&self.state.settings, now);
        self.state.last_begun = self.state.last_begun.max(Some(today));
    }
}

/// Markers, the Curfew question, Unlock reasons, and export.
impl Ledger {
    /// Spreads a device's silence over the clock hours of the Days it
    /// covers, so Trends can tell "not enforced" from "nothing used".
    fn note_silence(&mut self, device: &str, from: Timestamp, until: Timestamp) {
        let tz = self.state.settings.time_zone.clone();
        let oldest = days_before(day_of(&self.state.settings, until), LOG_DAYS);
        // Hour by hour: the first and last hours are partial.
        for_each_hour(&tz, from, until, |at, hour, seconds| {
            let day = day_of(&self.state.settings, at);
            let minutes = u32::try_from(seconds / 60).unwrap_or(0);
            if day >= oldest && minutes > 0 {
                let silent = &mut self.state.score_of(day).silent;
                let hours = silent.entry(device.to_string()).or_insert_with(|| vec![0; 24]);
                hours[hour] = (hours[hour] + minutes).min(60);
            }
        });
    }

    /// Every Marker, oldest first.
    pub fn markers(&self) -> &[Marker] {
        &self.state.markers
    }

    /// Adds a hand-written Marker at `at` (now if None). Refuses empty or
    /// overlong text and moments in the future.
    pub fn add_marker(&mut self, text: &str, at: Option<Timestamp>, now: Timestamp) -> Option<Marker> {
        let text = text.trim();
        let at = at.unwrap_or(now);
        if text.is_empty() || text.chars().count() > 200 || at > now {
            return None;
        }
        let marker = Marker {
            at,
            text: text.to_string(),
            rule: false,
        };
        let place = self.state.markers.partition_point(|m| m.at <= at);
        self.state.markers.insert(place, marker.clone());
        Some(marker)
    }

    /// Removes the hand-written Marker at `at`. Rule Markers stay: they
    /// record what the Ledger did.
    pub fn remove_marker(&mut self, at: Timestamp) -> bool {
        let before = self.state.markers.len();
        self.state.markers.retain(|m| m.rule || m.at != at);
        self.state.markers.len() != before
    }

    /// Answers the Curfew question for `day` (None clears it). Only today
    /// and the six Days before can be answered.
    pub fn set_verdict(&mut self, day: Date, verdict: Option<Verdict>, now: Timestamp) -> bool {
        let today = day_of(&self.state.settings, now);
        if day > today || day < days_before(today, 6) {
            return false;
        }
        match verdict {
            Some(v) => self.state.verdicts.insert(day, v),
            None => self.state.verdicts.remove(&day),
        };
        true
    }

    /// A tear that carries on the last Unlock, while it runs or within
    /// [`CARRY_ON`] of its end, happened for the same reason unless an answer
    /// says otherwise. Called before the new Unlock takes the last one's
    /// place; gives back the reason it kept.
    fn carry_reason(&mut self, now: Timestamp) -> Option<String> {
        let last = self.state.unlock.as_ref()?;
        if last.ends_at.duration_until(now) > CARRY_ON {
            return None;
        }
        let given = self.state.reasons.last()?;
        // An Unlock nobody gave a reason for has none to carry.
        if given.at < last.started_at {
            return None;
        }
        let reason = given.reason.clone();
        self.state.reasons.push(Reason {
            at: now,
            reason: reason.clone(),
            carried: true,
        });
        Some(reason)
    }

    /// Records why an Unlock happened. It replaces the reason the last tear
    /// carried over (`carry_reason`). A second reason within a minute of the
    /// first replaces it too (a changed mind, not a second Unlock).
    pub fn add_reason(&mut self, reason: &str, now: Timestamp) -> bool {
        let reason = reason.trim();
        if reason.is_empty() || reason.chars().count() > 40 {
            return false;
        }
        let last_tear = self.state.log.iter().rev().find_map(|entry| match entry {
            Entry::Redeemed { at, .. } => Some(*at),
            _ => None,
        });
        if let Some(last) = self.state.reasons.last_mut() {
            let unanswered = last.carried && last_tear == Some(last.at);
            if unanswered || last.at.duration_until(now) < SignedDuration::from_mins(1) {
                *last = Reason {
                    // From the answer on, a changed mind has its minute.
                    at: if unanswered { now } else { last.at },
                    reason: reason.to_string(),
                    carried: false,
                };
                if let Some(unlock) = &mut self.state.unlock {
                    unlock.kept_reason = None;
                }
                return true;
            }
        }
        self.state.reasons.push(Reason {
            at: now,
            reason: reason.to_string(),
            carried: false,
        });
        true
    }

    /// Every Day from the first to today as CSV, one row each, for questions
    /// no card answers yet. Per-source columns only cover Days the log keeps.
    pub fn days_csv(&mut self, now: Timestamp) -> String {
        let first = self.first_day(now);
        let today = day_of(&self.state.settings, now);
        let span = u32::try_from(first.until(today).map_or(0, |s| s.get_days())).unwrap_or(0) + 1;
        let days = self.history(span, now);
        let tz = self.state.settings.time_zone.clone();
        let sources: Vec<String> = self.state.settings.sources.keys().cloned().collect();
        let mut out = String::from(
            "day,goal,earned,goal_met,vouchers_torn,unlocked_minutes,distraction_minutes,reported,opens,walked_away,longest_stretch,silent_minutes,verdict,reasons,markers,bedtime,wake,asleep_minutes,sleep_source,events,busy_minutes,sick_day",
        );
        for id in &sources {
            out.push_str(&format!(",earned_{id}"));
        }
        out.push('\n');
        let settings = &self.state.settings;
        for d in &days {
            let used: u32 = d.used.values().sum();
            let silent: u32 = d.silent.values().map(|h| h.iter().sum::<u32>()).max().unwrap_or(0);
            let verdict = match d.verdict {
                Some(Verdict::Yes) => "yes",
                Some(Verdict::Mostly) => "mostly",
                Some(Verdict::No) => "no",
                None => "",
            };
            let reasons: Vec<&str> = d.reasons.iter().map(|(_, r)| r.as_str()).collect();
            let markers: Vec<String> = self
                .state
                .markers
                .iter()
                .filter(|m| day_of(settings, m.at) == d.day)
                .map(|m| format!("{} {}", m.at.to_zoned(tz.clone()).strftime("%H:%M"), m.text))
                .collect();
            out.push_str(&format!(
                "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                d.day,
                d.goal,
                d.earned,
                d.goal_met,
                d.redeemed,
                d.unlocked_minutes,
                if d.reported { used.to_string() } else { String::new() },
                d.reported,
                d.opens,
                d.walked,
                d.stretches.iter().max().map_or(String::new(), u32::to_string),
                silent,
                verdict,
                csv_field(&reasons.join("; ")),
                csv_field(&markers.join(" | ")),
            ));
            let clock = |t: &Timestamp| t.to_zoned(tz.clone()).strftime("%H:%M").to_string();
            let sleep = d.sleep.as_ref();
            // Energy (deprecated) is no longer exported.
            out.push_str(&format!(
                ",{},{},{},{},{},{},{}",
                sleep.map_or(String::new(), |s| clock(&s.bedtime)),
                sleep.map_or(String::new(), |s| clock(&s.wake)),
                sleep.map_or(String::new(), |s| s.asleep.to_string()),
                match sleep.map(|s| s.source) {
                    Some(SleepSource::HealthConnect) => "health_connect",
                    None => "",
                },
                d.calendar.as_ref().map_or(String::new(), |c| c.events.to_string()),
                d.calendar.as_ref().map_or(String::new(), |c| c.busy_minutes.to_string()),
                d.sick,
            ));
            for id in &sources {
                out.push_str(&format!(",{}", d.by_source.get(id).copied().unwrap_or(0)));
            }
            out.push('\n');
        }
        out
    }

    /// Everything Trends knows, as one JSON document: every Day, Markers,
    /// and the settings in force.
    pub fn export_json(&mut self, now: Timestamp) -> serde_json::Value {
        let first = self.first_day(now);
        let today = day_of(&self.state.settings, now);
        let span = u32::try_from(first.until(today).map_or(0, |s| s.get_days())).unwrap_or(0) + 1;
        let goals = self.goals(now);
        serde_json::json!({
            "exported_at": now,
            "days": self.history(span, now),
            "markers": self.state.markers,
            "settings": self.state.settings,
            "goals": goals,
        })
    }
}

/// A CSV field, quoted when it holds a comma, quote, or line break.
fn csv_field(text: &str) -> String {
    if text.contains([',', '"', '\n']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_string()
    }
}

/// What a rule change did, in words, for its Marker; None for cosmetic ones.
fn describe(settings: &Settings, change: &Change) -> Option<String> {
    let source = |id: &str| {
        settings
            .sources
            .get(id)
            .map(|s| s.name.clone())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| id.to_string())
    };
    let list = |id: &str| {
        settings
            .blocklists
            .get(id)
            .map_or_else(|| id.to_string(), |l| l.name.clone())
    };
    Some(match change {
        Change::UnlockMinutes(m) => format!("Unlocks last {m} min"),
        Change::BankLimit(n) => format!("Bank holds {n}"),
        Change::Curfew { start, end } => format!(
            "Curfew {} to {}",
            start.strftime("%H:%M"),
            end.strftime("%H:%M")
        ),
        Change::DailyGoal(n) => format!("Daily goal {n}"),
        Change::SickDayVouchers(n) => format!("Sick Days tear up to {n}"),
        Change::EarnInCurfew(true) => "Earning in Curfew on".into(),
        Change::EarnInCurfew(false) => "Earning in Curfew off".into(),
        Change::Source { id, on: false, .. } => format!("{} off", source(id)),
        Change::Source { id, every, .. } => {
            let unit = match settings.sources.get(id).map(|s| s.kind) {
                Some(SourceKind::Tasks) => "task min",
                Some(SourceKind::Steps) => "steps",
                _ => "min",
            };
            format!("{} pays every {every} {unit}", source(id))
        }
        Change::AddSource { source: s, id } => format!(
            "New source {}",
            if s.name.is_empty() { id } else { &s.name }
        ),
        Change::DeleteSource(id) => format!("Removed source {}", source(id)),
        Change::SourceApps { id, .. } => format!("{} apps changed", source(id)),
        Change::MaxHeartRate(bpm) => format!("Workout heart rate {}", workout_rate_from_max(*bpm)),
        Change::WorkoutHeartRate(bpm) => format!("Workout heart rate {bpm}"),
        Change::NewBlocklist { list: l, .. } => format!("New blocklist {}", l.name),
        Change::BlocklistOn { id, on } => {
            format!("{} {}", list(id), if *on { "on" } else { "off" })
        }
        Change::BlockApp { list: l, app } => format!(
            "{} {} in {}",
            app.label,
            if app.on { "blocked" } else { "unblocked" },
            list(l)
        ),
        Change::BlockSite { list: l, site } => format!(
            "{} {} in {}",
            site_name(&site.site),
            match (site.allowed, site.on) {
                (false, true) => "blocked",
                (false, false) => "unblocked",
                (true, true) => "allowed",
                (true, false) => "no longer allowed",
            },
            list(l)
        ),
        Change::RemoveApp { list: l, package } => {
            let label = settings
                .blocklists
                .get(l)
                .and_then(|b| b.apps.iter().find(|a| &a.package == package))
                .map_or(package.as_str(), |a| a.label.as_str());
            format!("{label} removed from {}", list(l))
        }
        Change::RemoveSite { list: l, site } => format!("{} removed from {}", site_name(site), list(l)),
        Change::ResetBlocklist(id) => format!("{} reset", list(id)),
        Change::DeleteBlocklist(id) => format!("Deleted blocklist {}", list(id)),
        Change::ReleaseDevice(d) => format!("{d} released"),
        Change::KeepDevice(d) => format!("{d} kept"),
        Change::RenameSource { .. }
        | Change::RenameBlocklist { .. }
        | Change::SourceColor { .. }
        | Change::BlocklistColor { .. } => return None,
    })
}

/// How long an Enforcer can stay silent before the silence is a Gap. It
/// checks in every minute, so this allows for a restart or a short outage.
const GAP_MINUTES: i64 = 10;

/// What Voucher 0.1.43 and older assume when the Workout source has no
/// maximum heart rate.
pub const DEFAULT_MAX_HEART_RATE: u32 = 195;

/// A new Workout source's Workout heart rate: 77% of 195, the old vigorous
/// line, which running clears and a brisk walk doesn't.
pub const DEFAULT_WORKOUT_HEART_RATE: u32 = 150;

/// The Workout heart rate a maximum heart rate implies: its old vigorous
/// line, 77%, rounded to the nearest beat.
pub fn workout_rate_from_max(max: u32) -> u32 {
    (max * 77 + 50) / 100
}

/// `packages` without any that another source already has: one app's or
/// site's time must never earn twice.
fn unclaimed(settings: &Settings, id: &str, packages: Vec<String>) -> Vec<String> {
    packages
        .into_iter()
        .filter(|p| {
            !settings
                .sources
                .iter()
                .any(|(other, s)| other != id && s.packages.contains(p))
        })
        .collect()
}

/// The source an earning counts toward: the one its prefix names
/// (`obsidian:…`), or the Tasks group its service is in (`todoist:…`).
fn group_of<'a>(settings: &'a Settings, task: &'a str) -> Option<&'a str> {
    let prefix = source_of(task);
    if settings.sources.contains_key(prefix) {
        return Some(prefix);
    }
    settings
        .sources
        .iter()
        .find(|(_, s)| s.kind == SourceKind::Tasks && s.packages.iter().any(|p| p == prefix))
        .map(|(id, _)| id.as_str())
}

/// The source an earning came from: the prefix of `todoist:123`.
fn source_of(task: &str) -> &str {
    task.split_once(':').map_or(task, |(source, _)| source)
}

/// Whether two changes set the same thing, so one replaces the other.
fn same_setting(a: &Change, b: &Change) -> bool {
    match (setting_key(a), setting_key(b)) {
        (Some(x), Some(y)) => x == y,
        (None, None) => std::mem::discriminant(a) == std::mem::discriminant(b),
        _ => false,
    }
}

/// Old colors a Ledger may still hold, and the swatch each became: the
/// swatches that moved in the 2026-10 retheme, and the off-palette premade
/// blocklist colors. Mirrors LEGACY in packages/core/src/palette.ts.
const LEGACY_COLORS: [(&str, &str); 16] = [
    ("#aeccfe", "#acd6ff"),
    ("#9890d0", "#f698fe"),
    ("#05736c", "#088988"),
    ("#086e8a", "#1284a0"),
    ("#015189", "#3c7cb5"),
    ("#7a5589", "#8169a9"),
    ("#8e4381", "#9b6090"),
    ("#874c69", "#966973"),
    ("#984b00", "#a5663a"),
    ("#5a6c04", "#737f34"),
    ("#616467", "#75787b"),
    ("#e5609b", "#e6688d"),
    ("#5bc8ff", "#7dd9fb"),
    ("#9be36d", "#c1d58a"),
    ("#c3a6ff", "#b57ae2"),
    ("#7d8cff", "#d26ec1"),
];

/// A saved color as it shows now: the swatch an old one became, or itself.
fn current_color(color: &str) -> Option<&'static str> {
    let lower = color.to_ascii_lowercase();
    LEGACY_COLORS
        .iter()
        .find(|(old, _)| *old == lower)
        .map(|(_, new)| *new)
}

/// Brings saved source and blocklist colors onto the current palette, so
/// every device draws them the same.
fn upgrade_colors(settings: &mut Settings) {
    for source in settings.sources.values_mut() {
        if let Some(new) = source.color.as_deref().and_then(current_color) {
            source.color = Some(new.into());
        }
    }
    for list in settings.blocklists.values_mut() {
        if let Some(new) = current_color(&list.color) {
            list.color = new.into();
        }
    }
}

/// "#rrggbb", the only colour form the apps take.
fn is_hex_color(color: &str) -> bool {
    color.len() == 7 && color.starts_with('#') && color[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// The source a change is about, if it is about one.
fn source_changed(change: &Change) -> Option<&str> {
    match change {
        Change::Source { id, .. }
        | Change::AddSource { id, .. }
        | Change::RenameSource { id, .. }
        | Change::SourceApps { id, .. }
        | Change::SourceColor { id, .. }
        | Change::DeleteSource(id) => Some(id),
        Change::MaxHeartRate(_) | Change::WorkoutHeartRate(_) => Some("workout"),
        _ => None,
    }
}

/// Names the one thing a keyed change sets, such as one app in one blocklist.
fn setting_key(change: &Change) -> Option<String> {
    Some(match change {
        Change::Source { id, .. } | Change::AddSource { id, .. } | Change::DeleteSource(id) => {
            format!("source {id}")
        }
        Change::RenameSource { id, .. } => format!("source-name {id}"),
        Change::SourceApps { id, .. } => format!("source-apps {id}"),
        Change::NewBlocklist { id, .. }
        | Change::ResetBlocklist(id)
        | Change::DeleteBlocklist(id) => format!("list {id}"),
        Change::BlocklistOn { id, .. } => format!("list-on {id}"),
        Change::ReleaseDevice(device) | Change::KeepDevice(device) => format!("device {device}"),
        Change::RenameBlocklist { id, .. } => format!("list-name {id}"),
        Change::SourceColor { id, .. } => format!("source-color {id}"),
        Change::BlocklistColor { id, .. } => format!("list-color {id}"),
        Change::BlockApp { list, app } => format!("app {list} {}", app.package),
        Change::RemoveApp { list, package } => format!("app {list} {package}"),
        Change::BlockSite { list, site } => format!("site {list} {}", site.site),
        Change::RemoveSite { list, site } => format!("site {list} {site}"),
        _ => return None,
    })
}

fn apply_to(settings: &mut Settings, change: Change) {
    match change {
        // A zero-minute Voucher would spend Vouchers for nothing.
        Change::UnlockMinutes(minutes) => settings.unlock_minutes = minutes.max(1),
        Change::BankLimit(limit) => settings.bank_limit = limit,
        Change::Curfew { start, end } => {
            settings.curfew_start = start;
            settings.curfew_end = end;
        }
        Change::DailyGoal(goal) => settings.daily_goal = goal,
        // At none, marking a Day sick would close the Bank (ADR 0025 rejects that).
        Change::SickDayVouchers(most) => settings.sick_day_vouchers = most.max(1),
        Change::EarnInCurfew(on) => settings.earn_in_curfew = on,
        Change::Source { id, on, every } => {
            if let Some(source) = settings.sources.get_mut(&id) {
                source.on = on;
                source.every = every.max(1);
            }
        }
        Change::AddSource { id, mut source } => {
            if !settings.sources.contains_key(&id) {
                source.packages = unclaimed(settings, &id, source.packages);
                upgrade_workout_heart_rate(&mut source);
                settings.sources.insert(id, source);
            }
        }
        Change::RenameSource { id, name } => {
            if let (Some(source), false) = (settings.sources.get_mut(&id), name.trim().is_empty()) {
                source.name = name.trim().to_string();
            }
        }
        Change::DeleteSource(id) => {
            settings.sources.remove(&id);
        }
        // A new blocklist never replaces one with the same id.
        Change::NewBlocklist { id, list } => {
            settings.blocklists.entry(id).or_insert(list);
        }
        Change::BlocklistOn { id, on } => {
            if let Some(list) = settings.blocklists.get_mut(&id) {
                list.on = on;
            }
        }
        Change::RenameBlocklist { id, name } => {
            if let Some(list) = settings.blocklists.get_mut(&id) {
                list.name = name;
            }
        }
        // Anything but "#rrggbb" is ignored, so a bad value can't reach the apps.
        Change::SourceColor { id, color } => {
            if let Some(source) = settings.sources.get_mut(&id) {
                if color.as_deref().is_none_or(is_hex_color) {
                    source.color = color;
                }
            }
        }
        Change::BlocklistColor { id, color } => {
            if let Some(list) = settings.blocklists.get_mut(&id) {
                if is_hex_color(&color) {
                    list.color = color;
                }
            }
        }
        Change::BlockApp { list, app } => {
            if let Some(list) = settings.blocklists.get_mut(&list) {
                match list.apps.iter_mut().find(|a| a.package == app.package) {
                    Some(existing) => existing.on = app.on,
                    None => list.apps.push(app),
                }
            }
        }
        Change::BlockSite { list, site } => {
            if let Some(list) = settings.blocklists.get_mut(&list) {
                match list.sites.iter_mut().find(|s| s.site == site.site) {
                    Some(existing) => existing.on = site.on,
                    None => list.sites.push(site),
                }
            }
        }
        Change::RemoveApp { list, package } => {
            if let Some(list) = settings.blocklists.get_mut(&list) {
                list.apps.retain(|a| a.package != package);
            }
        }
        Change::RemoveSite { list, site } => {
            if let Some(list) = settings.blocklists.get_mut(&list) {
                list.sites.retain(|s| s.site != site);
            }
        }
        Change::ResetBlocklist(id) => {
            if let (Some(list), Some(shipped)) =
                (settings.blocklists.get_mut(&id), premade_blocklist(&id))
            {
                list.apps = shipped.apps;
                list.sites = shipped.sites;
            }
        }
        Change::DeleteBlocklist(id) => {
            settings.blocklists.remove(&id);
        }
        Change::ReleaseDevice(device) => {
            settings.released_devices.insert(device);
        }
        Change::KeepDevice(device) => {
            settings.released_devices.remove(&device);
        }
        Change::SourceApps {
            id,
            packages,
            mut labels,
        } => {
            let packages = unclaimed(settings, &id, packages);
            if let Some(source) = settings.sources.get_mut(&id) {
                // Keep names already known, for members the change didn't name.
                for package in &packages {
                    if let Some(label) = source.labels.get(package) {
                        labels.entry(package.clone()).or_insert(label.clone());
                    }
                }
                labels.retain(|package, _| packages.contains(package));
                source.packages = packages;
                source.labels = labels;
            }
        }
        Change::MaxHeartRate(bpm) => {
            if let Some(workout) = settings.sources.get_mut("workout") {
                workout.workout_heart_rate = Some(workout_rate_from_max(bpm));
            }
        }
        Change::WorkoutHeartRate(bpm) => {
            if let Some(workout) = settings.sources.get_mut("workout") {
                workout.workout_heart_rate = Some(bpm);
            }
        }
    }
}

fn blocked_by(settings: &Settings) -> Blocked {
    let mut apps = std::collections::BTreeSet::new();
    let mut sites = std::collections::BTreeSet::new();
    let mut allowed = std::collections::BTreeSet::new();
    for list in settings.blocklists.values().filter(|l| l.on) {
        apps.extend(list.apps.iter().filter(|a| a.on).map(|a| a.package.clone()));
        for site in list.sites.iter().filter(|s| s.on) {
            match site.allowed {
                // Only a domain can be allowed, never a maintained list.
                true if !site.site.starts_with("list:") => allowed.insert(site.site.clone()),
                true => false,
                false => sites.insert(site.site.clone()),
            };
        }
    }
    // A site one list blocks and another allows stays blocked.
    allowed.retain(|s| !sites.contains(s));
    Blocked {
        apps: apps.into_iter().collect(),
        sites: sites.into_iter().collect(),
        allowed_sites: allowed.into_iter().collect(),
    }
}

/// Redemptions remembered by id, for a device asking again.
const REDEMPTIONS_KEPT: usize = 20;

/// How long after an Unlock ends a tear still carries it on: time to notice
/// that everything locked again and tear another.
const CARRY_ON: SignedDuration = SignedDuration::from_mins(5);

/// How many Days back, besides today, a Completion can still earn.
const EARNING_WINDOW_DAYS: i64 = 2;

/// How many Days back, besides today, the log keeps entries: half a year,
/// so the hour chart and the Log reach as far back as anyone looks for a
/// trend. Day scores (the history grid, Trends) are kept for good.
const LOG_DAYS: i64 = 183;

/// Most stretches or Distraction spans one device can report for a Day.
const MAX_SPANS: usize = 2000;

/// `spans` in order, with overlapping and touching ones joined.
pub(crate) fn merge_spans<T: Ord + Copy>(mut spans: Vec<(T, T)>) -> Vec<(T, T)> {
    spans.sort();
    let mut out: Vec<(T, T)> = Vec::with_capacity(spans.len());
    for (a, b) in spans {
        match out.last_mut() {
            Some(last) if a <= last.1 => last.1 = last.1.max(b),
            _ => out.push((a, b)),
        }
    }
    out
}

/// A Day's timed focus stretches, every device's, oldest first.
fn timed_stretches_of(score: &DayScore) -> Vec<Stretch> {
    let mut all: Vec<Stretch> = score.timed_stretches.values().flatten().cloned().collect();
    all.sort_by_key(|s| s.start);
    all
}

/// A Day's Distraction spans, every device's merged: None unless each device
/// that reported Distraction minutes also sent spans.
fn distraction_spans_of(score: &DayScore) -> Option<Vec<(Timestamp, Timestamp)>> {
    if score.usage.is_empty()
        || score
            .usage
            .keys()
            .any(|device| !score.distraction_spans.contains_key(device))
    {
        return None;
    }
    let all = score
        .usage
        .keys()
        .flat_map(|device| score.distraction_spans[device].iter().copied())
        .collect();
    Some(merge_spans(all))
}

/// A Day's Distraction minutes per app and clock hour, every device's added
/// together; two screens in the same hour still make at most 60 minutes.
fn usage_of(score: &DayScore) -> BTreeMap<String, Vec<u32>> {
    let mut out: BTreeMap<String, Vec<u32>> = BTreeMap::new();
    for apps in score.usage.values() {
        for (app, hours) in apps {
            let sum = out.entry(app.clone()).or_insert_with(|| vec![0; 24]);
            for (total, &m) in sum.iter_mut().zip(hours) {
                *total = (*total + m).min(60);
            }
        }
    }
    out
}

/// The Day a moment belongs to. A Day runs from Curfew's end to the next
/// Curfew's end, so work at 01:00 still counts toward the evening before.
/// Assumes Curfew ends in the morning.
fn day_of(settings: &Settings, at: Timestamp) -> Date {
    let local = at.to_zoned(settings.time_zone.clone()).datetime();
    if local.time() < settings.curfew_end {
        local.date().yesterday().expect("not the year -9999")
    } else {
        local.date()
    }
}

/// When the Day after `day` starts: the next Curfew's end.
fn next_day_start(settings: &Settings, day: Date) -> Timestamp {
    let next = day.tomorrow().expect("not the year 9999");
    moment(&settings.time_zone, next, settings.curfew_end).unwrap_or(Timestamp::MAX)
}

/// The last second of `day`, just before the next Curfew's end.
fn day_end(settings: &Settings, day: Date) -> Timestamp {
    next_day_start(settings, day)
        .checked_sub(SignedDuration::from_secs(1))
        .unwrap_or(Timestamp::MAX)
}

/// Where the local clock hour `at` falls in ends. Counted from `at`, not
/// from midnight, so the hour the clocks go back or skip doesn't shift
/// every hour after it.
pub(crate) fn next_hour(tz: &TimeZone, at: Timestamp) -> Timestamp {
    let local = at.to_zoned(tz.clone());
    let into = i64::from(local.minute()) * 60 + i64::from(local.second());
    Timestamp::from_second(at.as_second() - into + 3600).unwrap_or(Timestamp::MAX)
}

fn days_before(day: Date, days: i64) -> Date {
    day.checked_sub(jiff::Span::new().days(days))
        .expect("not the year -9999")
}

/// Seconds since noon. Curfew is a night window that crosses midnight, so
/// measuring from noon puts its start before its end and makes "earlier" and
/// "later" compare naturally (22:00 is 36000, 06:00 is 64800). Seconds count
/// too, so moving an end by a few seconds still waits. Assumes a Curfew
/// never spans noon.
fn from_noon(time: Time) -> i32 {
    let seconds = (i32::from(time.hour()) * 60 + i32::from(time.minute())) * 60
        + i32::from(time.second());
    (seconds - 12 * 3600).rem_euclid(24 * 3600)
}
