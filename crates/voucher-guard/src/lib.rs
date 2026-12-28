//! The Windows Enforcer's rules, kept free of Windows calls so they can be
//! tested anywhere. Given the Ledger's latest status, `decide` says whether
//! Distractions are allowed right now; `is_distraction` says whether a
//! running program is one; `policies` says what browser policy to write.

pub mod update;

use ed25519_dalek::VerifyingKey;
use jiff::{Timestamp, civil::Time, tz::TimeZone};
use serde::Serialize;
use serde_json::Value;

/// What the Enforcer should do right now.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Decision {
    /// Distractions are allowed: a genuine Unlock is running outside Curfew,
    /// or this device has been released.
    pub allowed: bool,
    pub curfew: bool,
    pub released: bool,
    /// When the running Unlock ends, in Unix seconds.
    pub unlock_ends_at: Option<i64>,
    /// Blocked program file names, lowercased (`steam.exe`).
    pub programs: Vec<String>,
    /// Names to show for blocked programs, by lowercased file name.
    pub labels: Vec<(String, String)>,
    /// "Games in launchers" is on: programs in game folders are Distractions.
    pub games: bool,
    /// Blocked installed web apps (`pwa:` members), by their browser app id.
    /// They run inside the browser's own process, so the guard can't close
    /// them; Voucher's tray app closes their windows instead.
    pub web_apps: Vec<String>,
    /// Blocked domains; maintained lists arrive already expanded.
    pub sites: Vec<String>,
    /// Allowed sites: domains kept open inside a blocked one, such as
    /// music.youtube.com inside youtube.com. A Ledger older than them sends
    /// none, so everything under a blocked domain stays blocked.
    #[serde(default)]
    pub allowed_sites: Vec<String>,
}

/// Works out the decision from the Ledger's `/status` reply. Anything
/// missing or doubtful decides for blocking.
pub fn decide(status: &Value, key: &VerifyingKey, device: &str, now: Timestamp) -> Decision {
    let settings = &status["settings"];
    let zone = settings["time_zone"]
        .as_str()
        .and_then(|z| TimeZone::get(z).ok())
        .unwrap_or_else(TimeZone::system);
    let time = |field: &str, fallback: Time| {
        settings[field]
            .as_str()
            .and_then(|t| t.parse::<Time>().ok())
            .unwrap_or(fallback)
    };
    let start = time("curfew_start", Time::constant(22, 0, 0, 0));
    let end = time("curfew_end", Time::constant(6, 0, 0, 0));
    let local = now.to_zoned(zone).time();
    // Curfew usually crosses midnight: "after the start or before the end".
    let curfew = if start <= end {
        local >= start && local < end
    } else {
        local >= start || local < end
    };
    let unlock_ends_at = status["unlock"]["wire"]
        .as_str()
        .and_then(|wire| voucher_protocol::verify(wire, key, now.as_second()).ok())
        .map(|unlock| unlock.ends_at);
    let released = settings["released_devices"]
        .as_array()
        .is_some_and(|devices| devices.iter().any(|d| d.as_str() == Some(device)));

    let mut programs = Vec::new();
    let mut web_apps = Vec::new();
    let mut games = false;
    for entry in status["blocked"]["apps"].as_array().into_iter().flatten() {
        match entry.as_str() {
            // "Every game on mobile" (`category:game`) is Android's alone.
            Some("category:launcher-game") => games = true,
            Some(app) => {
                if let Some(program) = app.strip_prefix("win:") {
                    programs.push(program.to_lowercase());
                } else if let Some(id) = app.strip_prefix("pwa:") {
                    web_apps.push(id.to_string());
                }
            }
            None => {}
        }
    }
    let mut labels = Vec::new();
    for list in settings["blocklists"]
        .as_object()
        .into_iter()
        .flat_map(|l| l.values())
    {
        for app in list["apps"].as_array().into_iter().flatten() {
            if let (Some(package), Some(label)) = (app["package"].as_str(), app["label"].as_str())
                && let Some(program) = package.strip_prefix("win:")
            {
                labels.push((program.to_lowercase(), label.to_string()));
            }
        }
    }
    // Only domains: a maintained list (`list:invidious`) arrives with its
    // domains, and YouTube in search results (`search:youtube`) is Android's.
    // A domain may carry a port (`video.example.org:8443`), so only these go.
    let domain = |s: &&str| !s.starts_with("list:") && !s.starts_with("search:");
    let sites = status["blocked"]["sites"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(domain)
        .map(String::from)
        .collect::<Vec<_>>();
    let allowed_sites = status["blocked"]["allowed_sites"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|s| domain(s) && !sites.iter().any(|b| b == s))
        .map(String::from)
        .collect();
    Decision {
        allowed: released || (unlock_ends_at.is_some() && !curfew),
        curfew,
        released,
        unlock_ends_at,
        programs,
        labels,
        games,
        web_apps,
        sites,
        allowed_sites,
    }
}

/// Whether a running program, by its full path, is a Distraction.
pub fn is_distraction(path: &str, decision: &Decision) -> bool {
    let lower = path.to_lowercase().replace('/', "\\");
    let name = lower.rsplit('\\').next().unwrap_or(&lower);
    decision.programs.iter().any(|p| p == name)
        || (decision.games && voucher_protocol::is_game(path))
}

/// The name to show for a blocked program.
pub fn label_for(path: &str, decision: &Decision) -> String {
    let lower = path.to_lowercase().replace('/', "\\");
    let name = lower.rsplit('\\').next().unwrap_or(&lower);
    decision
        .labels
        .iter()
        .find(|(program, _)| program == name)
        .map(|(_, label)| label.clone())
        .unwrap_or_else(|| {
            let original = path.rsplit(['\\', '/']).next().unwrap_or(path);
            original
                .trim_end_matches(".exe")
                .trim_end_matches(".EXE")
                .to_string()
        })
}

/// One registry key under HKEY_LOCAL_MACHINE and the string values it
/// should hold. An empty list means the key should be deleted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Policy {
    pub key: &'static str,
    pub values: Vec<(String, String)>,
}

impl Policy {
    /// The browser that reads this key.
    pub fn browser(&self) -> &'static str {
        let named = [("\\Chrome\\", "Chrome"), ("\\Brave\\", "Brave"), ("\\Edge\\", "Edge")];
        named.iter().find(|(part, _)| self.key.contains(part)).map_or("Firefox", |(_, name)| name)
    }
}

/// Browser policy for the decision: a site blocklist for Chrome, Brave, and
/// Edge (Chromium's URLBlocklist) and Firefox (WebsiteFilter), with the
/// Allowed sites as their exceptions (URLAllowlist, where the more specific
/// entry wins; WebsiteFilter's Exceptions), or none while Distractions are
/// allowed. With YouTube blocked, Readwise Reader's own player stays open.
pub fn policies(decision: &Decision) -> Vec<Policy> {
    let block = !decision.allowed;
    let listed = |domains: &[String]| if block { numbered(domains.iter().cloned()) } else { Vec::new() };
    // Firefox matches URL patterns, so each domain needs both its bare and subdomain forms.
    let patterns = |domains: &[String]| {
        if block {
            numbered(domains.iter().flat_map(|s| [format!("*://{s}/*"), format!("*://*.{s}/*")]))
        } else {
            Vec::new()
        }
    };
    let youtube = decision.sites.iter().any(|s| s == "youtube.com" || s == "www.youtube.com");
    let allowed: Vec<String> =
        decision.allowed_sites.iter().cloned().chain(youtube.then(|| READER_PLAYER.to_string())).collect();
    let mut exceptions = patterns(&decision.allowed_sites);
    if block && youtube {
        exceptions.push(((exceptions.len() + 1).to_string(), READER_PLAYER_PATTERN.to_string()));
    }
    let mut out = Vec::new();
    for (blocklist, allowlist) in CHROMIUM {
        out.push(Policy { key: blocklist, values: listed(&decision.sites) });
        out.push(Policy { key: allowlist, values: listed(&allowed) });
    }
    out.push(Policy {
        key: "SOFTWARE\\Policies\\Mozilla\\Firefox\\WebsiteFilter\\Block",
        values: patterns(&decision.sites),
    });
    out.push(Policy {
        key: "SOFTWARE\\Policies\\Mozilla\\Firefox\\WebsiteFilter\\Exceptions",
        values: exceptions,
    });
    out
}

/// The YouTube player on Readwise Reader's video pages. YouTube's own script
/// puts the page a player is in into the player's address as `origin`, so
/// this opens no other site's players, and not youtube.com itself (ADR 0004).
const READER_PLAYER: &str = "www.youtube.com/embed/?origin=https%3A%2F%2Fread.readwise.io";
/// The same for Firefox, whose patterns match the query as part of the path.
const READER_PLAYER_PATTERN: &str = "*://www.youtube.com/embed/*origin=https%3A%2F%2Fread.readwise.io*";

/// Chrome's, Brave's, and Edge's URLBlocklist and URLAllowlist keys.
const CHROMIUM: [(&str, &str); 3] = [
    (
        "SOFTWARE\\Policies\\Google\\Chrome\\URLBlocklist",
        "SOFTWARE\\Policies\\Google\\Chrome\\URLAllowlist",
    ),
    (
        "SOFTWARE\\Policies\\BraveSoftware\\Brave\\URLBlocklist",
        "SOFTWARE\\Policies\\BraveSoftware\\Brave\\URLAllowlist",
    ),
    (
        "SOFTWARE\\Policies\\Microsoft\\Edge\\URLBlocklist",
        "SOFTWARE\\Policies\\Microsoft\\Edge\\URLAllowlist",
    ),
];

/// Policy lists are registry values named "1", "2", and so on.
fn numbered(items: impl Iterator<Item = String>) -> Vec<(String, String)> {
    items
        .enumerate()
        .map(|(i, item)| ((i + 1).to_string(), item))
        .collect()
}
