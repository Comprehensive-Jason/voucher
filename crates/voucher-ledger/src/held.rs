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

/// How long after a request was last held someone still counts as watching.
const WATCHED_FOR: Duration = Duration::from_secs(60);

pub struct Held {
    inside: Mutex<Inside>,
    woken: Condvar,
    /// Woken whenever a request is held, for those waiting for someone to watch.
    watching: Condvar,
}

impl Held {
    pub const fn new() -> Self {
        Held {
            inside: Mutex::new(Inside {
                waiting: Vec::new(),
                last: None,
            }),
            woken: Condvar::new(),
            watching: Condvar::new(),
        }
    }

    fn inside(&self) -> MutexGuard<'_, Inside> {
        self.inside.lock().unwrap()
    }

    /// Notes that someone is watching now.
    fn seen(&self, inside: &mut Inside, now: Instant) {
        inside.last = Some(now);
        self.watching.notify_all();
    }

    /// As if a request had just been held.
    #[cfg(test)]
    pub fn watch_now(&self) {
        self.seen(&mut self.inside(), Instant::now());
    }

    /// Holds a request until the Ledger moves on from `revision`, or for
    /// `wait`. Gives it back, to be answered now, when too many are held.
    pub fn hold(&self, request: Request, revision: String, wait: Duration) -> Option<Request> {
        let now = Instant::now();
        let mut inside = self.inside();
        self.seen(&mut inside, now);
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
        is_watched(&self.inside())
    }

    /// Waits up to `timeout` for someone to be watching; says whether they are.
    pub fn until_watched(&self, timeout: Duration) -> bool {
        let inside = self.inside();
        let (inside, _) = self
            .watching
            .wait_timeout_while(inside, timeout, |inside| !is_watched(inside))
            .unwrap();
        is_watched(&inside)
    }
}

fn is_watched(inside: &Inside) -> bool {
    inside.last.is_some_and(|at| at.elapsed() < WATCHED_FOR)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::Arc, thread};

    #[test]
    fn nobody_watching_waits_out_the_timeout() {
        let held = Held::new();
        let started = Instant::now();
        assert!(!held.until_watched(Duration::from_millis(100)));
        assert!(started.elapsed() >= Duration::from_millis(100));
    }

    #[test]
    fn someone_starting_to_watch_ends_the_wait() {
        let held = Arc::new(Held::new());
        let waiter = {
            let held = Arc::clone(&held);
            thread::spawn(move || {
                let started = Instant::now();
                (
                    held.until_watched(Duration::from_secs(20)),
                    started.elapsed(),
                )
            })
        };
        thread::sleep(Duration::from_millis(100));
        held.watch_now();
        let (watched, waited) = waiter.join().unwrap();
        assert!(watched);
        assert!(waited < Duration::from_secs(5), "{waited:?}");
    }
}
