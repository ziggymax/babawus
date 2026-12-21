//! The medium's lock on real exFAT.
//!
//! These use sudo and loop devices, so a plain `cargo test` ignores them. See `loop_media.rs`.

#[allow(dead_code)]
mod support;

use std::fs;
use std::path::Path;

use babawus_core::lock::{LockError, MediumLock, ThisProcess, live_holder};
use babawus_core::log::new_run_id;
use babawus_core::medium::LOCK_FILE;
use babawus_linux::{RealFs, System};
use support::LoopMedium;

const MIB: u64 = 1024 * 1024;
const ACCOUNT: &str = "usera@mint";
const ID: &str = "0123456789abcdef0123456789abcdef";
const OTHER_ID: &str = "fedcba9876543210fedcba9876543210";

struct Test {
    medium: LoopMedium,
    this: ThisProcess,
}

impl Test {
    fn new() -> Self {
        let medium = LoopMedium::new(32 * MIB);
        fs::create_dir(medium.path().join(".babawus")).unwrap();
        let this = ThisProcess::read(&System, ID).unwrap();
        Self { medium, this }
    }

    fn root(&self) -> &Path {
        self.medium.path()
    }

    fn take(&self, this: &ThisProcess) -> Result<MediumLock<'_>, LockError> {
        let run_id = new_run_id(&System);
        MediumLock::take(&RealFs, self.root(), &System, this, &run_id, ACCOUNT)
    }
}

#[test]
#[ignore = "uses sudo and a loop device"]
fn the_lock_holds_and_is_released_on_exfat() {
    let test = Test::new();
    let path = test.root().join(LOCK_FILE);

    let lock = test.take(&test.this).unwrap();

    let holder = live_holder(&RealFs, test.root(), &System, &test.this).unwrap();
    assert_eq!(holder.unwrap().account, ACCOUNT);
    assert!(matches!(test.take(&test.this), Err(LockError::Held(_))));

    drop(lock);

    assert!(!path.exists());
    assert!(test.take(&test.this).is_ok());
}

#[test]
#[ignore = "uses sudo and a loop device"]
fn a_lock_from_another_computer_is_replaced_on_exfat() {
    let test = Test::new();
    let other_computer = ThisProcess {
        computer_id: OTHER_ID.to_owned(),
        ..test.this.clone()
    };
    let left_over = test.take(&other_computer).unwrap();
    std::mem::forget(left_over);

    assert!(test.take(&test.this).is_ok());
}
