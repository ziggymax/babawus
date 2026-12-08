//! The platform layer on Linux: the ports of [`babawus_core::ports`] and the Files port, [`RealFs`].
//! See "The platform layer" in design_and_architecture/design_architecture.md.

mod errors;
mod files;
mod flush;
mod identity;
mod paths;
mod sticks;
mod system;

use std::path::PathBuf;
use std::time::SystemTime;

pub use files::RealFs;
pub use flush::take_computer_lock;
pub use sticks::RealSticks;

use babawus_core::error;
use babawus_core::ports::{Clock, Identity, Locations, Locks, Randomness, Taken};

/// The computer Babawus runs on: every port but Files and Sticks.
#[derive(Clone, Copy, Debug, Default)]
pub struct System;

impl Identity for System {
    fn machine_id(&self) -> error::Result<String> {
        identity::machine_id(&RealFs)
    }

    fn hostname(&self) -> error::Result<String> {
        identity::hostname(&RealFs)
    }

    fn is_administrator(&self) -> bool {
        identity::is_administrator()
    }
}

impl Locations for System {
    fn home_folder(&self) -> PathBuf {
        paths::home_folder()
    }

    fn settings_file(&self) -> PathBuf {
        paths::settings_file()
    }

    fn autostart_folder(&self) -> PathBuf {
        paths::autostart_folder()
    }

    fn last_backup_file(&self) -> PathBuf {
        paths::last_backup_file()
    }

    fn installed_languages_folder(&self) -> PathBuf {
        paths::installed_languages_folder()
    }
}

impl Clock for System {
    fn now(&self) -> SystemTime {
        SystemTime::now()
    }

    fn utc_offset(&self, time: SystemTime) -> i64 {
        system::utc_offset(time)
    }
}

impl Randomness for System {
    fn fill(&self, bytes: &mut [u8]) {
        system::random_bytes(bytes);
    }
}

impl Locks for System {
    fn take_computer_lock(&self, username: &str) -> error::Result<Taken> {
        RealLocks::default().take_computer_lock(username)
    }

    fn boot_id(&self) -> error::Result<String> {
        RealLocks::default().boot_id()
    }

    fn own_program(&self) -> error::Result<String> {
        RealLocks::default().own_program()
    }

    fn program_of(&self, process_id: u32) -> error::Result<String> {
        RealLocks::default().program_of(process_id)
    }
}

/// The Locks port: the computer lock in a file, and the processes in `/proc`.
#[derive(Clone, Debug)]
pub struct RealLocks {
    computer_lock_file: PathBuf,
}

impl RealLocks {
    /// Locks whose computer lock is the file `computer_lock_file`, rather than the usual one.
    /// The tests use this, so that they don't fight a Babawus that is open.
    pub fn at(computer_lock_file: PathBuf) -> Self {
        Self { computer_lock_file }
    }
}

impl Default for RealLocks {
    fn default() -> Self {
        Self::at(paths::computer_lock_file())
    }
}

impl Locks for RealLocks {
    fn take_computer_lock(&self, username: &str) -> error::Result<Taken> {
        let path = &self.computer_lock_file;
        take_computer_lock(path, username)
            .map_err(|error| errors::domain_about(error, path.display()))
    }

    fn boot_id(&self) -> error::Result<String> {
        identity::boot_id(&RealFs)
    }

    fn own_program(&self) -> error::Result<String> {
        flush::own_program(&RealFs)
    }

    fn program_of(&self, process_id: u32) -> error::Result<String> {
        flush::program_of(&RealFs, process_id)
    }
}
