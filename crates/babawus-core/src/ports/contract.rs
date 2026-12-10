//! The contract test suites of the ports: what each port promises, written once and run against
//! its fake here and against each platform's real implementation in that platform's tests, so
//! that a fake can't drift away from the real thing (R-15 in
//! `design_and_architecture/design_architecture.md`).
//!
//! Each suite panics, naming the case, where an implementation breaks the contract. Platforms
//! reach it through the `contract` feature, which only their tests turn on.

use std::path::PathBuf;
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, SystemTime};

use super::{Changed, Clock, Identity, Locations, Locks, Randomness, Sticks, Taken};
use crate::format::Refusal;
use crate::identity::computer_id;
use crate::ports::{EjectError, FormatError};
use crate::versions::Format;

mod files;

pub use files::{files, files_ignoring_case, files_with_modes};

/// How long a change may take to be noticed.
const NOTICE: Duration = Duration::from_secs(10);

/// A drive ID that no drive has.
const NO_DRIVE: &str = "No-Such-Drive";

/// No time zone is further from UTC than this.
const MOST_OFFSET: i64 = 14 * 60 * 60;

/// A case of a contract, by name.
type Case<P> = (&'static str, fn(&P));

fn run<P: ?Sized>(port: &P, cases: &[Case<P>]) {
    for (name, case) in cases {
        eprintln!("case: {name}");
        case(port);
    }
}

/// The Identity port: a machine ID that makes a computer ID, and a name.
pub fn identity(identity: &dyn Identity) {
    run(
        identity,
        &[
            ("the_machine_id_makes_a_computer_id", |identity| {
                let machine_id = identity.machine_id().unwrap();
                assert!(computer_id(&machine_id).is_some(), "{machine_id:?}");
            }),
            ("the_computer_has_a_name", |identity| {
                assert!(!identity.hostname().unwrap().trim().is_empty());
            }),
            ("the_machine_id_stays_the_same", |identity| {
                assert_eq!(
                    identity.machine_id().unwrap(),
                    identity.machine_id().unwrap()
                );
            }),
        ],
    );
}

/// The Locations port: whole, distinct paths.
pub fn locations(locations: &dyn Locations) {
    run(
        locations,
        &[
            ("every_location_is_a_whole_path", |locations| {
                for path in all(locations) {
                    assert!(path.is_absolute(), "{}", path.display());
                }
            }),
            ("no_two_locations_are_the_same", |locations| {
                let mut paths = all(locations);
                paths.sort();
                paths.dedup();
                assert_eq!(paths.len(), all(locations).len());
            }),
            ("the_files_have_names", |locations| {
                assert!(locations.settings_file().file_name().is_some());
                assert!(locations.last_backup_file().file_name().is_some());
            }),
        ],
    );
}

fn all(locations: &dyn Locations) -> Vec<PathBuf> {
    vec![
        locations.home_folder(),
        locations.settings_file(),
        locations.autostart_folder(),
        locations.last_backup_file(),
        locations.installed_languages_folder(),
    ]
}

/// The Clock port: a time that doesn't run backwards, in a time zone that exists.
pub fn clock(clock: &dyn Clock) {
    run(
        clock,
        &[
            ("time_does_not_run_backwards", |clock| {
                let first = clock.now();
                assert!(clock.now() >= first);
            }),
            ("the_offset_is_one_a_time_zone_can_have", |clock| {
                for time in [clock.now(), SystemTime::UNIX_EPOCH] {
                    let offset = clock.utc_offset(time);
                    assert!(offset.abs() <= MOST_OFFSET, "{offset}");
                    assert_eq!(offset % 60, 0, "{offset}");
                }
            }),
        ],
    );
}

/// The Randomness port: bytes that differ from call to call.
pub fn randomness(randomness: &dyn Randomness) {
    run(
        randomness,
        &[
            ("two_fills_differ", |randomness| {
                let (mut first, mut second) = ([0; 16], [0; 16]);
                randomness.fill(&mut first);
                randomness.fill(&mut second);
                assert_ne!(first, second);
            }),
            ("every_byte_is_filled", |randomness| {
                let mut bytes = [0; 64];
                randomness.fill(&mut bytes);
                assert!(bytes[48..].iter().any(|&byte| byte != 0));
            }),
            ("nothing_is_filled_in_nothing", |randomness| {
                randomness.fill(&mut []);
            }),
        ],
    );
}

/// The Locks port. The caller makes sure this process runs as [`Locks::own_program`] reports,
/// and that nobody else takes the computer lock meanwhile.
pub fn locks(locks: &dyn Locks) {
    run(
        locks,
        &[
            ("the_boot_id_stays_the_same", |locks| {
                let boot_id = locks.boot_id().unwrap();
                assert!(!boot_id.is_empty());
                assert_eq!(locks.boot_id().unwrap(), boot_id);
            }),
            ("this_process_runs_its_own_program", |locks| {
                let own = locks.own_program().unwrap();
                assert!(!own.is_empty());
                assert_eq!(locks.program_of(std::process::id()).unwrap(), own);
            }),
            ("a_process_that_does_not_run_has_no_program", |locks| {
                assert!(locks.program_of(u32::MAX).is_err());
            }),
            ("the_computer_lock_is_held_until_it_is_dropped", |locks| {
                let Ok(Taken::Ours(lock)) = locks.take_computer_lock("usera") else {
                    panic!("the lock is free");
                };
                assert!(matches!(
                    locks.take_computer_lock("userb"),
                    Ok(Taken::AlreadyOpen(user)) if user == "usera"
                ));

                drop(lock);

                assert!(matches!(
                    locks.take_computer_lock("userb"),
                    Ok(Taken::Ours(_))
                ));
            }),
        ],
    );
}

/// The Sticks port. `change` attaches a stick, or changes the sticks in another way, and gives
/// back what keeps that change until the caller drops it.
pub fn sticks<T>(sticks: &dyn Sticks, change: impl FnOnce() -> T) -> T {
    run(
        sticks,
        &[
            ("a_drive_that_is_not_there_is_not_formatted", |sticks| {
                let error = sticks
                    .format(NO_DRIVE, Format::ExFat, "BACKUP-A")
                    .unwrap_err();
                assert!(
                    matches!(error, FormatError::Refused(Refusal::Gone)),
                    "{error:?}"
                );
                assert!(error.nothing_erased());
            }),
            ("an_invalid_label_is_refused_first", |sticks| {
                let error = sticks
                    .format(NO_DRIVE, Format::ExFat, "TOO-LONG-LABEL")
                    .unwrap_err();
                assert!(matches!(error, FormatError::InvalidLabel), "{error:?}");
            }),
            ("a_drive_that_is_not_there_is_not_ejected", |sticks| {
                assert_eq!(sticks.eject(NO_DRIVE), Err(EjectError::Gone));
            }),
            ("a_drive_that_is_not_there_is_not_opened", |sticks| {
                let error = sticks.open(NO_DRIVE).unwrap_err();
                assert_eq!(error.kind(), crate::error::Kind::Gone, "{error:?}");
            }),
        ],
    );
    eprintln!("case: a_change_gives_a_notice");
    let changes = sticks.changes();
    let changed = change();
    assert_eq!(changes.recv_timeout(NOTICE), Ok(Changed));
    // A listener that has gone is let go of without trouble.
    drop(sticks.changes());
    assert_ne!(
        changes.recv_timeout(Duration::ZERO),
        Err(RecvTimeoutError::Disconnected)
    );
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::media::Snapshot;
    use crate::ports::fake::{
        FakeClock, FakeIdentity, FakeLocations, FakeLocks, FakeRandomness, FakeSticks,
    };

    #[test]
    fn the_fake_identity_keeps_the_contract() {
        identity(&FakeIdentity::default());
    }

    #[test]
    fn the_fake_locations_keep_the_contract() {
        locations(&FakeLocations::default());
    }

    #[test]
    fn the_fake_clock_keeps_the_contract() {
        clock(&FakeClock::at(SystemTime::UNIX_EPOCH));
        let mut india = FakeClock::at(SystemTime::UNIX_EPOCH);
        india.utc_offset = 19_800;
        clock(&india);
    }

    #[test]
    fn the_fake_randomness_keeps_the_contract() {
        randomness(&FakeRandomness::new());
    }

    #[test]
    fn the_fake_locks_keep_the_contract() {
        let fake = FakeLocks::default();
        fake.run(std::process::id(), &fake.own_program);

        locks(&fake);
    }

    #[test]
    fn the_fake_sticks_keep_the_contract() {
        let fake = FakeSticks::default();

        sticks(&fake, || fake.set(Snapshot::default()));
    }
}
