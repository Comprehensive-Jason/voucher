//! A real Ledger on a port and a data folder of its own, over HTTP.

use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::PathBuf,
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

/// A running Ledger, stopped and its data deleted once dropped.
pub struct Running {
    child: Child,
    pub port: u16,
    pub dir: PathBuf,
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// Starts one with this access code, and this `access.coach.code` if any.
pub fn start(code: &str, coach_file: Option<&str>) -> Running {
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let dir = std::env::temp_dir().join(format!("voucher-ledger-test-{port}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("access.code"), code).unwrap();
    if let Some(coach) = coach_file {
        std::fs::write(dir.join("access.coach.code"), coach).unwrap();
    }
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
pub fn send(port: u16, method: &str, path: &str, code: &str, body: &str) -> TcpStream {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(30))).unwrap();
    write!(
        s,
        "{method} {path} HTTP/1.1\r\nHost: localhost\r\nAuthorization: Bearer {code}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    s
}

/// The status code and body of a request's answer.
pub fn read(mut s: TcpStream) -> (u16, String) {
    let mut reply = String::new();
    s.read_to_string(&mut reply).unwrap();
    let status = reply.split(' ').nth(1).unwrap().parse().unwrap();
    let body = reply.split_once("\r\n\r\n").unwrap().1;
    (status, body.to_string())
}
