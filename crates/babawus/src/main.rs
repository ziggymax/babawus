//! Babawus on Linux, with a GTK window. The one place where the platform and the window meet
//! (R-3).

use std::sync::Arc;

use babawus_core::ports::{Ports, Sticks};
use babawus_linux::{RealFs, RealLocks, RealSticks, System};

fn main() -> std::process::ExitCode {
    babawus_gtk::run(Ports {
        files: Arc::new(RealFs),
        identity: Arc::new(System),
        locations: Arc::new(System),
        clock: Arc::new(System),
        randomness: Arc::new(System),
        locks: Arc::new(RealLocks::default()),
        connect_sticks: Box::new(|| Ok(Arc::new(RealSticks::connect()?) as Arc<dyn Sticks>)),
    })
}
