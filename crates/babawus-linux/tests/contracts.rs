//! The ports' contracts, from [`babawus_core::ports::contract`], on this computer. The Files
//! port's is in `fs_contract.rs`.
//!
//! Identity needs a machine ID, which containers lack, and Sticks needs sudo, loop devices and
//! udisks2, so a plain `cargo test` ignores those two.

#[allow(dead_code)]
mod support;

use babawus_core::log::new_run_id;
use babawus_core::ports::contract;
use babawus_linux::{RealLocks, RealSticks, System};
use support::BlankLoop;

#[test]
#[ignore = "needs a machine ID, which containers lack"]
fn identity() {
    contract::identity(&System);
}

#[test]
fn locations() {
    contract::locations(&System);
}

#[test]
fn clock() {
    contract::clock(&System);
}

#[test]
fn randomness() {
    contract::randomness(&System);
}

#[test]
fn locks() {
    let folder = std::env::temp_dir().join(format!("babawus-locks-{}", new_run_id(&System)));
    std::fs::create_dir(&folder).unwrap();

    contract::locks(&RealLocks::at(folder.join("babawus.lock")));

    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
#[ignore = "needs sudo, loop devices and udisks2"]
fn sticks() {
    let sticks = RealSticks::connect().expect("connect to udisks2");

    let _attached = contract::sticks(&sticks, || BlankLoop::new(16 * 1024 * 1024));
}
