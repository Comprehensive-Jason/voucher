//! `GET /status?revision=&wait=`: no answer until something changes.

use std::{
    net::TcpStream,
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

mod common;
use common::server::{self, Running, read};

fn start() -> Running {
    server::start("code", None)
}

fn send(port: u16, method: &str, path: &str, body: &str) -> TcpStream {
    server::send(port, method, path, "code", body)
}

/// The revision in the answer to a status request.
fn revision(s: TcpStream) -> String {
    let (status, body) = read(s);
    assert_eq!(status, 200);
    let status: serde_json::Value = serde_json::from_str(&body).unwrap();
    status["revision"].as_str().unwrap().to_string()
}

fn status(port: u16) -> String {
    revision(send(port, "GET", "/status", ""))
}

fn hold(port: u16, seen: &str, seconds: u32) -> TcpStream {
    let path = format!("/status?revision={seen}&wait={seconds}");
    send(port, "GET", &path, "")
}

/// Answered without being held, even on a busy machine: far under the 20
/// seconds these requests offer to wait.
const AT_ONCE: Duration = Duration::from_secs(8);

fn marker(port: u16) {
    assert_eq!(
        read(send(port, "POST", "/marker", r#"{"text":"x"}"#)).0,
        200
    );
}

#[test]
fn a_change_answers_a_held_request_at_once() {
    let ledger = start();
    let seen = status(ledger.port);

    let holding = thread::spawn({
        let held = hold(ledger.port, &seen, 20);
        move || (revision(held), Instant::now())
    });
    thread::sleep(Duration::from_millis(700));
    assert!(!holding.is_finished(), "nothing has changed yet");
    marker(ledger.port);
    let changed = Instant::now();
    let (now, answered) = holding.join().unwrap();

    assert_ne!(now, seen);
    assert!(answered.duration_since(changed) < AT_ONCE);
    assert_eq!(status(ledger.port), now);
}

#[test]
fn every_held_request_hears_of_it() {
    let ledger = start();
    let seen = status(ledger.port);
    let held: Vec<_> = (0..20).map(|_| hold(ledger.port, &seen, 20)).collect();
    thread::sleep(Duration::from_millis(500));

    let began = Instant::now();
    marker(ledger.port);

    for h in held {
        assert_ne!(revision(h), seen);
    }
    assert!(began.elapsed() < AT_ONCE);
}

#[test]
fn with_no_change_a_held_request_is_answered_once_its_wait_is_up() {
    let ledger = start();
    let seen = status(ledger.port);

    let began = Instant::now();
    let held = hold(ledger.port, &seen, 4);
    // Others are answered meanwhile, and a check-in changes nothing anyone is shown.
    thread::sleep(Duration::from_millis(300));
    assert_eq!(
        read(send(ledger.port, "POST", "/check-in?device=phone", "")).0,
        200
    );
    assert_eq!(status(ledger.port), seen);
    assert!(began.elapsed() < Duration::from_secs(4), "it was still held");

    assert_eq!(revision(held), seen);
    assert!(began.elapsed() >= Duration::from_secs(4));
}

#[test]
fn a_request_that_is_behind_is_answered_now() {
    let ledger = start();
    let seen = status(ledger.port);
    marker(ledger.port);

    let began = Instant::now();
    assert_ne!(revision(hold(ledger.port, &seen, 20)), seen);
    assert!(began.elapsed() < AT_ONCE);
}

#[test]
fn one_that_hangs_up_is_no_trouble() {
    let ledger = start();
    let seen = status(ledger.port);
    for _ in 0..100 {
        drop(hold(ledger.port, &seen, 1));
    }
    marker(ledger.port);
    thread::sleep(Duration::from_millis(1500));
    assert_ne!(status(ledger.port), seen);
}

/// When `state.json` was last replaced.
fn written(ledger: &Running) -> std::time::SystemTime {
    std::fs::metadata(ledger.dir.join("state.json"))
        .unwrap()
        .modified()
        .unwrap()
}

#[test]
fn asking_writes_nothing_and_a_change_is_saved() {
    let ledger = start();
    status(ledger.port);
    let before = written(&ledger);
    thread::sleep(Duration::from_millis(50));

    for _ in 0..5 {
        status(ledger.port);
    }
    assert_eq!(read(send(ledger.port, "GET", "/history", "")).0, 200);
    assert_eq!(written(&ledger), before, "nothing changed");

    marker(ledger.port);
    assert_ne!(written(&ledger), before);
    let saved = std::fs::read_to_string(ledger.dir.join("state.json")).unwrap();
    assert!(saved.contains(r#""text": "x""#), "the Marker is saved");
}

#[test]
fn a_second_ledger_on_the_same_data_stops_before_writing() {
    let ledger = start();
    status(ledger.port);
    let before = written(&ledger);
    thread::sleep(Duration::from_millis(50));

    let second = Command::new(env!("CARGO_BIN_EXE_voucher-ledger"))
        .env("VOUCHER_DATA_DIR", &ledger.dir)
        .env("VOUCHER_LISTEN", format!("127.0.0.1:{}", ledger.port))
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert!(!second.success(), "the port is taken");
    assert_eq!(written(&ledger), before);
}

#[test]
fn a_change_that_came_due_is_saved_though_no_device_asks_and_the_check_fails() {
    let mut ledger = start();
    let state = |dir: &Path| -> serde_json::Value {
        serde_json::from_str(&std::fs::read_to_string(dir.join("state.json")).unwrap()).unwrap()
    };
    assert_ne!(state(&ledger.dir)["settings"]["bank_limit"], 7);
    ledger.restart(|dir| {
        let mut saved = state(dir);
        saved["pending"] = serde_json::json!([[{ "BankLimit": 7 }, "2026-01-01T00:00:00Z"]]);
        std::fs::write(dir.join("state.json"), saved.to_string()).unwrap();
    });

    // Neither service is connected, so every check here fails.
    let deadline = Instant::now() + Duration::from_secs(10);
    while state(&ledger.dir)["settings"]["bank_limit"] != 7 {
        assert!(Instant::now() < deadline, "the change that came due wasn't saved");
        thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(state(&ledger.dir)["pending"], serde_json::json!([]));
}
