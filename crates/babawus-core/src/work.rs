//! Long work on the core's own worker threads (R-7). A GUI starts a [`Job`], polls it from its
//! own main loop until it is done, and can cancel it. The core knows no event loop (R-8).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;

/// Work running on a thread of its own, which ends with a `T`.
pub struct Job<T> {
    result: Receiver<T>,
    cancel: Arc<AtomicBool>,
}

/// Where a [`Job`] is.
#[derive(Debug, PartialEq, Eq)]
pub enum Polled<T> {
    Running,
    Done(T),
    /// The work stopped without a result, which can only be a panic. That has been reported
    /// already.
    Lost,
}

impl<T: Send + 'static> Job<T> {
    /// Runs `work` on a worker thread, with a cancel flag of its own, which `work` checks at
    /// points it chooses.
    pub fn start(work: impl FnOnce(&AtomicBool) -> T + Send + 'static) -> Self {
        Self::with_cancel(Arc::default(), work)
    }

    /// Like [`start`](Self::start), with the flag `cancel`, which may be shared with other work.
    pub fn with_cancel(
        cancel: Arc<AtomicBool>,
        work: impl FnOnce(&AtomicBool) -> T + Send + 'static,
    ) -> Self {
        let (sender, result) = mpsc::channel();
        let flag = Arc::clone(&cancel);
        thread::spawn(move || {
            // Whoever started it may have gone away meanwhile.
            let _ = sender.send(work(&flag));
        });
        Self { result, cancel }
    }
}

impl<T> Job<T> {
    /// Whether the work is done, without waiting. A result is given only once.
    pub fn poll(&self) -> Polled<T> {
        match self.result.try_recv() {
            Ok(result) => Polled::Done(result),
            Err(TryRecvError::Empty) => Polled::Running,
            Err(TryRecvError::Disconnected) => Polled::Lost,
        }
    }

    /// Asks the work to stop.
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// The job's cancel flag, to cancel it after the job has been handed on.
    pub fn cancel_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.cancel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// Polls `job` until it is no longer running, as a GUI would.
    fn finish<T>(job: &Job<T>) -> Polled<T> {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            match job.poll() {
                Polled::Running if Instant::now() < deadline => {
                    thread::sleep(Duration::from_millis(1));
                }
                polled => return polled,
            }
        }
    }

    #[test]
    fn a_job_gives_its_result_once() {
        let job = Job::start(|_| 6 * 7);
        assert_eq!(finish(&job), Polled::Done(42));
        assert_eq!(job.poll(), Polled::Lost);
    }

    #[test]
    fn a_job_sees_that_it_was_cancelled() {
        let (started, waiting) = mpsc::channel();
        let job = Job::start(move |cancel| {
            started.send(()).unwrap();
            while !cancel.load(Ordering::Relaxed) {
                thread::sleep(Duration::from_millis(1));
            }
            "stopped"
        });
        waiting.recv().unwrap();
        job.cancel();
        assert_eq!(finish(&job), Polled::Done("stopped"));
    }

    #[test]
    fn a_shared_cancel_flag_stops_the_job() {
        let cancel = Arc::new(AtomicBool::new(true));
        let job = Job::with_cancel(Arc::clone(&cancel), |cancel| cancel.load(Ordering::Relaxed));
        assert_eq!(finish(&job), Polled::Done(true));
        assert!(Arc::ptr_eq(&job.cancel_flag(), &cancel));
    }

    #[test]
    fn a_job_that_panics_is_lost() {
        let job: Job<()> = Job::start(|_| panic!("on purpose, for the test"));
        assert_eq!(finish(&job), Polled::Lost);
    }
}
