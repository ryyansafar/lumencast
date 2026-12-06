//! A thread that works on the newest job handed to it (older ones not started yet are
//! dropped) and keeps the newest result, for work the editor's frame should not wait for (the
//! people masks, the projection-aware masks). If the thread cannot start, the work runs on the
//! caller's thread instead.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

fn lock<T: ?Sized>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

type Work<J, R> = Arc<Mutex<dyn FnMut(J) -> R + Send>>;

struct Shared<J, R> {
    job: Mutex<Option<(u64, J)>>,
    wake: Condvar,
    done: Mutex<Option<(u64, R)>>,
    finished: Condvar,
    stop: AtomicBool,
}

/// The thread and its newest result.
pub struct JobThread<J, R> {
    shared: Arc<Shared<J, R>>,
    next: u64,
    /// Set when the thread could not start: the work then runs in [`Self::submit`].
    inline: Option<Work<J, R>>,
}

impl<J: Send + 'static, R: Clone + Send + 'static> JobThread<J, R> {
    pub fn start(name: &str, work: impl FnMut(J) -> R + Send + 'static) -> Self {
        let shared = Arc::new(Shared {
            job: Mutex::new(None),
            wake: Condvar::new(),
            done: Mutex::new(None),
            finished: Condvar::new(),
            stop: AtomicBool::new(false),
        });
        let work: Work<J, R> = Arc::new(Mutex::new(work));
        let (s, w) = (shared.clone(), work.clone());
        let spawned = thread::Builder::new().name(name.to_string()).spawn(move || {
            while let Some((id, job)) = next_job(&s) {
                let out = (*lock(&w))(job);
                *lock(&s.done) = Some((id, out));
                s.finished.notify_all();
            }
        });
        let inline = match spawned {
            Ok(_) => None,
            Err(e) => {
                log::error!("could not start the {name} thread ({e}); it runs on the editor's thread");
                Some(work)
            }
        };
        Self { shared, next: 0, inline }
    }

    /// Hands a job over; returns its number for [`Self::wait`].
    pub fn submit(&mut self, job: J) -> u64 {
        self.next += 1;
        if let Some(work) = &self.inline {
            let out = (*lock(work))(job);
            *lock(&self.shared.done) = Some((self.next, out));
            return self.next;
        }
        *lock(&self.shared.job) = Some((self.next, job));
        self.shared.wake.notify_one();
        self.next
    }

    /// The result of job `id` (or a later one), waiting up to `timeout`; `None` if it is not
    /// ready by then.
    pub fn wait(&self, id: u64, timeout: Duration) -> Option<R> {
        let deadline = Instant::now() + timeout;
        let mut done = lock(&self.shared.done);
        loop {
            if let Some((_, r)) = done.as_ref().filter(|(n, _)| *n >= id) {
                return Some(r.clone());
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return None;
            }
            done = self.shared.finished.wait_timeout(done, left).map(|r| r.0).unwrap_or_else(|e| e.into_inner().0);
        }
    }

    /// The newest result, if any, with its job number.
    pub fn latest(&self) -> Option<(u64, R)> {
        lock(&self.shared.done).clone()
    }
}

fn next_job<J, R>(s: &Shared<J, R>) -> Option<(u64, J)> {
    let mut job = lock(&s.job);
    loop {
        if s.stop.load(Ordering::Relaxed) {
            return None;
        }
        if let Some(j) = job.take() {
            return Some(j);
        }
        job = s.wake.wait_timeout(job, Duration::from_millis(200)).map(|r| r.0).unwrap_or_else(|e| e.into_inner().0);
    }
}

impl<J, R> Drop for JobThread<J, R> {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        self.shared.wake.notify_one();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn works_on_jobs_and_keeps_the_newest_result() {
        let mut t = JobThread::start("test", |x: u32| x * 2);
        let id = t.submit(21);
        assert_eq!(t.wait(id, Duration::from_secs(5)), Some(42));
        assert_eq!(t.latest(), Some((id, 42)));
        let mut sum = 0;
        let mut counting = JobThread::start("count", move |x: u32| {
            sum += x;
            sum
        });
        let a = counting.submit(1);
        assert_eq!(counting.wait(a, Duration::from_secs(5)), Some(1));
        let b = counting.submit(2);
        assert_eq!(counting.wait(b, Duration::from_secs(5)), Some(3), "state stays on the thread");
    }
}
