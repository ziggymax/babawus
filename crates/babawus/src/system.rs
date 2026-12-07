//! The platform's ports, as the window uses them for now.
// TODO(T-202): the window reaches nothing but the core, and main() wires the ports.

use std::time::SystemTime;

pub use babawus_core::platform::{RealFs, RealSticks, System};
use babawus_core::time::{self, ClockTime};

/// `time` in local time, for the user to read.
pub fn local_clock(time: SystemTime) -> ClockTime {
    time::local_clock(&System, time)
}
