//! Updates, decided here and kept free of Windows calls so they can be
//! tested anywhere. The guard reads `latest.json` from the latest GitHub
//! release; `offer` says whether it names a newer installer, and `verify`
//! says whether a downloaded installer may run: it must carry a signature
//! from Voucher's update key, and that signature must name the version
//! offered, so neither GitHub nor anyone between can hand over a different
//! or older build.

use std::time::{Duration, Instant};

use base64::{Engine, engine::general_purpose::STANDARD};
use minisign_verify::{PublicKey, Signature};
use serde_json::Value;

/// The installed version: the app's, which the guard ships with.
pub const VERSION: &str = env!("VOUCHER_VERSION");

/// Where the latest release describes its installer. A test build may
/// point elsewhere (`VOUCHER_UPDATE_FEED` when the guard is compiled).
pub const FEED: &str = match option_env!("VOUCHER_UPDATE_FEED") {
    Some(feed) => feed,
    None => "https://github.com/Comprehensive-Jason/voucher/releases/latest/download/latest.json",
};

/// Voucher's update key, the public half (`dev/release-windows-update.sh`
/// signs with the private half). A test build may carry its own
/// (`VOUCHER_UPDATE_KEY` when the guard is compiled).
pub const KEY: &str = match option_env!("VOUCHER_UPDATE_KEY") {
    Some(key) => key,
    None => {
        "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDdENThGOUUzNDY2ODQ4Q0QKUldUTlNHaEc0L2xZZlMxZ3FYS1NNc1Zodkh3QzhqMWh2Q2RRcWFRY0QrWEM5Q0pQVlczTXBWNWsK"
    }
};

/// A newer Windows installer the latest release offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub version: String,
    pub url: String,
    /// The installer's signature, as `tauri signer sign` writes it (base64).
    pub signature: String,
}

/// Reads `latest.json`: an offer only when it names a Windows installer
/// newer than `current`.
pub fn offer(latest: &Value, current: &str) -> Option<Offer> {
    let version = latest["version"].as_str()?.trim_start_matches('v');
    let windows = &latest["platforms"]["windows-x86_64"];
    if !newer(version, current) {
        return None;
    }
    Some(Offer {
        version: version.to_string(),
        url: windows["url"].as_str()?.to_string(),
        signature: windows["signature"].as_str()?.to_string(),
    })
}

/// Whether `a` is a later `X.Y.Z` than `b`. Anything unreadable isn't.
pub fn newer(a: &str, b: &str) -> bool {
    match (parse(a), parse(b)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

fn parse(version: &str) -> Option<(u64, u64, u64)> {
    let mut parts = version.trim_start_matches('v').split('.');
    let mut next = || parts.next()?.parse::<u64>().ok();
    let version = (next()?, next()?, next()?);
    parts.next().is_none().then_some(version)
}

/// A running copy of the Voucher app, as an update that closes it sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpenApp {
    /// It has a window, or had one in the last minute. In the tray it has none.
    pub window: bool,
    /// Its session is locked, or another account's is in front.
    pub nobody_there: bool,
}

/// What installing an update unasked would interrupt: it closes Voucher and
/// opens it again in the tray.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Interrupts {
    /// Every copy is only in the tray.
    Nothing,
    /// A window left open with nobody there. It may hold a rule half edited,
    /// so only once they've been gone a while.
    LeftOpen,
    /// A window in use. Or Voucher is open nowhere: nobody is signed in, or
    /// someone is just signing in, and Voucher starting under the installer
    /// might not be opened again.
    Someone,
}

pub fn interrupts(open: &[OpenApp]) -> Interrupts {
    if open.is_empty() || open.iter().any(|app| app.window && !app.nobody_there) {
        Interrupts::Someone
    } else if open.iter().any(|app| app.window) {
        Interrupts::LeftOpen
    } else {
        Interrupts::Nothing
    }
}

/// How long a window must have been left open with nobody there.
pub const LEFT: Duration = Duration::from_secs(3600);

/// Says when an update may install unasked, from one look to the next.
#[derive(Default)]
pub struct Patience {
    left_since: Option<Instant>,
}

impl Patience {
    /// Whether it may install now. Asked at every look, so that a window in
    /// use, or closed, starts the wait for one left open over.
    pub fn ready(&mut self, interrupts: Interrupts, now: Instant) -> bool {
        if interrupts != Interrupts::LeftOpen {
            self.left_since = None;
            return interrupts == Interrupts::Nothing;
        }
        now - *self.left_since.get_or_insert(now) >= LEFT
    }
}

/// Whether `version` has had its unasked try, when `last` was the last one
/// tried. An older version has too; a note that can't be read counts for none.
pub fn tried(version: &str, last: &str) -> bool {
    let last = last.trim();
    last == version || newer(last, version)
}

/// Whether the downloaded installer may run: signed with `key` (base64, as
/// `tauri signer generate` writes it), for exactly the offered version.
pub fn verify(installer: &[u8], offer: &Offer, key: &str) -> Result<(), String> {
    let decode = |text: &str| {
        STANDARD
            .decode(text.trim())
            .ok()
            .and_then(|bytes| String::from_utf8(bytes).ok())
    };
    let key = decode(key)
        .and_then(|k| PublicKey::decode(&k).ok())
        .ok_or("the update key is unreadable")?;
    let signature = decode(&offer.signature)
        .and_then(|s| Signature::decode(&s).ok())
        .ok_or("the installer's signature is unreadable")?;
    key.verify(installer, &signature, true)
        .map_err(|_| "the installer isn't signed with Voucher's update key")?;
    // The trusted comment is covered by the signature just checked, so only
    // now can its version be believed.
    let signed = signature
        .trusted_comment()
        .split('\t')
        .find_map(|field| field.strip_prefix("version:"));
    match signed {
        Some(v) if v.trim_start_matches('v') == offer.version => Ok(()),
        _ => Err(format!(
            "the installer was signed for {}, not {}",
            signed.unwrap_or("no version"),
            offer.version
        )),
    }
}
