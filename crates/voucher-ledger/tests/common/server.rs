//! A real Ledger on a port and a data folder of its own, over HTTP.

use std::{
    fs::File,
    io::{Read, Write},
    net::TcpStream,
    path::{Path, PathBuf},
    process::{Child, Command},
    sync::atomic::{AtomicU32, Ordering},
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
    static STARTED: AtomicU32 = AtomicU32::new(0);
    let nth = STARTED.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("voucher-ledger-test-{}-{nth}", std::process::id()));
    // An interrupted run can leave a folder of this name behind.
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("access.code"), code).unwrap();
    if let Some(coach) = coach_file {
        std::fs::write(dir.join("access.coach.code"), coach).unwrap();
    }
    let (child, port) = launch(&dir);
    Running { child, port, dir }
}

impl Running {
    /// Stops it, lets `edit` change its data, and starts it again.
    #[allow(dead_code, reason = "not every test file restarts one")]
    pub fn restart(&mut self, edit: impl FnOnce(&Path)) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        edit(&self.dir);
        (self.child, self.port) = launch(&self.dir);
    }
}

/// Runs a Ledger on this data, and the port it took. It picks its own: a
/// port found free here and let go can still be held for a moment by a
/// process another test is starting, which then gets this Ledger's requests.
fn launch(dir: &Path) -> (Child, u16) {
    let log = dir.join("stderr.log");
    let mut child = Command::new(env!("CARGO_BIN_EXE_voucher-ledger"))
        .env("VOUCHER_DATA_DIR", dir)
        .env("VOUCHER_LISTEN", "127.0.0.1:0")
        .env("VOUCHER_TIME_ZONE", "UTC")
        .env("VOUCHER_POLL_MINUTES", "1000")
        .env_remove("VOUCHER_ACCESS_CODE")
        .env_remove("VOUCHER_COACH_CODE")
        .stderr(File::create(&log).unwrap())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let said = std::fs::read_to_string(&log).unwrap();
        let port = said
            .split_once("listening on 127.0.0.1:")
            .and_then(|(_, rest)| rest.split_once('\n'))
            .map(|(port, _)| port.parse().unwrap());
        if let Some(port) = port {
            return (child, port);
        }
        if Instant::now() > deadline || child.try_wait().unwrap().is_some() {
            let _ = child.kill();
            panic!("the Ledger didn't start: {said}");
        }
        thread::sleep(Duration::from_millis(10));
    }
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
