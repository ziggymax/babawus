//! The fixed layout of a medium, and replacing Babawus's own files on it safely.
//!
//! See "Layout of a Babawus medium" in Requirements.md.

use crate::error;
use std::path::Path;

use crate::fs::{FileKind, FileSystem};

/// Where everything of Babawus's own is.
pub const BABAWUS_FOLDER: &str = ".babawus";
pub const CONFIG_FILE: &str = ".babawus/babawus_config";
pub const LOG_FILE: &str = ".babawus/babawus_log.txt";
pub const LOCK_FILE: &str = ".babawus/lock";
pub const TEMP_FOLDER: &str = ".babawus/tmp";
pub const BACKUP_FOLDER: &str = "backup";

const REPLACEMENT: &str = "replacement";

/// Makes Babawus's folders on the medium, where they aren't there yet.
pub(crate) fn make_folders(medium: &dyn FileSystem, root: &Path) -> error::Result<()> {
    for folder in [BABAWUS_FOLDER, BACKUP_FOLDER] {
        let folder = root.join(folder);
        if let Err(error) = medium.create_dir(&folder) {
            let there = error.kind() == error::Kind::AlreadyExists
                && medium.metadata(&folder)?.kind == FileKind::Dir;
            if !there {
                return Err(error);
            }
        }
    }
    Ok(())
}

/// Reads a whole file.
pub fn read_file(fs: &dyn FileSystem, path: &Path) -> error::Result<Vec<u8>> {
    let mut data = Vec::new();
    fs.open(path)?.read_to_end(&mut data)?;
    Ok(data)
}

/// Replaces the file `relative`, which is relative to `root`, without ever writing it in place.
/// An interruption leaves either the old file or the new one. The caller holds the medium's lock.
pub(crate) fn replace_file(
    medium: &dyn FileSystem,
    root: &Path,
    relative: &str,
    data: &[u8],
) -> error::Result<()> {
    let folder = root.join(TEMP_FOLDER);
    match medium.create_dir(&folder) {
        Err(error) if error.kind() != error::Kind::AlreadyExists => return Err(error),
        _ => {}
    }
    let temp = folder.join(REPLACEMENT);
    match medium.remove_file(&temp) {
        Err(error) if error.kind() != error::Kind::NotFound => return Err(error),
        _ => {}
    }
    let result =
        write_temp(medium, &temp, data).and_then(|()| medium.rename(&temp, &root.join(relative)));
    if result.is_err() {
        // If this fails too, the next run empties the folder anyway.
        let _ = medium.remove_file(&temp);
    }
    result?;
    medium.sync_medium(root)
}

fn write_temp(medium: &dyn FileSystem, temp: &Path, data: &[u8]) -> error::Result<()> {
    let mut file = medium.create_new(temp)?;
    file.write_all(data)?;
    file.sync()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::SystemTime;

    use super::*;
    use crate::fs::fake::FakeFs;

    const FILE: &str = ".babawus/file";

    fn medium() -> FakeFs {
        let medium = FakeFs::exfat();
        medium.add_file("/medium/.babawus/file", b"old", SystemTime::UNIX_EPOCH);
        medium
    }

    fn root() -> PathBuf {
        PathBuf::from("/medium")
    }

    fn content(medium: &FakeFs) -> Vec<u8> {
        read_file(medium, &root().join(FILE)).unwrap()
    }

    fn replace(medium: &FakeFs) -> error::Result<()> {
        replace_file(medium, &root(), FILE, b"new")
    }

    #[test]
    fn replaces_the_file_and_leaves_nothing_behind() {
        let medium = medium();

        replace(&medium).unwrap();

        assert_eq!(content(&medium), b"new");
        let temp = medium.read_dir(&root().join(TEMP_FOLDER)).unwrap();
        assert!(temp.is_empty());
    }

    #[test]
    fn a_leftover_temporary_file_does_not_get_in_the_way() {
        let medium = medium();
        let leftover = root().join(TEMP_FOLDER).join(REPLACEMENT);
        medium.add_file(&leftover, b"junk", SystemTime::UNIX_EPOCH);

        replace(&medium).unwrap();

        assert_eq!(content(&medium), b"new");
    }

    #[test]
    fn a_full_medium_leaves_the_old_file_and_no_temporary_file() {
        let medium = medium();
        medium.set_capacity(4);

        let error = replace(&medium).unwrap_err();

        assert_eq!(error.kind(), error::Kind::NoSpace);
        assert_eq!(content(&medium), b"old");
        assert!(
            medium
                .read_dir(&root().join(TEMP_FOLDER))
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn pulling_the_medium_at_any_step_leaves_a_whole_file() {
        let steps = {
            let medium = medium();
            replace(&medium).unwrap();
            medium.steps()
        };
        for step in 1..=steps {
            for lose_unflushed in [false, true] {
                let medium = medium();
                medium.pull_at_step(step);

                assert!(replace(&medium).is_err(), "step {step}");

                if lose_unflushed {
                    medium.reinsert_losing_unflushed();
                } else {
                    medium.reinsert();
                }
                let content = content(&medium);
                assert!(content == b"old" || content == b"new", "step {step}");
            }
        }
    }

    #[test]
    fn the_temporary_file_is_flushed_before_it_is_renamed() {
        let steps = {
            let medium = medium();
            replace(&medium).unwrap();
            medium.steps()
        };
        let flushed_at = |step| {
            let medium = medium();
            medium.pull_at_step(step);
            let _ = replace(&medium);
            medium.reinsert();
            let temp = root().join(TEMP_FOLDER).join(REPLACEMENT);
            let written = read_file(&medium, &temp).is_ok_and(|data| data == b"new");
            written && medium.content_is_flushed(&temp)
        };

        assert!((1..=steps).any(flushed_at));
    }

    #[test]
    fn once_it_has_returned_the_new_file_survives_being_pulled() {
        let medium = medium();

        replace(&medium).unwrap();
        medium.pull_at_step(medium.steps() + 1);
        let _ = medium.remove_file(&root().join(FILE));
        medium.reinsert_losing_unflushed();

        assert_eq!(content(&medium), b"new");
    }
}
