//! The platform's ports, as the window uses them for now.
// TODO(T-202): the window reaches nothing but the core, and main() wires the ports.

use std::time::SystemTime;

use babawus_core::time::{self, ClockTime};
pub use babawus_linux::{RealFs, RealSticks, System};

/// `time` in local time, for the user to read.
pub fn local_clock(time: SystemTime) -> ClockTime {
    time::local_clock(&System, time)
}
