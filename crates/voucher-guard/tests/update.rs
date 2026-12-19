use std::time::{Duration, Instant};

use serde_json::json;
use voucher_guard::update::{LEFT, Offer, OpenApp, Patience, newer, offer, tried, verify};

/// A throwaway key, and a file it signed with `tauri signer sign --app-version 1.2.3`.
const KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDI3QTE0REYyREFGN0M4OTIKUldTU3lQZmE4azJoSjVPeTNXQjdoUm1XL3ZGTnRNcmVoYVAzV3hZVkozRyt2aWVMK0xORS9rU0gK";
const INSTALLER: &[u8] = b"a stand-in for a Voucher installer\n";
const SIGNATURE: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkKUlVTU3lQZmE4azJoSjFVMVZuVUU1dkx2V1MzajlTUFVBM2ZsTENLV3d1UUQ3Si81OTlielFkZ3VLcmhCVmdwcnJCZFRicm5IVnFndjFzcVo1ZVNEOFp5TjJlWXFNOEZ6SHdNPQp0cnVzdGVkIGNvbW1lbnQ6IHRpbWVzdGFtcDoxNzk2MjkxMzA4CWZpbGU6aW5zdGFsbGVyLmJpbgl2ZXJzaW9uOjEuMi4zCnJGc0tGZWdmbXVUZXB1amxrRkttNGNva3VMZE1BVUN0Yzh6REluRWFqNGsyT3phU293VU1GVXJ1TVQ0LzNHSk1RRFNqT0FNUzJnTHNVeHV4VGdmbURBPT0K";

fn offered(version: &str) -> Offer {
    Offer {
        version: version.into(),
        url: "https://example.invalid/setup.exe".into(),
        signature: SIGNATURE.into(),
    }
}

#[test]
fn a_signed_installer_for_the_offered_version_may_run() {
    assert_eq!(verify(INSTALLER, &offered("1.2.3"), KEY), Ok(()));
}

#[test]
fn a_changed_installer_is_refused() {
    let mut tampered = INSTALLER.to_vec();
    tampered[0] ^= 1;
    assert!(verify(&tampered, &offered("1.2.3"), KEY).is_err());
}

#[test]
fn an_installer_offered_as_another_version_is_refused() {
    // An older build's genuine signature can't be passed off as a newer release.
    let error = verify(INSTALLER, &offered("9.0.0"), KEY).unwrap_err();
    assert!(error.contains("signed for 1.2.3"), "{error}");
}

#[test]
fn another_key_is_refused() {
    assert!(verify(INSTALLER, &offered("1.2.3"), voucher_guard::update::KEY).is_err());
}

#[test]
fn only_a_newer_release_is_offered() {
    let latest = |version: &str| {
        json!({
            "version": version,
            "platforms": { "windows-x86_64": { "url": "https://example.invalid/setup.exe", "signature": SIGNATURE } }
        })
    };
    assert_eq!(offer(&latest("0.1.1"), "0.1.0"), Some(offered("0.1.1")));
    assert_eq!(
        offer(&latest("v0.2.0"), "0.1.9").map(|o| o.version),
        Some("0.2.0".into())
    );
    assert_eq!(offer(&latest("0.1.0"), "0.1.0"), None);
    assert_eq!(offer(&latest("0.0.9"), "0.1.0"), None);
    assert_eq!(
        offer(&json!({ "version": "0.2.0", "platforms": {} }), "0.1.0"),
        None
    );
}

#[test]
fn versions_compare_by_number() {
    assert!(newer("0.10.0", "0.9.9"));
    assert!(newer("1.0.0", "0.99.99"));
    assert!(!newer("0.1.0", "0.1.0"));
    assert!(!newer("0.1", "0.0.1"));
    assert!(!newer("0.1.0-beta", "0.0.1"));
    assert!(!newer("0.1.0.1", "0.0.1"));
}

fn app(session: u32, window: bool, nobody_there: bool) -> OpenApp {
    OpenApp { session, window, nobody_there }
}
fn in_tray(session: u32) -> OpenApp {
    app(session, false, false)
}
fn in_use(session: u32) -> OpenApp {
    app(session, true, false)
}
fn left_open(session: u32) -> OpenApp {
    app(session, true, true)
}

#[test]
fn an_update_installs_unasked_while_voucher_is_only_in_the_tray() {
    let ready = |open: &[OpenApp]| Patience::default().ready(open, Instant::now());
    assert!(ready(&[in_tray(1)]));
    assert!(!ready(&[in_use(1)]));
    assert!(!ready(&[left_open(1)]));
    // Every account's Voucher is closed, so every one of them counts.
    assert!(!ready(&[in_tray(1), in_use(2)]));
    // Nobody is signed in yet, or someone is just signing in.
    assert!(!ready(&[]));
}

#[test]
fn a_window_left_open_holds_an_update_for_an_hour_without_a_break() {
    let began = Instant::now();
    let at = |minutes: u64| began + Duration::from_secs(minutes * 60);
    let mut patience = Patience::default();
    assert!(!patience.ready(&[left_open(1)], at(0)));
    assert!(!patience.ready(&[left_open(1)], at(59)));
    // Back for a moment: the hour starts over.
    assert!(!patience.ready(&[in_use(1)], at(60)));
    assert!(!patience.ready(&[left_open(1)], at(61)));
    assert!(!patience.ready(&[left_open(1)], at(120)));
    assert!(patience.ready(&[left_open(1)], at(61) + LEFT));
    // Another account's window, left open since, has an hour of its own.
    assert!(!patience.ready(&[left_open(1), left_open(2)], at(122)));
    assert!(!patience.ready(&[left_open(1), in_use(2)], at(150)));
    assert!(!patience.ready(&[left_open(1), left_open(2)], at(182)));
    assert!(patience.ready(&[left_open(1), left_open(2)], at(242)));
    // In the tray it needn't wait, but a window opened and left while the
    // update downloads does, whatever was left open before.
    assert!(patience.ready(&[in_tray(1)], at(250)));
    assert!(!patience.ready(&[left_open(1)], at(251)));
}

#[test]
fn each_version_is_tried_unasked_once() {
    assert!(tried("0.1.25", "0.1.25\n"));
    assert!(tried("0.1.25", "0.1.26"));
    assert!(!tried("0.1.26", "0.1.25"));
    // Cut off as it was written.
    assert!(!tried("0.1.25", ""));
    assert!(!tried("0.1.25", "0.1."));
}
