use std::time::SystemTime;

use super::*;
use crate::config::Loaded;
use crate::fs::fake::FakeFs;
use crate::media::Block;
use crate::medium::CONFIG_FILE;
use crate::ports::fake::UTC;

const STICK: &str = "/org/freedesktop/UDisks2/drives/Kingston";
const STICK_ID: &str = "Kingston-DataTraveler-3.0-08606E694BE4E320B7282A6C";
const DISK: &str = "/org/freedesktop/UDisks2/drives/VBOX_HARDDISK";
const DISK_ID: &str = "VBOX-HARDDISK-VBb559a512";
const SDB: &str = "/org/freedesktop/UDisks2/block_devices/sdb";
const SDB1: &str = "/org/freedesktop/UDisks2/block_devices/sdb1";
const SDB2: &str = "/org/freedesktop/UDisks2/block_devices/sdb2";
const GIB: u64 = 1024 * 1024 * 1024;
const TIB: u64 = 1024 * GIB;

fn stick() -> Drive {
    Drive {
        object_path: STICK.to_owned(),
        id: STICK_ID.to_owned(),
        size: 16 * GIB,
        removable: true,
        connection_bus: "usb".to_owned(),
        ..Drive::default()
    }
}

fn block(path: &str, drive: &str, partition_of: Option<&str>) -> Block {
    Block {
        object_path: path.to_owned(),
        drive: drive.to_owned(),
        partition_of: partition_of.map(str::to_owned),
        size: 16 * GIB,
        ..Block::default()
    }
}

/// The stick, with two partitions, of which the first is mounted where the desktop mounts it.
fn snapshot() -> Snapshot {
    let mut mounted = block(SDB1, STICK, Some(SDB));
    mounted.mount_points = vec![PathBuf::from("/media/usera/BACKUP-A")];
    Snapshot {
        drives: vec![
            stick(),
            Drive {
                object_path: DISK.to_owned(),
                id: DISK_ID.to_owned(),
                ..Drive::default()
            },
        ],
        volumes: Vec::new(),
        blocks: vec![
            block("/org/freedesktop/UDisks2/block_devices/sda", DISK, None),
            block(SDB, STICK, None),
            mounted,
            block(SDB2, STICK, Some(SDB)),
        ],
    }
}

fn changed(change: impl FnOnce(&mut Snapshot)) -> Snapshot {
    let mut snapshot = snapshot();
    change(&mut snapshot);
    snapshot
}

fn block_mut<'a>(snapshot: &'a mut Snapshot, path: &str) -> &'a mut Block {
    snapshot
        .blocks
        .iter_mut()
        .find(|block| block.object_path == path)
        .unwrap()
}

#[test]
fn a_usb_stick_can_be_formatted_and_its_mounted_file_systems_are_unmounted_first() {
    let target = snapshot().target(&stick()).unwrap();

    assert_eq!(target.drive, stick());
    assert_eq!(target.disk, SDB);
    assert_eq!(target.table, Table::Mbr);
    assert_eq!(target.mounted, [SDB1]);
    assert_eq!(target.partitions, [SDB1, SDB2]);
}

#[test]
fn only_usb_media_are_offered() {
    let snapshot = snapshot();

    let offered: Vec<_> = snapshot
        .formattable()
        .into_iter()
        .map(|target| target.drive.id)
        .collect();

    assert_eq!(offered, [STICK_ID]);
    assert_eq!(
        snapshot.target(&snapshot.drives[1]),
        Err(Refusal::NotUsbMedium)
    );
}

#[test]
fn a_drive_that_has_gone_is_refused() {
    let gone = changed(|snapshot| snapshot.drives.retain(|drive| drive.id != STICK_ID));
    assert_eq!(gone.target(&stick()), Err(Refusal::Gone));
    // Less can be checked again of a drive without an ID, so it is never offered.
    let no_id = changed(|snapshot| snapshot.drives[0].id.clear());
    assert_eq!(no_id.target(&no_id.drives[0]), Err(Refusal::Gone));
    assert!(no_id.formattable().is_empty());
}

#[test]
fn of_two_drives_with_the_same_id_each_is_its_own_target() {
    let twin = Drive {
        object_path: "/org/freedesktop/UDisks2/drives/Kingston_1".to_owned(),
        ..stick()
    };
    let sdc = "/org/freedesktop/UDisks2/block_devices/sdc";
    let snapshot = changed(|snapshot| {
        snapshot.drives.push(twin.clone());
        snapshot.blocks.push(block(sdc, &twin.object_path, None));
    });

    assert_eq!(snapshot.target(&stick()).unwrap().disk, SDB);
    assert_eq!(snapshot.target(&twin).unwrap().disk, sdc);
    let disks: Vec<_> = snapshot
        .formattable()
        .into_iter()
        .map(|target| target.disk)
        .collect();
    assert_eq!(disks, [SDB, sdc]);
}

#[test]
fn sticks_that_udisks2_takes_for_one_drive_are_refused() {
    let sdc = "/org/freedesktop/UDisks2/block_devices/sdc";
    let snapshot = changed(|snapshot| snapshot.blocks.push(block(sdc, STICK, None)));

    assert_eq!(snapshot.target(&stick()), Err(Refusal::SeveralDisks));
    assert!(snapshot.formattable().is_empty());
}

#[test]
fn another_drive_that_was_given_the_same_path_is_refused() {
    let other_id = changed(|snapshot| snapshot.drives[0].id = "Another-Stick".to_owned());
    assert_eq!(other_id.target(&stick()), Err(Refusal::Gone));
    let other_size = changed(|snapshot| snapshot.drives[0].size = 32 * GIB);
    assert_eq!(other_size.target(&stick()), Err(Refusal::Gone));
}

#[test]
fn a_drive_that_is_not_a_usb_medium_is_refused() {
    let fixed = changed(|snapshot| snapshot.drives[0].removable = false);
    assert_eq!(fixed.target(&fixed.drives[0]), Err(Refusal::NotUsbMedium));
    let empty_slot = changed(|snapshot| snapshot.drives[0].size = 0);
    assert_eq!(
        empty_slot.target(&empty_slot.drives[0]),
        Err(Refusal::NotUsbMedium)
    );
    assert!(empty_slot.formattable().is_empty());
}

#[test]
fn a_drive_whose_disk_is_not_reported_is_refused() {
    let snapshot = changed(|snapshot| snapshot.blocks.retain(|block| block.object_path != SDB));
    assert_eq!(snapshot.target(&stick()), Err(Refusal::NoDisk));
}

#[test]
fn a_drive_that_belongs_to_the_system_is_refused() {
    let snapshot = changed(|snapshot| block_mut(snapshot, SDB2).hint_system = true);
    assert_eq!(snapshot.target(&stick()), Err(Refusal::System));
    assert!(snapshot.formattable().is_empty());
}

#[test]
fn a_drive_with_a_partition_in_use_is_refused() {
    for place in ["/", "/home", "/mnt/stick", "/media", "/srv/media/usera/X"] {
        let snapshot = changed(|snapshot| {
            block_mut(snapshot, SDB2).mount_points = vec![PathBuf::from(place)];
        });
        assert_eq!(snapshot.target(&stick()), Err(Refusal::InUse), "{place}");
    }
    let snapshot = changed(|snapshot| block_mut(snapshot, SDB2).held = true);
    assert_eq!(snapshot.target(&stick()), Err(Refusal::InUse));
    let snapshot = changed(|snapshot| block_mut(snapshot, SDB).held = true);
    assert_eq!(snapshot.target(&stick()), Err(Refusal::InUse));
}

#[test]
fn file_systems_mounted_by_the_desktop_do_not_count_as_in_use() {
    let snapshot = changed(|snapshot| {
        block_mut(snapshot, SDB2).mount_points = vec![
            PathBuf::from("/run/media/usera/SPARE"),
            PathBuf::from("/media/userb/SPARE"),
        ];
    });

    let target = snapshot.target(&stick()).unwrap();

    assert_eq!(target.mounted, [SDB1, SDB2]);
}

#[test]
fn a_device_over_2_tib_gets_gpt() {
    assert_eq!(Table::for_size(16 * GIB), Table::Mbr);
    assert_eq!(Table::for_size(2 * TIB), Table::Mbr);
    assert_eq!(Table::for_size(2 * TIB + 1), Table::Gpt);
    let large = changed(|snapshot| block_mut(snapshot, SDB).size = 4 * TIB);
    assert_eq!(large.target(&stick()).unwrap().table, Table::Gpt);
}

#[test]
fn partition_types_are_for_exfat() {
    assert_eq!(Table::Mbr.partition_type(), "0x07");
    assert_eq!(
        Table::Gpt.partition_type(),
        "ebd0a0a2-b9e5-4433-87c0-68b6b72699c7"
    );
}

#[test]
fn labels_have_up_to_11_letters_digits_and_dashes() {
    for good in ["BACKUP-A", "a", "Backup-2026", "12345678901", "-"] {
        assert!(label_is_valid(good), "{good}");
    }
    for bad in [
        "",
        "123456789012",
        "BACKUP A",
        "BACKUP_A",
        "BÄCKUP",
        "BACKUP/A",
        "BACKUP.A",
    ] {
        assert!(!label_is_valid(bad), "{bad}");
    }
}

#[test]
fn the_suggested_label_is_the_first_one_not_in_use() {
    assert_eq!(suggest_label([]), "BACKUP-A");
    assert_eq!(suggest_label(["BACKUP-A", "Photos"]), "BACKUP-B");
    assert_eq!(suggest_label(["backup-a", "BACKUP-C"]), "BACKUP-B");
    let all: Vec<String> = ('A'..='Z')
        .map(|letter| format!("BACKUP-{letter}"))
        .collect();
    let mut in_use: Vec<&str> = all.iter().map(String::as_str).collect();
    assert_eq!(suggest_label(in_use.iter().copied()), "BACKUP-1");
    in_use.push("BACKUP-1");
    assert_eq!(suggest_label(in_use), "BACKUP-2");
    assert!(label_is_valid(&suggest_label([])));
}

fn root() -> PathBuf {
    PathBuf::from("/media/usera/BACKUP-A")
}

fn new_medium() -> FakeFs {
    let medium = FakeFs::exfat();
    medium.add_dir_on_device(root(), 0);
    medium
}

#[test]
fn a_prepared_medium_has_the_folders_and_a_new_configuration() {
    let medium = new_medium();

    prepare(&medium, &UTC, &root()).unwrap();

    assert!(medium.metadata(&root().join("backup")).is_ok());
    assert_eq!(
        config::load(&medium, &root()).unwrap(),
        Loaded::Ready(Config::new())
    );
}

#[test]
fn preparing_reports_a_failure() {
    let medium = new_medium();
    medium.add_file(root().join("backup"), b"", SystemTime::UNIX_EPOCH);

    let error = prepare(&medium, &UTC, &root()).unwrap_err();

    assert_eq!(error.kind(), error::Kind::AlreadyExists);
    assert!(medium.metadata(&root().join(CONFIG_FILE)).is_err());
}
