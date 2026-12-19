//! Requests for the status held open until it changes, so an app hears of a
//! change the moment it happens instead of the next time it asks.

use std::{
    sync::{Condvar, Mutex, MutexGuard},
    time::{Duration, Instant},
};

use tiny_http::Request;

/// The longest a request is held, whatever it asks for.
const LONGEST: Duration = Duration::from_secs(60);
/// The most requests held at once: any more are answered straight away.
const MOST: usize = 64;

struct Waiting {
    request: Request,
    /// The revision it has already seen.
    revision: String,
    /// When it is answered even if nothing has changed.
    until: Instant,
}

struct Inside {
    waiting: Vec<Waiting>,
    /// When a request was last held.
    last: Option<Instant>,
}

pub struct Held {
    inside: Mutex<Inside>,
    woken: Condvar,
}

impl Held {
    pub const fn new() -> Self {
        Held {
            inside: Mutex::new(Inside {
                waiting: Vec::new(),
                last: None,
            }),
            woken: Condvar::new(),
        }
    }

    fn inside(&self) -> MutexGuard<'_, Inside> {
        self.inside.lock().unwrap()
    }

    /// Holds a request until the Ledger moves on from `revision`, or for
    /// `wait`. Gives it back, to be answered now, when too many are held.
    pub fn hold(&self, request: Request, revision: String, wait: Duration) -> Option<Request> {
        let now = Instant::now();
        let mut inside = self.inside();
        inside.last = Some(now);
        if inside.waiting.len() >= MOST {
            return Some(request);
        }
        inside.waiting.push(Waiting {
            request,
            revision,
            until: now + wait.min(LONGEST),
        });
        drop(inside);
        self.woken.notify_one();
        None
    }

    /// Lets go of every request that hasn't seen the Ledger as it is now.
    /// `revision` is only worked out if a request is waiting to know.
    pub fn changed(&self, revision: impl FnOnce() -> String) {
        let mut inside = self.inside();
        if inside.waiting.is_empty() {
            return;
        }
        let revision = revision();
        let now = Instant::now();
        for w in &mut inside.waiting {
            if w.revision != revision {
                w.until = now;
            }
        }
        drop(inside);
        self.woken.notify_one();
    }

    /// Waits for the next requests to answer, and takes them.
    pub fn due(&self) -> Vec<Request> {
        let mut inside = self.inside();
        loop {
            let now = Instant::now();
            let due: Vec<Request> = inside
                .waiting
                .extract_if(.., |w| w.until <= now)
                .map(|w| w.request)
                .collect();
            if !due.is_empty() {
                return due;
            }
            inside = match inside.waiting.iter().map(|w| w.until).min() {
                Some(next) => self.woken.wait_timeout(inside, next - now).unwrap().0,
                None => self.woken.wait(inside).unwrap(),
            };
        }
    }

    /// Whether a request has been held in the last minute: someone has
    /// Voucher, or a phone showing its Bank, in front of them.
    pub fn watched(&self) -> bool {
        self.inside()
            .last
            .is_some_and(|at| at.elapsed() < Duration::from_secs(60))
    }
}
