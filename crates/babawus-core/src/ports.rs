//! The ports: what the core needs from a platform, its P-interface. See "The P-interface: small
//! ports" in `design_and_architecture/design_architecture.md`.
//!
//! Each port is a small trait that a platform implements. Core functions take only the ports
//! they use, as `&dyn` parameters, and [`fake`] has a fake of each for the tests. The Files port
//! is [`FileSystem`](crate::fs::FileSystem); the Sticks port follows in T-200.

use std::fmt;
use std::io;
use std::path::PathBuf;
use std::time::SystemTime;

pub mod fake;

/// Who and what this computer and its user are.
pub trait Identity: Send + Sync {
    /// The machine ID as the system keeps it, unchecked.
    /// [`computer_id`](crate::identity::computer_id) checks it and turns it into the computer ID.
    fn machine_id(&self) -> io::Result<String>;

    /// The computer's name, as the user knows it.
    fn hostname(&self) -> io::Result<String>;

    /// Whether the user is an administrator, who may format a stick.
    fn is_administrator(&self) -> bool;
}

/// Where Babawus keeps its files on this computer, as whole paths.
pub trait Locations: Send + Sync {
    /// The user's home folder.
    fn home_folder(&self) -> PathBuf;

    /// The user's settings file.
    fn settings_file(&self) -> PathBuf;

    /// The folder of the programs started when the user logs in.
    fn autostart_folder(&self) -> PathBuf;

    /// The note of the user's last backup.
    fn last_backup_file(&self) -> PathBuf;

    /// Where an installed Babawus finds its language files.
    fn installed_languages_folder(&self) -> PathBuf;
}

/// The time.
pub trait Clock: Send + Sync {
    /// The current time.
    fn now(&self) -> SystemTime;

    /// How many seconds local time is ahead of UTC at `time`, by the system's time zone.
    fn utc_offset(&self, time: SystemTime) -> i64;
}

/// Random bytes.
pub trait Randomness: Send + Sync {
    /// Fills `bytes` with random bytes.
    fn fill(&self, bytes: &mut [u8]);
}

/// So that a shared `static`, such as a fake's, can be passed where an owned port is needed.
impl<T: Randomness + ?Sized> Randomness for &T {
    fn fill(&self, bytes: &mut [u8]) {
        (**self).fill(bytes);
    }
}

/// The computer lock, which allows one Babawus per computer, and what a medium's lock needs to
/// know about running processes. See "One Babawus at a time" in Requirements.md.
pub trait Locks: Send + Sync {
    /// Tries to take the computer lock for `username`.
    fn take_computer_lock(&self, username: &str) -> io::Result<Taken>;

    /// The ID of the current boot, which changes each time the computer starts.
    fn boot_id(&self) -> io::Result<String>;

    /// The name of this process's program.
    fn own_program(&self) -> io::Result<String>;

    /// The name of the program that the process `process_id` runs. Without one, the process has
    /// ended.
    fn program_of(&self, process_id: u32) -> io::Result<String>;
}

/// Holds the computer lock until this is dropped, or the process ends.
pub struct ComputerLock {
    _held: Box<dyn Send + Sync>,
}

impl ComputerLock {
    /// A lock that is held as long as `held` is kept, such as an open, locked file.
    pub fn new(held: impl Send + Sync + 'static) -> Self {
        Self {
            _held: Box::new(held),
        }
    }
}

impl fmt::Debug for ComputerLock {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ComputerLock")
    }
}

/// What came of trying to take the computer lock.
#[derive(Debug)]
pub enum Taken {
    Ours(ComputerLock),
    /// Another Babawus has the lock, for this user. The name is empty in the tiny moment before
    /// that Babawus has written it.
    AlreadyOpen(String),
}
