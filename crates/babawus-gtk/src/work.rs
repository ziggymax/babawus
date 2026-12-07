//! Brings the core's jobs onto GTK's main loop (R-7). A job is polled on a short timer, so that
//! the core needs to know nothing of GLib (R-8).

use std::time::Duration;

use babawus_core::work::{Job, Polled};
use gtk4::glib;

/// How often a job is asked whether it is done.
const POLL: Duration = Duration::from_millis(20);

/// Waits on the main loop until `job` is done. Nothing means it panicked, which has been
/// reported already.
pub async fn finished<T>(job: Job<T>) -> Option<T> {
    loop {
        match job.poll() {
            Polled::Running => glib::timeout_future(POLL).await,
            Polled::Done(result) => return Some(result),
            Polled::Lost => return None,
        }
    }
}
