use std::path::PathBuf;

use super::*;
use crate::error::Error;
use crate::media::{Block, Drive};

fn en() -> Language {
    crate::language::testing::english()
}
const STICK: &str = "/org/freedesktop/UDisks2/drives/Kingston";
const STICK_ID: &str = "Kingston-DataTraveler-3.0-08606E694BE4E320B7282A6C";
const OTHER: &str = "/org/freedesktop/UDisks2/drives/SanDisk";
const OTHER_ID: &str = "SanDisk-Cruzer-1234";
const SDB: &str = "/org/freedesktop/UDisks2/block_devices/sdb";
const SDB1: &str = "/org/freedesktop/UDisks2/block_devices/sdb1";
const SDB2: &str = "/org/freedesktop/UDisks2/block_devices/sdb2";
const SDC: &str = "/org/freedesktop/UDisks2/block_devices/sdc";
const SDC1: &str = "/org/freedesktop/UDisks2/block_devices/sdc1";

fn drive(object_path: &str, id: &str, vendor: &str, model: &str) -> Drive {
    Drive {
        object_path: object_path.to_owned(),
        id: id.to_owned(),
        vendor: vendor.to_owned(),
        model: model.to_owned(),
        size: 15_502_147_584,
        removable: true,
        connection_bus: "usb".to_owned(),
        can_power_off: true,
    }
}

fn block(path: &str, drive: &str, partition_of: Option<&str>) -> Block {
    Block {
        object_path: path.to_owned(),
        drive: drive.to_owned(),
        partition_of: partition_of.map(str::to_owned),
        ..Block::default()
    }
}

fn volume(path: &str, drive: &str, label: &str, file_system: &str, mounted: bool) -> Volume {
    Volume {
        object_path: path.to_owned(),
        drive: drive.to_owned(),
        label: label.to_owned(),
        file_system: file_system.to_owned(),
        mount_point: mounted.then(|| PathBuf::from(format!("/media/anna/{label}"))),
        ..Volume::default()
    }
}

/// A Kingston stick with a Babawus medium and an unmounted NTFS partition, and a SanDisk stick
/// with nothing on it.
fn snapshot() -> Snapshot {
    Snapshot {
        drives: vec![
            drive(STICK, STICK_ID, "Kingston", "DataTraveler 3.0"),
            drive(OTHER, OTHER_ID, "", " "),
        ],
        volumes: vec![
            volume(SDB1, STICK, "BACKUP-A", "exfat", true),
            volume(SDB2, STICK, "DATA", "ntfs", false),
        ],
        blocks: vec![
            block(SDB, STICK, None),
            block(SDB1, STICK, Some(SDB)),
            block(SDB2, STICK, Some(SDB)),
            block(SDC, OTHER, None),
        ],
    }
}

fn babawus() -> HashSet<String> {
    HashSet::from([SDB1.to_owned()])
}

/// What the format view says about the drive at `path` in `snapshot`.
fn choice(snapshot: &Snapshot, path: &str) -> Option<DriveChoice> {
    drive_choice(snapshot, snapshot.drive(path)?, &babawus(), en())
}

#[test]
fn a_drive_says_what_is_on_it() {
    assert_eq!(
        choice(&snapshot(), STICK),
        Some(DriveChoice {
            name: "Kingston DataTraveler 3.0 · 15.5 GB".to_owned(),
            contents: "BACKUP-A (exFAT), with Babawus backups; DATA (NTFS), not mounted".to_owned(),
        })
    );
    assert_eq!(
        choice(&snapshot(), OTHER),
        Some(DriveChoice {
            name: "15.5 GB".to_owned(),
            contents: "No file system".to_owned(),
        })
    );
}

#[test]
fn a_drive_that_has_gone_or_may_not_be_formatted_is_not_found() {
    let other = drive(OTHER, OTHER_ID, "", " ");
    let mut gone = snapshot();
    gone.drives.pop();
    assert_eq!(drive_choice(&gone, &other, &babawus(), en()), None);
    let mut in_use = snapshot();
    in_use.blocks[3].hint_system = true;
    assert_eq!(drive_choice(&in_use, &other, &babawus(), en()), None);
}

#[test]
fn a_volume_with_no_label_says_so() {
    let mut snapshot = snapshot();
    snapshot.volumes.push(volume(SDC1, OTHER, "", "vfat", true));
    snapshot.blocks.push(block(SDC1, OTHER, Some(SDC)));

    let choice = choice(&snapshot, OTHER).unwrap();

    assert_eq!(choice.contents, "No name (FAT)");
}

#[test]
fn the_warning_says_what_is_erased_and_that_it_cannot_be_stopped() {
    let choice = choice(&snapshot(), STICK).unwrap();

    let text = warning(&choice, en());

    assert!(
        text.contains("Kingston DataTraveler 3.0 · 15.5 GB"),
        "{text}"
    );
    assert!(text.contains("with Babawus backups"), "{text}");
    assert!(text.contains("every partition"), "{text}");
    assert!(text.contains("can't be stopped"), "{text}");
}

#[test]
fn the_suggested_label_ignores_the_drives_own_labels() {
    assert_eq!(
        suggested_label(&snapshot(), &snapshot().drives[0]),
        "BACKUP-A"
    );
    assert_eq!(
        suggested_label(&snapshot(), &snapshot().drives[1]),
        "BACKUP-B"
    );
}

#[test]
fn a_label_problem_names_the_rule() {
    assert_eq!(label_problem("BACKUP-A", en()), None);
    assert!(label_problem("", en()).is_some());
    assert!(label_problem("MY BACKUP", en()).is_some());
    assert!(label_problem("BACKUP-12345", en()).is_some());
}

#[test]
fn formatting_needs_a_drive_a_valid_label_and_the_checkbox() {
    assert!(can_format(true, "BACKUP-A", true));
    assert!(!can_format(false, "BACKUP-A", true));
    assert!(!can_format(true, "", true));
    assert!(!can_format(true, "BACKUP-A", false));
}

#[test]
fn success_says_to_set_the_stick_up() {
    let shown = result_screen("BACKUP-B", None, en());

    assert!(shown.succeeded);
    assert_eq!(shown.title, "BACKUP-B is ready");
    assert!(shown.detail.contains("each computer and account"));
}

#[test]
fn a_failure_before_erasing_says_nothing_was_changed() {
    let failure = Failure::of(&FormatError::Failed {
        step: Step::Unmount,
        error: Error::new(Kind::Busy, "Device is busy"),
    });

    let shown = result_screen("BACKUP-B", Some(&failure), en());

    assert!(!shown.succeeded);
    assert!(shown.detail.contains("Nothing on the stick was changed. #"));
    assert_eq!(
        shown.message.as_deref(),
        Some("Another program is using it.")
    );
}

#[test]
fn a_failure_after_erasing_says_to_format_again() {
    let failure = Failure::of(&FormatError::Failed {
        step: Step::Format,
        error: Error::failed("mkfs failed"),
    });

    let shown = result_screen("BACKUP-B", Some(&failure), en());

    assert!(shown.detail.contains("Format it again"), "{}", shown.detail);
}

#[test]
fn a_removed_stick_was_not_changed() {
    let failure = Failure::of(&FormatError::Refused(Refusal::Gone));

    let shown = result_screen("BACKUP-B", Some(&failure), en());

    assert_eq!(
        shown.detail,
        "The stick was removed. Nothing on the stick was changed. #41"
    );
    assert_eq!(shown.message, None);
}

#[test]
fn a_failure_while_setting_up_says_the_stick_is_not_ready() {
    let failure = Failure::of(&FormatError::Failed {
        step: Step::Prepare,
        error: Error::new(Kind::NoPermission, "Permission denied"),
    });

    let shown = result_screen("BACKUP-B", Some(&failure), en());

    assert!(shown.detail.starts_with("The stick was formatted, but"));
}
