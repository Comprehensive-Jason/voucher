//! Installing updates, on Windows. The guard runs as SYSTEM, so it can
//! install an update without asking anyone for an administrator's password:
//! a standard account gets updates too. That is also why it trusts nothing
//! but the installer's signature (`voucher_guard::update`).
//!
//! It looks for a newer release when it starts and every hour, and installs
//! it by itself once that interrupts nobody
//! (`voucher_guard::update::interrupts`). It tries each version once: an
//! installer that fails would otherwise close Voucher again and again. Until
//! it's installed, `GET /state` reports it, the app's tray pop-up offers it,
//! and `POST /update` installs it at once. `POST /check` looks at once, for
//! someone who knows a release is out and doesn't want to wait for the hour.
//!
//! The installer is downloaded into the install folder, which only
//! administrators can change, checked, and then run in update mode. That
//! stops this guard (the installer's pre-install step), so before starting it
//! the guard closes the Voucher app in every session and notes which ones;
//! the new guard opens it there again.

use std::{
    fs,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, Instant},
};

use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use voucher_guard::update::{self, Interrupts, Offer};

use crate::{State, data_dir, windows};

const EVERY: Duration = Duration::from_secs(3600);
/// After a failed check, such as at boot before the network is up.
const RETRY: Duration = Duration::from_secs(5 * 60);
/// How often to see whether a waiting update can install unasked.
const LOOK: Duration = Duration::from_secs(30);
/// How long a window must have been left open with nobody there.
const LEFT: Duration = Duration::from_secs(3600);
/// The last version installed without being asked, whether or not it worked.
const TRIED: &str = "tried-update.txt";
/// Sessions the app was closed in for an update, for the next guard.
const REOPEN: &str = "reopen.json";
/// Detached from the guard, which the installer stops partway through.
const DETACHED_PROCESS: u32 = 0x0000_0008;
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

/// One download and installer at a time. Someone who presses the button while
/// an unasked update downloads waits for it: once that one sees Voucher open
/// and stops, theirs installs.
static INSTALLING: Mutex<()> = Mutex::new(());

fn one_at_a_time() -> MutexGuard<'static, ()> {
    INSTALLING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// HTTPS through Windows' own TLS and certificate store.
fn agent(timeout: Duration) -> ureq::Agent {
    let tls = TlsConfig::builder()
        .provider(TlsProvider::NativeTls)
        .root_certs(RootCerts::PlatformVerifier)
        .build();
    ureq::Agent::config_builder()
        .timeout_global(Some(timeout))
        .tls_config(tls)
        .build()
        .into()
}

/// The newer release, if the latest one is newer than this guard.
fn check() -> Result<Option<Offer>, String> {
    let text = agent(Duration::from_secs(30))
        .get(update::FEED)
        .call()
        .and_then(|mut r| r.body_mut().read_to_string())
        .map_err(|e| format!("couldn't reach the release ({e})"))?;
    let latest =
        serde_json::from_str(&text).map_err(|_| "the release's latest.json is unreadable")?;
    Ok(update::offer(&latest, update::VERSION))
}

/// Opens the app again where an update closed it, then keeps `state`
/// telling the app whether a newer release is out, and installs it once that
/// interrupts nobody.
pub fn start(state: Arc<Mutex<State>>) {
    reopen_app();
    thread::spawn(move || {
        let mut next_check = Instant::now();
        let mut next_try = Instant::now();
        let mut left_since = None;
        loop {
            if Instant::now() >= next_check {
                let wait = match check() {
                    Ok(found) => {
                        state.lock().unwrap().update = found.map(|o| o.version);
                        EVERY
                    }
                    Err(_) => RETRY,
                };
                next_check = Instant::now() + wait;
            }
            let waiting = state.lock().unwrap().update.clone();
            let now = Instant::now();
            let ready = match waiting {
                Some(version) if !tried(&version) => {
                    match update::interrupts(&windows::open_apps()) {
                        Interrupts::Nothing => true,
                        Interrupts::LeftOpen => now - *left_since.get_or_insert(now) >= LEFT,
                        Interrupts::Someone => {
                            left_since = None;
                            false
                        }
                    }
                }
                _ => {
                    left_since = None;
                    false
                }
            };
            if ready
                && now >= next_try
                && let Err(e) = install_unasked(&state)
            {
                eprintln!("voucher-guard: the update didn't install: {e}");
                // Such as a download that failed: not again every LOOK.
                next_try = Instant::now() + EVERY;
            }
            thread::sleep(LOOK);
        }
    });
}

fn tried(version: &str) -> bool {
    fs::read_to_string(data_dir().join(TRIED)).is_ok_and(|last| last.trim() == version)
}

/// Downloads and checks the newer installer, then runs it, unless someone
/// opened Voucher meanwhile; then it waits for the next look.
fn install_unasked(state: &Mutex<State>) -> Result<(), String> {
    let _one = one_at_a_time();
    // The release may have changed since the hourly check. The version kept
    // in `state` must be the one tried, or a failure would be tried again.
    let found = check()?;
    state.lock().unwrap().update = found.as_ref().map(|o| o.version.clone());
    let Some(offer) = found.filter(|o| !tried(&o.version)) else {
        return Ok(());
    };
    let installer = download(&offer)?;
    if update::interrupts(&windows::open_apps()) == Interrupts::Someone {
        return Ok(());
    }
    // Noted first, since the installer stops this guard. If it can't be, the
    // update waits for the button rather than risk a loop.
    fs::write(data_dir().join(TRIED), &offer.version)
        .map_err(|e| format!("couldn't note the try ({e})"))?;
    run(&installer);
    Ok(())
}

/// `POST /check`: looks for a newer release now and answers with this
/// version and the newer one, or null when this is the latest. A failed
/// look leaves what the hourly check found and answers with the reason.
pub fn check_now(request: tiny_http::Request, state: Arc<Mutex<State>>) {
    match check() {
        Ok(found) => {
            let newer = found.map(|o| o.version);
            state.lock().unwrap().update = newer.clone();
            let body = serde_json::json!({ "current": update::VERSION, "update": newer });
            crate::respond(request, 200, body.to_string());
        }
        Err(e) => crate::respond(request, 502, serde_json::to_string(&e).unwrap()),
    }
}

fn reopen_app() {
    let marker = data_dir().join(REOPEN);
    let Ok(text) = fs::read_to_string(&marker) else {
        return;
    };
    let _ = fs::remove_file(&marker);
    windows::open_app(&serde_json::from_str::<Vec<u32>>(&text).unwrap_or_default());
}

/// `POST /update`: downloads and checks the newer installer, answers, and
/// then runs it. Any failure before the installer starts is the answer.
pub fn install(request: tiny_http::Request) {
    let _one = one_at_a_time();
    let newest = check().and_then(|found| found.ok_or("Voucher is up to date".into()));
    match newest.and_then(|offer| download(&offer)) {
        Ok(installer) => {
            crate::respond(request, 200, "\"updating\"".into());
            run(&installer);
        }
        Err(e) => crate::respond(request, 502, serde_json::to_string(&e).unwrap()),
    }
}

/// The offered installer, checked and saved.
fn download(offer: &Offer) -> Result<PathBuf, String> {
    let installer = agent(Duration::from_secs(600))
        .get(&offer.url)
        .call()
        .and_then(|mut r| r.body_mut().with_config().limit(500 << 20).read_to_vec())
        .map_err(|e| format!("couldn't download the update ({e})"))?;
    update::verify(&installer, offer, update::KEY)?;
    // In the guard's folder, inside the install folder, so a real uninstall
    // removes it with the rest. A fresh folder each time, which also clears
    // earlier installers.
    let folder = data_dir().join("updates");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    // The version passed `offer`, so it's only digits and dots.
    let path = folder.join(format!("Voucher_{}_x64-setup.exe", offer.version));
    fs::write(&path, &installer).map_err(|e| format!("couldn't save the update ({e})"))?;
    Ok(path)
}

/// Closes the app, then starts the installer on its own. If the installer
/// ends while this guard still runs, it failed before replacing anything,
/// so the app is opened again here instead.
fn run(installer: &Path) {
    let sessions = windows::close_app();
    let _ = fs::write(
        data_dir().join(REOPEN),
        serde_json::to_string(&sessions).unwrap(),
    );
    let started = Command::new(installer)
        .args(["/S", "/UPDATE"])
        .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)
        .spawn();
    if let Ok(mut child) = started {
        let _ = child.wait();
    }
    reopen_app();
}

#[cfg(test)]
mod tests {
    /// The guard reaches GitHub over HTTPS with Windows' own TLS; the
    /// workflow's update test uses plain HTTP, so this covers the TLS wiring.
    #[test]
    fn reaches_github_over_https() {
        let reply = super::agent(std::time::Duration::from_secs(30))
            .get("https://github.com/")
            .call();
        assert!(reply.is_ok(), "{reply:?}");
    }
}
