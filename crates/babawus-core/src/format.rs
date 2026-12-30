//! Formatting a medium: which drives may be formatted, the label, the partition table, and
//! preparing the new file system.
//!
//! See "Format USB media" and "Formatting a medium" in Requirements.md. The calls that format are in
//! [`crate::ports::Sticks`], which follows the plan worked out here.

use crate::error;
use std::path::{Path, PathBuf};

use crate::config::{self, Config, EntryError};
use crate::fs::FileSystem;
use crate::media::{Drive, Snapshot};
use crate::medium::BACKUP_FOLDER;
use crate::ports::Clock;

/// The longest label: the exFAT limit.
pub const MAX_LABEL: usize = 11;

const LABEL_STEM: &str = "BACKUP-";

/// A device larger than this gets a GPT partition table instead of MBR.
const MBR_LIMIT: u64 = 2 * 1024 * 1024 * 1024 * 1024;

/// Where a desktop mounts removable media. A file system mounted anywhere else is in use by
/// the system or by someone who set it up by hand, so its drive is not offered.
const MEDIA_FOLDERS: [&str; 2] = ["/media/", "/run/media/"];

/// The `.babawus` folder.
const BABAWUS_FOLDER: &str = ".babawus";

/// The partition table that formatting writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Table {
    Mbr,
    Gpt,
}

impl Table {
    /// MBR, or GPT if the device is larger than 2 TiB.
    pub fn for_size(size: u64) -> Self {
        if size > MBR_LIMIT {
            Self::Gpt
        } else {
            Self::Mbr
        }
    }

    /// The partition type for an exFAT file system.
    pub fn partition_type(self) -> &'static str {
        match self {
            Self::Mbr => "0x07",
            // Microsoft basic data.
            Self::Gpt => "ebd0a0a2-b9e5-4433-87c0-68b6b72699c7",
        }
    }
}

/// Whether `label` can be given to a medium: 1 to 11 characters, using letters, digits and `-`.
pub fn label_is_valid(label: &str) -> bool {
    (1..=MAX_LABEL).contains(&label.len())
        && label
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

/// A label for a new medium that no medium in `in_use` has: `BACKUP-A`, then `BACKUP-B` and so
/// on. Labels are compared without regard to case, as exFAT does.
pub fn suggest_label<'a>(in_use: impl IntoIterator<Item = &'a str>) -> String {
    let in_use: Vec<String> = in_use.into_iter().map(str::to_ascii_uppercase).collect();
    let free = |label: &String| !in_use.contains(label);
    let letters = ('A'..='Z').map(|letter| format!("{LABEL_STEM}{letter}"));
    let numbers = (1..).map(|number| format!("{LABEL_STEM}{number}"));
    letters
        .chain(numbers)
        .find(free)
        .expect("the numbers never run out")
}

/// A drive that may be formatted, and what has to happen to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub drive: Drive,
    /// The object path of the whole disk.
    pub disk: String,
    pub table: Table,
    /// The object paths of the file systems on the drive that are mounted, and are unmounted
    /// first.
    pub mounted: Vec<String>,
    /// The object paths of the partitions on the disk. Their signatures are wiped before the
    /// new partition table is written: otherwise the new partition, which starts where an old
    /// one did, shows the old file system, and the desktop may mount it while it is formatted.
    pub partitions: Vec<String>,
}

/// Why a drive may not be formatted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The drive has been removed, or another one has taken its place.
    Gone,
    NotUsbMedium,
    /// udisks2 hasn't reported the drive's whole disk.
    NoDisk,
    /// The drive has more than one whole disk: udisks2 takes sticks that report the same serial
    /// number for one drive, so which of them is meant can't be told (I-208).
    SeveralDisks,
    /// udisks2 counts the drive as part of the system.
    System,
    /// A partition on the drive is in use other than as a medium.
    InUse,
}

impl Snapshot {
    /// The drives that may be formatted, mounted or not.
    pub fn formattable(&self) -> Vec<Target> {
        let mut targets: Vec<_> = self
            .drives
            .iter()
            .filter_map(|drive| self.target(drive).ok())
            .collect();
        targets.sort_by(|a, b| a.drive.object_path.cmp(&b.drive.object_path));
        targets
    }

    /// Checks that `drive` may be formatted, and works out what has to happen to it. This is
    /// done again right before formatting.
    ///
    /// The drive must still be there exactly as it was reported when it was chosen. Its object
    /// path tells it from every other attached drive, which its ID doesn't (I-208); its ID, size
    /// and the rest tell it from a drive that has been given the same path since. A drive
    /// without an ID is never offered, because less of that check is left.
    pub fn target(&self, drive: &Drive) -> Result<Target, Refusal> {
        let drive = self
            .drives
            .iter()
            .find(|each| *each == drive && !each.id.is_empty())
            .ok_or(Refusal::Gone)?;
        if !drive.is_usb_medium() {
            return Err(Refusal::NotUsbMedium);
        }
        let blocks: Vec<_> = self
            .blocks
            .iter()
            .filter(|block| block.drive == drive.object_path)
            .collect();
        let mut disks = blocks.iter().filter(|block| block.partition_of.is_none());
        let disk = disks.next().ok_or(Refusal::NoDisk)?;
        if disks.next().is_some() {
            return Err(Refusal::SeveralDisks);
        }
        if blocks.iter().any(|block| block.hint_system) {
            return Err(Refusal::System);
        }
        let mounted_elsewhere = |point: &PathBuf| {
            let point = point.as_os_str().as_encoded_bytes();
            !MEDIA_FOLDERS
                .iter()
                .any(|folder| point.starts_with(folder.as_bytes()))
        };
        if blocks
            .iter()
            .any(|block| block.held || block.mount_points.iter().any(mounted_elsewhere))
        {
            return Err(Refusal::InUse);
        }
        Ok(Target {
            drive: drive.clone(),
            disk: disk.object_path.clone(),
            table: Table::for_size(disk.size),
            mounted: blocks
                .iter()
                .filter(|block| !block.mount_points.is_empty())
                .map(|block| block.object_path.clone())
                .collect(),
            partitions: blocks
                .iter()
                .filter(|block| block.partition_of.as_ref() == Some(&disk.object_path))
                .map(|block| block.object_path.clone())
                .collect(),
        })
    }
}

/// Prepares a newly formatted, mounted file system at `root` for Babawus: creates the folders
/// and a new configuration.
pub fn prepare(medium: &dyn FileSystem, clock: &dyn Clock, root: &Path) -> error::Result<()> {
    for folder in [BABAWUS_FOLDER, BACKUP_FOLDER] {
        medium.create_dir(&root.join(folder))?;
    }
    config::save(medium, clock, root, &Config::new()).map_err(|error| match error {
        EntryError::Io(error) => error,
        other => error::Error::failed(format!("the new configuration is not valid: {other:?}")),
    })
}

#[cfg(test)]
mod tests;
