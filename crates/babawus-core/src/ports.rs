//! The ports: what the core needs from a platform, its P-interface. See "The P-interface: small
//! ports" in `design_and_architecture/design_architecture.md`.
//!
//! Each port is a small trait that a platform implements. Core functions take only the ports
//! they use, as `&dyn` parameters, and [`fake`] has a fake of each for the tests. The Files port
//! is [`FileSystem`](crate::fs::FileSystem). `contract` has what each port promises, as tests
//! that run against the fakes and against each platform's real ports.

use crate::error;
use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::SystemTime;

use crate::format::Refusal;
use crate::fs::FileSystem;
use crate::media::Snapshot;
use crate::versions::Format;

#[cfg(any(test, feature = "contract"))]
pub mod contract;
pub mod fake;

/// One platform's ports, as the app's `main()` builds them and hands them to a GUI, which only
/// passes them on to the core (R-2, R-3).
pub struct Ports {
    pub files: Arc<dyn FileSystem>,
    pub identity: Arc<dyn Identity>,
    pub locations: Arc<dyn Locations>,
    pub clock: Arc<dyn Clock>,
    pub randomness: Arc<dyn Randomness>,
    pub locks: Arc<dyn Locks>,
    /// Connects the Sticks port. It is called when the main window opens, and not before, so that
    /// a start that ends early never connects.
    pub connect_sticks: ConnectSticks,
}

/// Connects a platform's Sticks port.
pub type ConnectSticks = Box<dyn Fn() -> error::Result<Arc<dyn Sticks>> + Send + Sync>;

/// Who and what this computer and its user are.
pub trait Identity: Send + Sync {
    /// The machine ID as the system keeps it, unchecked.
    /// [`computer_id`](crate::identity::computer_id) checks it and turns it into the computer ID.
    fn machine_id(&self) -> error::Result<String>;

    /// The computer's name, as the user knows it.
    fn hostname(&self) -> error::Result<String>;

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
    fn take_computer_lock(&self, username: &str) -> error::Result<Taken>;

    /// The ID of the current boot, which changes each time the computer starts.
    fn boot_id(&self) -> error::Result<String>;

    /// The name of this process's program.
    fn own_program(&self) -> error::Result<String>;

    /// The name of the program that the process `process_id` runs. Without one, the process has
    /// ended.
    fn program_of(&self, process_id: u32) -> error::Result<String>;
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

/// The USB sticks attached to this computer. Every call blocks until it is done, so formatting,
/// ejecting and opening belong on a worker thread. See "Formatting a medium" and "Offer to eject" in
/// Requirements.md.
pub trait Sticks: Send + Sync {
    /// What the system reports about the sticks right now.
    fn snapshot(&self) -> Snapshot;

    /// A channel that gets a [`Changed`] notice whenever what [`snapshot`](Self::snapshot)
    /// reports may have changed: a stick came or went, or was mounted or unmounted. A burst of
    /// changes gives one notice, a moment after it began. Notices stop when the channel is
    /// dropped.
    fn changes(&self) -> Receiver<Changed>;

    /// Formats the drive with the ID `drive_id` as a Babawus medium, and returns where the new
    /// file system is mounted. The drive is checked again first, and nothing is changed if it
    /// may not be formatted. It can't be cancelled once it has started.
    fn format(&self, drive_id: &str, format: Format, label: &str) -> Result<PathBuf, FormatError>;

    /// Ejects the drive with the ID `drive_id`, like "Safely remove" in a file manager: every
    /// file system on it is unmounted, and then it is powered off, if possible.
    fn eject(&self, drive_id: &str) -> Result<Ejected, EjectError>;

    /// Opens the drive with the ID `drive_id`, as a file manager does when it is clicked: every
    /// file system on it that isn't mounted is mounted. A drive that has gone, or isn't a USB
    /// medium, gives an error of the kind [`Gone`](error::Kind::Gone) (I-205).
    fn open(&self, drive_id: &str) -> error::Result<()>;
}

/// Something about the sticks may have changed. Read [`Sticks::snapshot`] again to see what.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Changed;

/// A step of formatting. Everything before [`Step::Partition`] leaves the data on the drive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Unmount,
    Partition,
    Format,
    Mount,
    /// Setting permissions, and creating the folders and the configuration.
    Prepare,
}

/// Why formatting failed.
#[derive(Debug)]
pub enum FormatError {
    /// The label is not allowed. Nothing was changed.
    InvalidLabel,
    /// The drive may not be formatted, or has gone. Nothing was changed.
    Refused(Refusal),
    /// A step failed, for example because the system or the administrator said no.
    Failed { step: Step, error: error::Error },
}

impl FormatError {
    /// Whether the drive still holds what it held before.
    pub fn nothing_erased(&self) -> bool {
        match self {
            Self::InvalidLabel | Self::Refused(_) => true,
            Self::Failed { step, .. } => *step == Step::Unmount,
        }
    }
}

/// How far ejecting got.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ejected {
    /// The medium was unmounted and powered off, so it can be pulled out.
    PoweredOff,
    /// The medium was unmounted, but powering it off was not possible, so its light may stay
    /// on. It can still be pulled out safely. `reason` is why, if the system said, only for
    /// stderr.
    UnmountedOnly { reason: Option<error::Error> },
}

/// Why ejecting failed. The medium is still mounted, at least in part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EjectError {
    /// The drive has gone, or isn't a USB medium.
    Gone,
    /// A program is still using a file system on it, such as an open file or a file manager
    /// window.
    Busy,
    Failed(error::Error),
}
