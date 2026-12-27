//! `GET /status?revision=&wait=`: no answer until something changes.

use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::PathBuf,
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

struct Running {
    child: Child,
    port: u16,
    dir: PathBuf,
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn start() -> Running {
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let dir =
        std::env::temp_dir().join(format!("voucher-ledger-held-{port}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("access.code"), "code").unwrap();
    let child = Command::new(env!("CARGO_BIN_EXE_voucher-ledger"))
        .env("VOUCHER_DATA_DIR", &dir)
        .env("VOUCHER_LISTEN", format!("127.0.0.1:{port}"))
        .env("VOUCHER_TIME_ZONE", "UTC")
        .env("VOUCHER_POLL_MINUTES", "1000")
        .env_remove("VOUCHER_ACCESS_CODE")
        .env_remove("VOUCHER_COACH_CODE")
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let running = Running { child, port, dir };
    let deadline = Instant::now() + Duration::from_secs(20);
    while TcpStream::connect(("127.0.0.1", port)).is_err() {
        assert!(Instant::now() < deadline, "the Ledger didn't start");
        thread::sleep(Duration::from_millis(50));
    }
    running
}

/// Sends a request, to be read later.
fn send(port: u16, method: &str, path: &str, body: &str) -> TcpStream {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
    write!(
        s,
        "{method} {path} HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer code\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    s
}

/// The status code and body of a request's answer.
fn read(mut s: TcpStream) -> (u16, String) {
    let mut reply = String::new();
    s.read_to_string(&mut reply).unwrap();
    let status = reply.split(' ').nth(1).unwrap().parse().unwrap();
    let body = reply.split_once("\r\n\r\n").unwrap().1;
    (status, body.to_string())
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
    assert!(answered.duration_since(changed) < Duration::from_secs(1));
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
    assert!(began.elapsed() < Duration::from_secs(3));
}

#[test]
fn with_no_change_a_held_request_is_answered_once_its_wait_is_up() {
    let ledger = start();
    let seen = status(ledger.port);

    let began = Instant::now();
    let held = hold(ledger.port, &seen, 2);
    // Others are answered meanwhile, and a check-in changes nothing anyone is shown.
    thread::sleep(Duration::from_millis(300));
    assert_eq!(
        read(send(ledger.port, "POST", "/check-in?device=phone", "")).0,
        200
    );
    assert_eq!(status(ledger.port), seen);
    assert!(began.elapsed() < Duration::from_secs(1));

    assert_eq!(revision(held), seen);
    assert!(began.elapsed() >= Duration::from_secs(2));
}

#[test]
fn a_request_that_is_behind_is_answered_now() {
    let ledger = start();
    let seen = status(ledger.port);
    marker(ledger.port);

    let began = Instant::now();
    assert_ne!(revision(hold(ledger.port, &seen, 20)), seen);
    assert!(began.elapsed() < Duration::from_secs(1));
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
