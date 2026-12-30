//! Fakes of the ports, for the tests. Each keeps what it reports in plain fields, which a test
//! sets as it needs.

use crate::error;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::SystemTime;

use super::{
    Changed, Clock, ComputerLock, EjectError, Ejected, FormatError, Identity, Locations, Locks,
    Randomness, Sticks, Taken,
};
use crate::format::label_is_valid;
use crate::media::{Drive, Snapshot};

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|error| error.into_inner())
}

fn missing() -> error::Error {
    error::Kind::NotFound.into()
}

/// A computer with a machine ID and a name.
#[derive(Clone, Debug)]
pub struct FakeIdentity {
    /// `None` makes reading the machine ID fail.
    pub machine_id: Option<String>,
    pub hostname: String,
}

impl Default for FakeIdentity {
    fn default() -> Self {
        Self {
            machine_id: Some("0123456789abcdef0123456789abcdef".to_owned()),
            hostname: "mint".to_owned(),
        }
    }
}

impl Identity for FakeIdentity {
    fn machine_id(&self) -> error::Result<String> {
        self.machine_id.clone().ok_or_else(missing)
    }

    fn hostname(&self) -> error::Result<String> {
        Ok(self.hostname.clone())
    }
}

/// Babawus's files under a home folder, as on Linux.
#[derive(Clone, Debug)]
pub struct FakeLocations {
    pub home: PathBuf,
}

impl Default for FakeLocations {
    fn default() -> Self {
        Self {
            home: PathBuf::from("/home/usera"),
        }
    }
}

impl Locations for FakeLocations {
    fn home_folder(&self) -> PathBuf {
        self.home.clone()
    }

    fn settings_file(&self) -> PathBuf {
        self.home.join(".config/babawus/settings.toml")
    }

    fn autostart_folder(&self) -> PathBuf {
        self.home.join(".config/autostart")
    }

    fn last_backup_file(&self) -> PathBuf {
        self.home.join(".local/state/babawus/last_backup")
    }

    fn temporary_folder(&self) -> PathBuf {
        PathBuf::from("/run/user/1000")
    }

    fn installed_languages_folder(&self) -> PathBuf {
        PathBuf::from("/usr/share/babawus/languages")
    }
}

/// A clock that stands still at a time that a test sets, in a time zone with a fixed offset.
#[derive(Debug)]
pub struct FakeClock {
    now: Mutex<SystemTime>,
    /// Seconds ahead of UTC.
    pub utc_offset: i64,
}

impl FakeClock {
    /// A clock at `now`, in UTC.
    pub const fn at(now: SystemTime) -> Self {
        Self {
            now: Mutex::new(now),
            utc_offset: 0,
        }
    }

    pub fn set(&self, now: SystemTime) {
        *lock(&self.now) = now;
    }
}

impl Clock for FakeClock {
    fn now(&self) -> SystemTime {
        *lock(&self.now)
    }

    fn utc_offset(&self, _time: SystemTime) -> i64 {
        self.utc_offset
    }
}

/// A clock that stands still at the start of 1970, in UTC.
pub static UTC: FakeClock = FakeClock::at(SystemTime::UNIX_EPOCH);

/// Random bytes shared by the tests, which differ on each call.
pub static RANDOMNESS: FakeRandomness = FakeRandomness::new();

/// Bytes that differ on each call, and are the same in every test run.
#[derive(Debug, Default)]
pub struct FakeRandomness {
    calls: AtomicU64,
}

impl FakeRandomness {
    pub const fn new() -> Self {
        Self {
            calls: AtomicU64::new(0),
        }
    }
}

impl Randomness for FakeRandomness {
    fn fill(&self, bytes: &mut [u8]) {
        let call = self.calls.fetch_add(1, Ordering::Relaxed) + 1;
        let mut source = call.to_be_bytes().into_iter().cycle();
        bytes.fill_with(|| source.next().unwrap_or_default());
        if let Some(last) = bytes.last_mut() {
            *last ^= 0x5a;
        }
    }
}

/// Processes and a computer lock, kept in memory.
#[derive(Debug)]
pub struct FakeLocks {
    pub boot_id: String,
    pub own_program: String,
    /// The program each running process runs. Other processes have ended.
    pub programs: Mutex<BTreeMap<u32, String>>,
    /// Who holds the computer lock, if anyone.
    pub computer_lock: Arc<Mutex<Option<String>>>,
}

impl Default for FakeLocks {
    fn default() -> Self {
        Self {
            boot_id: "11111111-2222-3333-4444-555555555555".to_owned(),
            own_program: "babawus".to_owned(),
            programs: Mutex::new(BTreeMap::new()),
            computer_lock: Arc::default(),
        }
    }
}

impl FakeLocks {
    /// Makes `process_id` a running process of `program`.
    pub fn run(&self, process_id: u32, program: &str) {
        lock(&self.programs).insert(process_id, program.to_owned());
    }
}

impl Locks for FakeLocks {
    /// The lock is held until the [`ComputerLock`] is dropped, as on a real computer.
    fn take_computer_lock(&self, username: &str) -> error::Result<Taken> {
        let mut holder = lock(&self.computer_lock);
        match &*holder {
            Some(other) => Ok(Taken::AlreadyOpen(other.clone())),
            None => {
                *holder = Some(username.to_owned());
                let held = HeldComputerLock(Arc::clone(&self.computer_lock));
                Ok(Taken::Ours(ComputerLock::new(held)))
            }
        }
    }

    fn boot_id(&self) -> error::Result<String> {
        Ok(self.boot_id.clone())
    }

    fn own_program(&self) -> error::Result<String> {
        Ok(self.own_program.clone())
    }

    fn program_of(&self, process_id: u32) -> error::Result<String> {
        lock(&self.programs)
            .get(&process_id)
            .cloned()
            .ok_or_else(missing)
    }
}

/// Releases the fake computer lock when dropped.
struct HeldComputerLock(Arc<Mutex<Option<String>>>);

impl Drop for HeldComputerLock {
    fn drop(&mut self) {
        *lock(&self.0) = None;
    }
}

/// Sticks that a test sets up as a [`Snapshot`], and whose formatting, ejecting and opening give
/// the results the test sets.
#[derive(Debug)]
pub struct FakeSticks {
    snapshot: Mutex<Snapshot>,
    listeners: Mutex<Vec<Sender<Changed>>>,
    pub formatted: Mutex<Result<PathBuf, error::Error>>,
    pub ejected: Mutex<Result<Ejected, EjectError>>,
    /// The object paths of the drives that were formatted or ejected, in that order.
    pub changed_drives: Mutex<Vec<String>>,
}

impl Default for FakeSticks {
    fn default() -> Self {
        Self {
            snapshot: Mutex::default(),
            listeners: Mutex::default(),
            formatted: Mutex::new(Ok(PathBuf::from("/media/usera/BACKUP"))),
            ejected: Mutex::new(Ok(Ejected::PoweredOff)),
            changed_drives: Mutex::default(),
        }
    }
}

impl FakeSticks {
    /// Replaces what the sticks report, and sends a notice of the change.
    pub fn set(&self, snapshot: Snapshot) {
        *lock(&self.snapshot) = snapshot;
        lock(&self.listeners).retain(|listener| listener.send(Changed).is_ok());
    }
}

impl Sticks for FakeSticks {
    fn snapshot(&self) -> Snapshot {
        lock(&self.snapshot).clone()
    }

    fn changes(&self) -> Receiver<Changed> {
        let (sender, receiver) = mpsc::channel();
        lock(&self.listeners).push(sender);
        receiver
    }

    /// Checks the label and the drive as on a real computer, and then gives what
    /// [`formatted`](Self::formatted) holds; a failure is one while formatting.
    fn format(&self, drive: &Drive, label: &str) -> Result<PathBuf, FormatError> {
        if !label_is_valid(label) {
            return Err(FormatError::InvalidLabel);
        }
        let target = self
            .snapshot()
            .target(drive)
            .map_err(FormatError::Refused)?;
        lock(&self.changed_drives).push(target.drive.object_path);
        lock(&self.formatted)
            .clone()
            .map_err(|error| FormatError::Failed {
                step: super::Step::Format,
                error,
            })
    }

    /// Gives what [`ejected`](Self::ejected) holds, for a drive that may be ejected.
    fn eject(&self, drive: &Drive) -> Result<Ejected, EjectError> {
        let plan = self.snapshot().eject_plan(drive).ok_or(EjectError::Gone)?;
        lock(&self.changed_drives).push(plan.drive.object_path);
        lock(&self.ejected).clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fake_random_bytes_differ_from_call_to_call() {
        let randomness = FakeRandomness::default();
        let (mut first, mut second) = ([0; 8], [0; 8]);
        randomness.fill(&mut first);
        randomness.fill(&mut second);
        assert_ne!(first, second);
    }

    #[test]
    fn the_fake_sticks_send_a_notice_when_they_change() {
        let sticks = FakeSticks::default();
        let changes = sticks.changes();

        sticks.set(Snapshot::default());

        assert_eq!(changes.try_recv(), Ok(Changed));
    }
}
