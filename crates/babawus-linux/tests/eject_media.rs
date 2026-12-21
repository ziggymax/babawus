//! Ejecting and opening through udisks2, on loop devices that the tests create themselves.
//!
//! A loop device has no drive, so it can't be powered off or opened as a drive: these tests
//! check unmounting with [`RealSticks::unmount_all`] and mounting with
//! [`RealSticks::mount_all`], and powering off and opening a stick are tested by hand.

#[allow(dead_code)]
mod support;

use std::fs::File;
use std::path::Path;
use std::time::{Duration, Instant};

use babawus_core::format::{Table, Target};
use babawus_core::media::{Drive, Snapshot};
use babawus_core::ports::{EjectError, Sticks};
use babawus_core::versions::Format;
use babawus_linux::RealSticks;
use support::BlankLoop;

const MIB: u64 = 1024 * 1024;
const WAIT: Duration = Duration::from_secs(20);

/// A loop device with a file system that udisks2 mounted for this user, and the udisks2
/// object path of that file system.
fn mounted_medium(udisks: &RealSticks, label: &str) -> (BlankLoop, String) {
    let blank = BlankLoop::new(32 * MIB);
    let start = Instant::now();
    while !udisks
        .snapshot()
        .blocks
        .iter()
        .any(|block| block.object_path == blank.object_path())
    {
        assert!(start.elapsed() < WAIT, "udisks2 did not report the device");
        std::thread::sleep(Duration::from_millis(20));
    }
    let target = Target {
        drive: Drive::default(),
        disk: blank.object_path(),
        table: Table::Mbr,
        mounted: Vec::new(),
        partitions: Vec::new(),
    };
    udisks
        .format_target(&target, Format::ExFat, label)
        .expect("formatting works");
    // So that unmounting doesn't detach the loop device before the test is done with it.
    blank.keep_attached();
    let partition = format!("{}p1", blank.object_path());
    (blank, partition)
}

fn mount_points(udisks: &RealSticks, block: &str) -> Vec<std::path::PathBuf> {
    let snapshot: Snapshot = udisks.snapshot();
    snapshot
        .blocks
        .into_iter()
        .find(|each| each.object_path == block)
        .map(|block| block.mount_points)
        .unwrap_or_default()
}

fn with_udisks(test: impl FnOnce(&RealSticks)) {
    let udisks = RealSticks::connect().expect("connect to udisks2");
    test(&udisks);
}

/// Waits until `done` holds, while udisks2's reports come in.
fn wait_until(mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < WAIT, "udisks2 did not report the change");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// How long a test keeps trying to unmount while the medium is busy.
const BUSY_WAIT: Duration = Duration::from_secs(5);

/// Unmounts `partition`, trying again for a short while if it is busy: right after a mount,
/// the desktop's volume monitor (such as GNOME's `gvfs-udisks2-volume-monitor`) may still be
/// reading the new file system, and udisks2 then answers Busy for a moment.
fn unmount_soon(udisks: &RealSticks, partition: &str, what: &str) {
    let start = Instant::now();
    loop {
        match udisks.unmount_all(&[partition.to_string()]) {
            Ok(()) => return,
            Err(EjectError::Busy) if start.elapsed() < BUSY_WAIT => {
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(error) => panic!("{what}: {error:?}"),
        }
    }
}

#[test]
#[ignore = "needs sudo, loop devices and udisks2"]
fn unmounts_the_medium() {
    with_udisks(|udisks| {
        let (_blank, partition) = mounted_medium(udisks, "TEST-EJECT");
        wait_until(|| !mount_points(udisks, &partition).is_empty());
        let root = mount_points(udisks, &partition).remove(0);

        unmount_soon(udisks, &partition, "unmounting works");

        wait_until(|| mount_points(udisks, &partition).is_empty());
        assert!(!is_mounted(&root));
    });
}

#[test]
#[ignore = "needs sudo, loop devices and udisks2"]
fn a_medium_in_use_is_busy_and_stays_mounted() {
    with_udisks(|udisks| {
        let (_blank, partition) = mounted_medium(udisks, "TEST-BUSY");
        wait_until(|| !mount_points(udisks, &partition).is_empty());
        let root = mount_points(udisks, &partition).remove(0);
        let open_file = File::create(root.join("open.txt")).unwrap();

        let result = udisks.unmount_all(std::slice::from_ref(&partition));

        assert_eq!(result, Err(EjectError::Busy));
        assert!(is_mounted(&root));
        drop(open_file);
        unmount_soon(
            udisks,
            &partition,
            "unmounting works once the file is closed",
        );
    });
}

#[test]
#[ignore = "needs sudo, loop devices and udisks2"]
fn opens_a_medium_that_is_not_mounted() {
    with_udisks(|udisks| {
        let (_blank, partition) = mounted_medium(udisks, "TEST-OPEN");
        wait_until(|| !mount_points(udisks, &partition).is_empty());
        unmount_soon(udisks, &partition, "unmounting works");
        wait_until(|| mount_points(udisks, &partition).is_empty());

        udisks
            .mount_all(std::slice::from_ref(&partition))
            .expect("mounting works");

        wait_until(|| !mount_points(udisks, &partition).is_empty());
        let root = mount_points(udisks, &partition).remove(0);
        assert!(is_mounted(&root));
        unmount_soon(udisks, &partition, "unmounting works");
    });
}

#[test]
#[ignore = "needs udisks2"]
fn a_drive_that_is_not_attached_has_gone() {
    with_udisks(|udisks| {
        let result = udisks.eject("No-Such-Drive");
        assert_eq!(result, Err(EjectError::Gone));
    });
}

fn is_mounted(root: &Path) -> bool {
    let mounts = std::fs::read_to_string("/proc/self/mounts").unwrap();
    let root = root.to_str().unwrap();
    mounts
        .lines()
        .any(|line| line.split(' ').nth(1) == Some(root))
}
