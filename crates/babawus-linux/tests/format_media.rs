//! Formatting through udisks2, on loop devices that the tests create themselves.
//!
//! These use sudo, loop devices and udisks2, so a plain `cargo test` skips them. A loop device
//! has no drive, so it can't pass the check for USB media: these tests format it with
//! [`RealSticks::format_target`], and the check itself is tested in the unit tests.

#[allow(dead_code)]
mod support;

use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use babawus_core::config::{self, Config, Loaded};
use babawus_core::format::{Table, Target};
use babawus_core::media::{Drive, Snapshot};
use babawus_core::ports::{FormatError, Step, Sticks};
use babawus_linux::{RealFs, RealSticks};
use support::BlankLoop;

const MIB: u64 = 1024 * 1024;
const WAIT: Duration = Duration::from_secs(20);

/// Waits until udisks2 reports the loop device, and returns what it reports.
fn wait_for(udisks: &RealSticks, blank: &BlankLoop) -> Snapshot {
    let start = Instant::now();
    loop {
        let snapshot = udisks.snapshot();
        let path = blank.object_path();
        if snapshot
            .blocks
            .iter()
            .any(|block| block.object_path == path)
        {
            return snapshot;
        }
        assert!(start.elapsed() < WAIT, "udisks2 did not report {path}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The target for the loop device, worked out like [`Snapshot::target`] does for a drive.
fn target(snapshot: &Snapshot, blank: &BlankLoop, table: Table) -> Target {
    let disk = blank.object_path();
    let on_disk: Vec<_> = snapshot
        .blocks
        .iter()
        .filter(|block| block.object_path == disk || block.partition_of.as_ref() == Some(&disk))
        .collect();
    Target {
        drive: Drive::default(),
        table,
        mounted: on_disk
            .iter()
            .filter(|block| !block.mount_points.is_empty())
            .map(|block| block.object_path.clone())
            .collect(),
        partitions: on_disk
            .iter()
            .filter(|block| block.partition_of.is_some())
            .map(|block| block.object_path.clone())
            .collect(),
        disk,
    }
}

fn format(blank: &BlankLoop, table: Table, label: &str) -> Result<std::path::PathBuf, FormatError> {
    let udisks = RealSticks::connect().expect("connect to udisks2");
    let snapshot = wait_for(&udisks, blank);
    let target = target(&snapshot, blank, table);
    udisks.format_target(&target, label)
}

/// `lsblk`'s value of `column` for `device`.
fn lsblk(column: &str, device: &str) -> String {
    let output = Command::new("lsblk")
        .args(["-dno", column, device])
        .output()
        .expect("run lsblk");
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

/// Checks what every new medium has.
fn check_medium(blank: &BlankLoop, root: &Path, table: Table, label: &str) {
    let partition = format!("{}p1", blank.device());
    let (partition_table, partition_type) = match table {
        Table::Mbr => ("dos", "0x7"),
        Table::Gpt => ("gpt", "ebd0a0a2-b9e5-4433-87c0-68b6b72699c7"),
    };
    assert_eq!(lsblk("FSTYPE", &partition), "exfat");
    assert_eq!(lsblk("LABEL", &partition), label);
    assert_eq!(lsblk("PTTYPE", blank.device()), partition_table);
    assert_eq!(lsblk("PARTTYPE", &partition), partition_type);
    assert_eq!(lsblk("MOUNTPOINTS", &partition), root.to_str().unwrap());
    // One partition, over the whole device apart from the alignment and, for GPT, the table.
    let disk_size: u64 = lsblk("SIZE --bytes", blank.device()).parse().unwrap_or(0);
    let size: u64 = Command::new("lsblk")
        .args(["-dnbo", "SIZE", &partition])
        .output()
        .map(|output| {
            String::from_utf8_lossy(&output.stdout)
                .trim()
                .parse()
                .unwrap()
        })
        .unwrap();
    assert!(size + 2 * MIB >= disk_size, "{size} of {disk_size}");
    assert!(
        !Path::new(&format!("{}p2", blank.device())).exists(),
        "only one partition"
    );

    assert_eq!(
        config::load(&RealFs, root).unwrap(),
        Loaded::Ready(Config::new())
    );
    assert!(root.join("backup").is_dir());
}

fn formats(table: Table, label: &str) {
    let blank = BlankLoop::new(64 * MIB);

    let root = format(&blank, table, label).expect("formatting works");

    check_medium(&blank, &root, table, label);
}

#[test]
#[ignore = "needs sudo, loop devices and udisks2"]
fn formats_exfat() {
    formats(Table::Mbr, "TEST-EXFAT");
}

#[test]
#[ignore = "needs sudo, loop devices and udisks2"]
fn formats_with_gpt() {
    formats(Table::Gpt, "TEST-GPT");
}

#[test]
#[ignore = "needs sudo, loop devices and udisks2"]
fn formats_a_medium_again_after_unmounting_it() {
    let blank = BlankLoop::new(64 * MIB);
    let first = format(&blank, Table::Mbr, "TEST-FIRST").unwrap();
    std::fs::write(first.join("holiday.jpg"), b"old").unwrap();
    blank.keep_attached();

    let root = format(&blank, Table::Mbr, "TEST-AGAIN").unwrap();

    check_medium(&blank, &root, Table::Mbr, "TEST-AGAIN");
    assert!(!root.join("holiday.jpg").exists());
}

/// The desktop mounts a stick that was blank by itself, and shows an error if Babawus does so
/// first (I-211).
#[test]
#[ignore = "needs sudo, loop devices and udisks2"]
fn the_desktop_may_mount_the_new_medium() {
    let blank = BlankLoop::new(64 * MIB);
    let partition = format!("{}p1", blank.device());
    let desktop = std::thread::spawn(move || {
        let start = Instant::now();
        while start.elapsed() < WAIT {
            // It fails until the file system is there.
            let mounted = Command::new("udisksctl")
                .args(["mount", "--no-user-interaction", "-b", &partition])
                .output()
                .expect("run udisksctl");
            if mounted.status.success() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    });

    let root = format(&blank, Table::Mbr, "TEST-DESK").expect("formatting works");

    assert!(desktop.join().unwrap(), "the desktop's mount works");
    check_medium(&blank, &root, Table::Mbr, "TEST-DESK");
}

#[test]
#[ignore = "needs sudo, loop devices and udisks2"]
fn an_invalid_label_changes_nothing() {
    let blank = BlankLoop::new(64 * MIB);

    let error = format(&blank, Table::Mbr, "TOO-LONG-LABEL").unwrap_err();

    assert!(matches!(error, FormatError::InvalidLabel));
    assert!(error.nothing_erased());
    assert_eq!(lsblk("PTTYPE", blank.device()), "");
}

#[test]
#[ignore = "needs udisks2"]
fn a_drive_that_is_not_attached_is_refused() {
    let udisks = RealSticks::connect().expect("connect to udisks2");
    let error = udisks.format(&Drive::default(), "BACKUP-A").unwrap_err();
    assert!(matches!(
        error,
        FormatError::Refused(babawus_core::format::Refusal::Gone)
    ));
    assert!(error.nothing_erased());
}

#[test]
fn only_a_failed_unmount_leaves_the_data() {
    let failed = |step| FormatError::Failed {
        step,
        error: babawus_core::error::Kind::Failed.into(),
    };
    assert!(failed(Step::Unmount).nothing_erased());
    for step in [Step::Partition, Step::Format, Step::Mount, Step::Prepare] {
        assert!(!failed(step).nothing_erased(), "{step:?}");
    }
}
