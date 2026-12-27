//! A small client for the Ledger's HTTP endpoints.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use ed25519_dalek::VerifyingKey;
use jiff::Timestamp;
use serde::Deserialize;

use crate::Today;

pub struct Client {
    base: String,
    key: VerifyingKey,
    agent: ureq::Agent,
    /// "Bearer <code>" when the Ledger has an access code.
    auth: Option<String>,
}

/// The parts of the Ledger's `GET /status` the app reads.
#[derive(Deserialize)]
struct Status {
    bank: u32,
    curfew_active: bool,
    unlock: Option<Redeemed>,
    settings: Settings,
    today: Score,
    /// Minutes a tear could still add before Curfew; older Ledgers omit it.
    #[serde(default)]
    room_before_curfew: Option<u32>,
    /// Differs once anything has changed; older Ledgers omit it.
    #[serde(default)]
    revision: Option<String>,
}

/// The current Day's score.
#[derive(Deserialize)]
struct Score {
    day: String,
    earned: u32,
    goal: u32,
    streak: u32,
    sources: serde_json::Value,
    log: serde_json::Value,
}

#[derive(Deserialize)]
struct Redeemed {
    wire: String,
    /// When this run of stacked Vouchers began, and how many it has torn.
    started_at: Timestamp,
    /// Sent as `tickets`, the old name.
    #[serde(default, rename = "tickets")]
    vouchers: u32,
    /// The reason the last tear kept from the one before; older Ledgers omit it.
    #[serde(default)]
    kept_reason: Option<String>,
}

#[derive(Deserialize)]
struct Settings {
    bank_limit: u32,
    unlock_minutes: u32,
    curfew_start: String,
    curfew_end: String,
    blocklists: std::collections::BTreeMap<String, BlocklistName>,
    #[serde(default)]
    sources: std::collections::BTreeMap<String, SourceColor>,
}

/// A source's chosen colour, if any; the rest of a source the app doesn't need here.
#[derive(Deserialize)]
struct SourceColor {
    #[serde(default)]
    color: Option<String>,
}

#[derive(Deserialize)]
struct BlocklistName {
    name: String,
    on: bool,
}

impl Client {
    /// Asks a Ledger for its public key (`GET /key`).
    pub fn fetch_key(base: &str) -> Result<String, String> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(5)))
            .build()
            .into();
        let text = agent
            .get(format!("{base}/key"))
            .call()
            .map_err(|e| format!("Can't reach a Ledger there: {e}"))?
            .body_mut()
            .read_to_string()
            .map_err(|e| e.to_string())?;
        serde_json::from_str::<String>(&text).map_err(|_| "That address answered, but not like a Ledger.".to_string())
    }

    pub fn new(base: &str, public_key: &str, code: Option<&str>) -> Result<Self, String> {
        if base.is_empty() || public_key.is_empty() {
            return Err("Not connected to a Ledger yet: this build has no Ledger address.".into());
        }
        let bytes: [u8; 32] = URL_SAFE_NO_PAD
            .decode(public_key)
            .map_err(|e| format!("public key: {e}"))?
            .try_into()
            .map_err(|_| "public key is not 32 bytes".to_string())?;
        let key = VerifyingKey::from_bytes(&bytes).map_err(|e| format!("public key: {e}"))?;
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(5)))
            .build()
            .into();
        Ok(Client {
            base: base.trim_end_matches('/').to_string(),
            key,
            agent,
            auth: code.filter(|c| !c.is_empty()).map(|c| format!("Bearer {}", c.trim())),
        })
    }

    fn get(&self, path: &str) -> ureq::RequestBuilder<ureq::typestate::WithoutBody> {
        let request = self.agent.get(format!("{}{path}", self.base));
        match &self.auth {
            Some(auth) => request.header("Authorization", auth),
            None => request,
        }
    }

    fn post(&self, path: &str) -> ureq::RequestBuilder<ureq::typestate::WithBody> {
        let request = self.agent.post(format!("{}{path}", self.base));
        match &self.auth {
            Some(auth) => request.header("Authorization", auth),
            None => request,
        }
    }

    /// Today as it is now or, with the `revision` last seen, as soon as the
    /// Ledger moves on from it, or in 25 seconds if it doesn't.
    pub fn today(&self, revision: Option<&str>) -> Result<Today, String> {
        let request = match revision {
            None => self.get("/status"),
            Some(seen) => self
                .get(&format!("/status?revision={seen}&wait=25"))
                .config()
                .timeout_global(Some(Duration::from_secs(35)))
                .build(),
        };
        let body = request
            .call()
            .map_err(|e| match e {
                ureq::Error::StatusCode(401) => "The Ledger wants its access code: reconnect in Setup.".to_string(),
                e => format!("Can't reach the Ledger: {e}"),
            })?
            .body_mut()
            .read_to_string()
            .map_err(|e| e.to_string())?;
        let status: Status = serde_json::from_str(&body).map_err(|e| format!("Unexpected Ledger reply: {e}"))?;
        let now = Timestamp::now().as_second();
        // Trust an Unlock only if its signature is the Ledger's and it hasn't ended.
        let unlock = status
            .unlock
            .and_then(|u| Some((voucher_protocol::verify(&u.wire, &self.key, now).ok()?, u)));
        let unlock_ends_at = unlock.as_ref().map(|(verified, _)| verified.ends_at);
        Ok(Today {
            bank: status.bank,
            bank_limit: status.settings.bank_limit,
            unlock_minutes: status.settings.unlock_minutes,
            unlock_ends_at,
            curfew_active: status.curfew_active,
            curfew_start: hhmm(&status.settings.curfew_start),
            curfew_end: hhmm(&status.settings.curfew_end),
            day: status.today.day,
            goal_done: status.today.earned,
            goal_target: status.today.goal,
            streak_days: status.today.streak,
            sources: status.today.sources,
            log: status.today.log,
            unlock_started_at: unlock.as_ref().map(|(_, u)| u.started_at.as_second()),
            unlock_vouchers: unlock.as_ref().map_or(0, |(_, u)| u.vouchers),
            kept_reason: unlock.and_then(|(_, u)| u.kept_reason),
            curfew_room_minutes: status.room_before_curfew,
            source_colors: status
                .settings
                .sources
                .iter()
                .filter_map(|(id, s)| Some((id.clone(), s.color.clone()?)))
                .collect(),
            blocklists: status
                .settings
                .blocklists
                .into_values()
                .filter(|l| l.on)
                .map(|l| l.name)
                .collect(),
            revision: status.revision,
        })
    }

    /// Sends any other request to the Ledger and returns its JSON reply. Used
    /// for reads and setting changes, where there is no Unlock to verify.
    pub fn call(&self, method: &str, path: &str, body: Option<&str>) -> Result<serde_json::Value, String> {
        let reply = match (method, body) {
            ("GET", _) => self.get(path).call(),
            ("POST", Some(body)) => self.post(path).header("Content-Type", "application/json").send(body),
            ("POST", None) => self.post(path).send_empty(),
            _ => return Err(format!("unsupported method {method}")),
        };
        let text = reply
            .map_err(|e| match e {
                ureq::Error::StatusCode(401) => "The Ledger wants its access code: reconnect in Setup.".to_string(),
                ureq::Error::StatusCode(code) => format!("The Ledger refused this ({code})"),
                e => format!("Can't reach the Ledger: {e}"),
            })?
            .body_mut()
            .read_to_string()
            .map_err(|e| e.to_string())?;
        // Exports such as `/export/days.csv` come back as one string.
        if path.split('?').next().is_some_and(|p| p.ends_with(".csv")) {
            return Ok(serde_json::Value::String(text));
        }
        serde_json::from_str(&text).map_err(|e| format!("Unexpected Ledger reply: {e}"))
    }

    /// Tears `count` Vouchers in one go: all of them, or none if the Bank is short.
    /// A tear whose answer never came keeps its id for two minutes, so
    /// tearing again then can't spend a second Voucher if the first went through.
    /// Android tears through Kotlin instead (`tear` in lib.rs).
    #[cfg_attr(target_os = "android", allow(dead_code))]
    pub fn redeem(&self, count: u32) -> Result<(), String> {
        static UNANSWERED: Mutex<Option<(String, u32, Instant)>> = Mutex::new(None);
        let mut unanswered = UNANSWERED.lock().unwrap_or_else(|e| e.into_inner());
        let (id, since) = match unanswered.take() {
            Some((id, n, since)) if n == count && since.elapsed() < Duration::from_secs(120) => {
                (id, since)
            }
            _ => (tear_id(), Instant::now()),
        };
        let reply = self.post(&format!("/redeem?count={count}&id={id}")).send_empty();
        let refused = matches!(reply, Err(ureq::Error::StatusCode(code)) if code < 500);
        if reply.is_err() && !refused {
            *unanswered = Some((id, count, since));
        }
        let mut response = reply.map_err(|e| match e {
            ureq::Error::StatusCode(409) => "Refused by the Ledger".to_string(),
            e => format!("Can't reach the Ledger: {e}"),
        })?;
        let _ = response.body_mut().read_to_string();
        Ok(())
    }

    /// Tears `count` Vouchers, then reads Today again. None when the tear went
    /// through but that read didn't: the tear still counts, so the app mustn't
    /// say it failed and invite a second one.
    #[cfg_attr(target_os = "android", allow(dead_code))]
    pub fn tear(&self, count: u32) -> Result<Option<Today>, String> {
        self.redeem(count)?;
        Ok(self.today(None).ok())
    }
}

/// An id for one tear: the time to the nanosecond and this process, which
/// no other tear from this PC shares.
#[cfg_attr(target_os = "android", allow(dead_code))]
fn tear_id() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    format!("pc-{}-{nanos}", std::process::id())
}

/// "22:00:00" to "22:00".
fn hhmm(time: &str) -> String {
    time.get(..5).unwrap_or(time).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    /// A Ledger that answers each request with the next of `statuses`, then
    /// closes the connection.
    fn ledger(statuses: &'static [u16]) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for status in statuses {
                let (mut stream, _) = listener.accept().unwrap();
                let mut request = Vec::new();
                let mut buf = [0; 1024];
                while !request.windows(4).any(|w| w == b"\r\n\r\n") {
                    let n = stream.read(&mut buf).unwrap();
                    if n == 0 { break; }
                    request.extend_from_slice(&buf[..n]);
                }
                let reply = format!("HTTP/1.1 {status} X\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}");
                stream.write_all(reply.as_bytes()).unwrap();
            }
        });
        base
    }

    fn client(base: &str) -> Client {
        let key = ed25519_dalek::SigningKey::from_bytes(&[7; 32]).verifying_key();
        Client::new(base, &URL_SAFE_NO_PAD.encode(key.as_bytes()), None).unwrap()
    }

    #[test]
    fn a_tear_that_lands_counts_even_if_the_read_after_it_fails() {
        assert!(matches!(client(&ledger(&[200, 500])).tear(1), Ok(None)));
    }

    #[test]
    fn a_refused_tear_is_an_error() {
        assert_eq!(client(&ledger(&[409])).tear(1).err().as_deref(), Some("Refused by the Ledger"));
    }
}
