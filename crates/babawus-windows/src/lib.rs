//! The platform layer on Windows: a placeholder that compiles but says Windows isn't supported
//! yet, so that CI can check that the rest of `babawus-core` builds for Windows. See "Platform
//! layer" in Requirements.md.

mod sticks;

use babawus_core::error::{self, Error, Kind};
use std::path::PathBuf;
use std::time::SystemTime;

pub use sticks::RealSticks;

use babawus_core::ports::{Clock, Identity, Locations, Locks, Randomness, Taken};

/// The error of everything that doesn't work on Windows yet.
fn unsupported() -> Error {
    Error::new(Kind::NotSupported, "Windows isn't supported yet")
}

/// The computer Babawus runs on. Every port gives an error or an empty default.
#[derive(Clone, Copy, Debug, Default)]
pub struct System;

impl Identity for System {
    fn machine_id(&self) -> error::Result<String> {
        Err(unsupported())
    }

    fn hostname(&self) -> error::Result<String> {
        Err(unsupported())
    }
}

impl Locations for System {
    fn home_folder(&self) -> PathBuf {
        std::env::home_dir().unwrap_or_default()
    }

    fn settings_file(&self) -> PathBuf {
        PathBuf::new()
    }

    fn autostart_folder(&self) -> PathBuf {
        PathBuf::new()
    }

    fn last_backup_file(&self) -> PathBuf {
        PathBuf::new()
    }

    fn temporary_folder(&self) -> PathBuf {
        std::env::temp_dir()
    }

    fn installed_languages_folder(&self) -> PathBuf {
        PathBuf::new()
    }
}

impl Clock for System {
    fn now(&self) -> SystemTime {
        SystemTime::now()
    }

    fn utc_offset(&self, _time: SystemTime) -> i64 {
        0
    }
}

impl Randomness for System {
    /// Not random: a placeholder until Windows is supported.
    fn fill(&self, bytes: &mut [u8]) {
        bytes.fill(0);
    }
}

impl Locks for System {
    fn take_computer_lock(&self, _username: &str) -> error::Result<Taken> {
        Err(unsupported())
    }

    fn boot_id(&self) -> error::Result<String> {
        Err(unsupported())
    }

    fn own_program(&self) -> error::Result<String> {
        Err(unsupported())
    }

    fn program_of(&self, _process_id: u32) -> error::Result<String> {
        Err(unsupported())
    }
}
