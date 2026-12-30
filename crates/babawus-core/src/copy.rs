//! Backing up one file: the safe copy, the versioning steps and pruning.
//!
//! See "Handling of file versioning" and "Writing a new copy safely" in Requirements.md.

use crate::error;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

use crate::fs::{FileKind, FileSystem, Metadata, ReadFile, WriteFile};
use crate::medium::TEMP_FOLDER;
use crate::versions::{fits_on, older_version, version_folder, versions_to_remove};

/// Each chunk is flushed before the next, so that progress shows what has reached the medium.
pub const CHUNK_SIZE: usize = 4 * 1024 * 1024;

/// Modification times are compared with this tolerance, because exFAT may store them with less
/// precision than the source file system.
const TIME_TOLERANCE: Duration = Duration::from_secs(2);

/// exFAT can only store times from 1980 to 2107, in seconds since 1970. The driver silently moves
/// any other time to the nearest it can store.
const EXFAT_EARLIEST: u64 = 315_532_800;
const EXFAT_LATEST: u64 = 4_354_819_199;

/// Why a file was skipped. The run goes on with the next file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skip {
    Unreadable,
    /// The source file or folder was there when the run found it, and then disappeared.
    Disappeared,
    NotWritable,
    TypeConflict,
    ChangedDuringCopy,
    VersionNameTooLong,
    /// Any other error the file system reported while writing.
    WriteError,
    NameInvalidChars,
    /// The name ends with a dot or a space; the code keeps its old name.
    NameTrailingDot,
    NameNotUtf8,
    /// A name Windows keeps for a device, such as `CON` or `LPT1.txt`.
    NameReserved,
    PathTooLong,
    /// The name has the form of a version folder.
    VersionFolderForm,
    /// On exFAT, the name differs only in case from one that comes first.
    CaseClash,
    /// A selected file or folder does not exist any more.
    SelectionMissing,
    /// A selected path points outside the home folder.
    OutsideHome,
    /// A selected file or folder is a link, or a special file. Below a selected folder, those are
    /// left out without a report.
    SelectionLink,
    /// There is no room for it on the medium.
    DoesNotFit,
}

impl Skip {
    /// The name can't be stored on the medium. See "Names that cannot be stored" in
    /// Requirements.md.
    pub fn is_name(self) -> bool {
        matches!(
            self,
            Self::NameInvalidChars
                | Self::NameTrailingDot
                | Self::NameNotUtf8
                | Self::NameReserved
                | Self::PathTooLong
                | Self::VersionFolderForm
                | Self::CaseClash
        )
    }

    /// The fixed code in the log.
    pub fn code(self) -> &'static str {
        match self {
            Self::Unreadable => "UNREADABLE",
            Self::Disappeared => "DISAPPEARED",
            Self::NotWritable => "NOT_WRITABLE",
            Self::TypeConflict => "TYPE_CONFLICT",
            Self::ChangedDuringCopy => "CHANGED_DURING_COPY",
            Self::VersionNameTooLong => "VERSION_NAME_TOO_LONG",
            Self::WriteError => "WRITE_ERROR",
            Self::NameInvalidChars => "NAME_INVALID_CHARS",
            Self::NameTrailingDot => "NAME_TRAILING_DOT",
            Self::NameNotUtf8 => "NAME_NOT_UTF8",
            Self::NameReserved => "NAME_RESERVED",
            Self::PathTooLong => "PATH_TOO_LONG",
            Self::VersionFolderForm => "VERSION_FOLDER_FORM",
            Self::CaseClash => "CASE_CLASH",
            Self::SelectionMissing => "SELECTION_MISSING",
            Self::OutsideHome => "OUTSIDE_HOME",
            Self::SelectionLink => "SELECTION_LINK",
            Self::DoesNotFit => "DOES_NOT_FIT",
        }
    }
}

/// The space that copying files leaves free on the medium, in bytes: enough for Babawus's own
/// lock, log and configuration, without which not even the next run could start. The log is below
/// 1 MB, and is written anew when it is trimmed.
pub const RESERVE: u64 = 4 * 1024 * 1024;

/// Why the whole run has to stop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    MediumFull,
    MediumGone,
    CannotWrite,
}

/// What pruning a version folder did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pruned {
    pub removed: u64,
    /// Some older versions could not be removed. The next run tries again.
    pub failed: bool,
}

/// What became of a visited file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Visit {
    Unchanged(Pruned),
    Copied(Pruned),
    Skipped(Skip),
    Cancelled,
}

/// The time a file with modification time `time` gets on the medium: exFAT only stores the
/// years 1980 to 2107.
fn stored_time(time: SystemTime) -> SystemTime {
    let seconds = |seconds| SystemTime::UNIX_EPOCH + Duration::from_secs(seconds);
    time.clamp(seconds(EXFAT_EARLIEST), seconds(EXFAT_LATEST))
}

/// Whether the source file differs from its newest copy on the medium.
pub(crate) fn differs(source: &Metadata, copy: &Metadata) -> bool {
    let source_time = stored_time(source.modified);
    let difference = source_time
        .duration_since(copy.modified)
        .or_else(|_| copy.modified.duration_since(source_time))
        .unwrap_or(Duration::MAX);
    source.len != copy.len || difference > TIME_TOLERANCE
}

enum Copy {
    Done(PathBuf),
    Changed,
    Failed(Skip),
    Cancelled,
}

/// Backs up files to one medium during one run.
pub struct FileCopier<'a> {
    pub source: &'a dyn FileSystem,
    pub medium: &'a dyn FileSystem,
    /// The root folder of the medium.
    pub root: PathBuf,
    /// The number of older versions to keep of each file.
    pub keep: usize,
    /// The current time for the names of older versions. See
    /// [`version_timestamp`](crate::time::version_timestamp).
    pub now: &'a dyn Fn() -> String,
    pub cancel: &'a AtomicBool,
    next_temp: u64,
}

impl<'a> FileCopier<'a> {
    pub fn new(
        source: &'a dyn FileSystem,
        medium: &'a dyn FileSystem,
        root: PathBuf,
        keep: usize,
        now: &'a dyn Fn() -> String,
        cancel: &'a AtomicBool,
    ) -> Self {
        Self {
            source,
            medium,
            root,
            keep,
            now,
            cancel,
            next_temp: 0,
        }
    }

    fn temp_folder(&self) -> PathBuf {
        self.root.join(TEMP_FOLDER)
    }

    /// Empties the temporary folder, at the start of a run.
    pub fn empty_temp_folder(&self) -> Result<(), Stop> {
        let folder = self.temp_folder();
        match self.medium.create_dir(&folder) {
            Err(error) if error.kind() != error::Kind::AlreadyExists => {
                return Err(self.stop(&error));
            }
            _ => {}
        }
        let entries = self
            .medium
            .read_dir(&folder)
            .map_err(|error| self.stop(&error))?;
        for entry in entries {
            let path = folder.join(entry);
            self.medium
                .remove_file(&path)
                .map_err(|error| self.stop(&error))?;
        }
        Ok(())
    }

    /// Flushes everything to the medium, at the end of a run and before the verdict.
    pub fn flush_medium(&self) -> Result<(), Stop> {
        self.medium
            .sync_medium(&self.root)
            .map_err(|_| Stop::MediumGone)
    }

    /// Backs up the file `source` to `target`, which is relative to the root of the medium, and
    /// prunes its version folder, before the copy as well as after it. `progress` gets the number of bytes of this file that have
    /// reached the medium, and starts again from 0 if the copy has to be repeated.
    pub fn visit(
        &mut self,
        source: &Path,
        target: &Path,
        progress: &mut dyn FnMut(u64),
    ) -> Result<Visit, Stop> {
        let target = self.root.join(target);
        let source_metadata = match self.source.metadata(source) {
            Ok(metadata) => metadata,
            Err(error) => return Ok(Visit::Skipped(source_skip(&error))),
        };
        let existing = match self.medium.metadata(&target) {
            Ok(metadata) if metadata.kind != FileKind::File => {
                return Ok(Visit::Skipped(Skip::TypeConflict));
            }
            Ok(metadata) => Some(metadata),
            Err(error) if error.kind() == error::Kind::NotFound => None,
            Err(error) => return self.skip_or_stop(&error).map(Visit::Skipped),
        };
        if let Some(copy) = &existing
            && !differs(&source_metadata, copy)
        {
            return self.prune(&target).map(Visit::Unchanged);
        }
        if existing.is_some() && self.version_plan(&target)?.is_none() {
            return Ok(Visit::Skipped(Skip::VersionNameTooLong));
        }
        if self.cancel.load(Ordering::Relaxed) {
            return Ok(Visit::Cancelled);
        }
        // Versions beyond the limit go first, so that a lowered limit makes room for the new
        // copy. They would be removed after it anyway (issue 177).
        let before = if existing.is_some() {
            self.prune(&target)?
        } else {
            Pruned::default()
        };
        let free = self.medium.free_space(&self.root);
        let needed = source_metadata.len.saturating_add(RESERVE);
        if free.map_err(|error| self.stop(&error))? < needed {
            return Ok(Visit::Skipped(Skip::DoesNotFit));
        }
        if let Some(skip) = self.ensure_parent_folders(&target)? {
            return Ok(Visit::Skipped(skip));
        }

        let temp = match self.copy_to_temp(source, &source_metadata, progress)? {
            Copy::Done(temp) => temp,
            Copy::Changed => {
                progress(0);
                let metadata = match self.source.metadata(source) {
                    Ok(metadata) => metadata,
                    Err(error) => return Ok(Visit::Skipped(source_skip(&error))),
                };
                match self.copy_to_temp(source, &metadata, progress)? {
                    Copy::Done(temp) => temp,
                    Copy::Changed => return Ok(Visit::Skipped(Skip::ChangedDuringCopy)),
                    Copy::Failed(skip) => return Ok(Visit::Skipped(skip)),
                    Copy::Cancelled => return Ok(Visit::Cancelled),
                }
            }
            Copy::Failed(skip) => return Ok(Visit::Skipped(skip)),
            Copy::Cancelled => return Ok(Visit::Cancelled),
        };

        if existing.is_some()
            && let Some(skip) = self.move_to_version_folder(&target)?
        {
            self.discard(&temp);
            return Ok(Visit::Skipped(skip));
        }
        if let Err(error) = self.medium.rename(&temp, &target) {
            self.discard(&temp);
            return self.skip_or_stop(&error).map(Visit::Skipped);
        }
        let after = self.prune(&target)?;
        Ok(Visit::Copied(Pruned {
            removed: before.removed + after.removed,
            failed: before.failed || after.failed,
        }))
    }

    /// Creates the folder `target`, which is relative to the root of the medium, so that empty
    /// folders are backed up too. Returns the reason if it had to be skipped.
    pub fn visit_folder(&self, target: &Path) -> Result<Option<Skip>, Stop> {
        self.ensure_folder(&self.root.join(target))
    }

    /// Copies the source to a new temporary file, in flushed chunks.
    fn copy_to_temp(
        &mut self,
        source: &Path,
        metadata: &Metadata,
        progress: &mut dyn FnMut(u64),
    ) -> Result<Copy, Stop> {
        let mut reader = match self.source.open(source) {
            Ok(reader) => reader,
            Err(error) => return Ok(Copy::Failed(source_skip(&error))),
        };
        self.next_temp += 1;
        let temp = self.temp_folder().join(format!("copy-{}", self.next_temp));
        let mut file = match self.medium.create_new(&temp) {
            Ok(file) => file,
            Err(error) => return self.temp_failure(&error),
        };
        let result = self.write_chunks(&temp, &mut *reader, &mut *file, metadata, progress);
        drop(file);
        let copy = match result {
            Ok(Copy::Done(_)) => match self.source.metadata(source) {
                Ok(after) if after.len == metadata.len && after.modified == metadata.modified => {
                    return Ok(Copy::Done(temp));
                }
                Ok(_) => Ok(Copy::Changed),
                Err(error) => Ok(Copy::Failed(source_skip(&error))),
            },
            Ok(copy) => Ok(copy),
            Err(error) => self.temp_failure(&error),
        };
        self.discard(&temp);
        if matches!(copy, Ok(Copy::Failed(Skip::WriteError))) {
            // Linux reports the same error once more, at the next flush of the whole medium. It
            // is collected here, so that the flush at the end of the run only fails for what
            // went wrong after it. This file is reported as skipped already.
            let _ = self.medium.sync_medium(&self.root);
        }
        copy
    }

    /// Returns an error if writing to the medium fails.
    fn write_chunks(
        &self,
        temp: &Path,
        reader: &mut dyn ReadFile,
        file: &mut dyn WriteFile,
        metadata: &Metadata,
        progress: &mut dyn FnMut(u64),
    ) -> error::Result<Copy> {
        let mut chunk = vec![0; CHUNK_SIZE];
        let mut flushed = 0;
        loop {
            if self.cancel.load(Ordering::Relaxed) {
                return Ok(Copy::Cancelled);
            }
            let Ok(length) = fill(reader, &mut chunk) else {
                return Ok(Copy::Failed(Skip::Unreadable));
            };
            file.write_all(&chunk[..length])?;
            // A short chunk is the last one. Setting the time now means that a small file
            // needs only one flush.
            let last = length < CHUNK_SIZE;
            if last {
                file.set_modified(metadata.modified)?;
            }
            file.sync()?;
            flushed += length as u64;
            if length > 0 {
                progress(flushed);
            }
            if last {
                return Ok(Copy::Done(temp.to_owned()));
            }
        }
    }

    /// Creates the folders above `target`. If the source has turned a file into a folder, the
    /// old file on the medium becomes an ordinary older version.
    fn ensure_parent_folders(&self, target: &Path) -> Result<Option<Skip>, Stop> {
        match target.parent() {
            Some(parent) => self.ensure_folder(parent),
            None => Ok(None),
        }
    }

    fn ensure_folder(&self, path: &Path) -> Result<Option<Skip>, Stop> {
        let relative = path.strip_prefix(&self.root).unwrap_or(path);
        let mut folder = self.root.clone();
        for part in relative {
            folder.push(part);
            match self.medium.metadata(&folder) {
                Ok(metadata) if metadata.kind == FileKind::Dir => continue,
                Ok(_) => {
                    if let Some(skip) = self.move_to_version_folder(&folder)? {
                        return Ok(Some(skip));
                    }
                }
                Err(error) if error.kind() == error::Kind::NotFound => {}
                Err(error) => return self.skip_or_stop(&error).map(Some),
            }
            if let Err(error) = self.create_folder(&folder) {
                return self.skip_or_stop(&error).map(Some);
            }
        }
        Ok(None)
    }

    fn create_folder(&self, folder: &Path) -> error::Result<()> {
        self.medium.create_dir(folder)
    }

    /// Where the newest copy at `target` would go, or `None` if the names are too long.
    fn version_plan(&self, target: &Path) -> Result<Option<(PathBuf, OsString)>, Stop> {
        let name = file_name(target);
        let folder_name = version_folder(name);
        if !fits_on(&folder_name) {
            return Ok(None);
        }
        let folder = target.with_file_name(folder_name);
        let timestamp = (self.now)();
        for suffix in 1.. {
            let version = older_version(name, &timestamp, suffix);
            if !fits_on(&version) {
                return Ok(None);
            }
            match self.medium.metadata(&folder.join(&version)) {
                Ok(_) => continue,
                Err(error) if error.kind() == error::Kind::NotFound => {
                    return Ok(Some((folder, version)));
                }
                Err(error) => return Err(self.stop(&error)),
            }
        }
        unreachable!("the loop only ends by returning")
    }

    /// Moves the newest copy at `target` into its version folder.
    fn move_to_version_folder(&self, target: &Path) -> Result<Option<Skip>, Stop> {
        let Some((folder, version)) = self.version_plan(target)? else {
            return Ok(Some(Skip::VersionNameTooLong));
        };
        match self.medium.metadata(&folder) {
            Ok(metadata) if metadata.kind == FileKind::Dir => {}
            Ok(_) => return Ok(Some(Skip::TypeConflict)),
            Err(error) if error.kind() == error::Kind::NotFound => {
                if let Err(error) = self.create_folder(&folder) {
                    return self.skip_or_stop(&error).map(Some);
                }
            }
            Err(error) => return self.skip_or_stop(&error).map(Some),
        }
        match self.medium.rename(target, &folder.join(version)) {
            Ok(()) => Ok(None),
            Err(error) => self.skip_or_stop(&error).map(Some),
        }
    }

    /// Removes the oldest versions of the file at `target`, until the limit is reached.
    fn prune(&self, target: &Path) -> Result<Pruned, Stop> {
        let name = file_name(target);
        let folder = target.with_file_name(version_folder(name));
        let entries = match self.medium.read_dir(&folder) {
            Ok(entries) => entries,
            Err(error) if is_no_folder(&error) => return Ok(Pruned::default()),
            Err(error) => return self.prune_failed(&error, Pruned::default()),
        };
        let mut pruned = Pruned::default();
        for version in versions_to_remove(&entries, name, self.keep) {
            if let Err(error) = self.medium.remove_file(&folder.join(version)) {
                return self.prune_failed(&error, pruned);
            }
            pruned.removed += 1;
        }
        Ok(pruned)
    }

    fn prune_failed(&self, error: &error::Error, pruned: Pruned) -> Result<Pruned, Stop> {
        self.skip_or_stop(error)?;
        Ok(Pruned {
            failed: true,
            ..pruned
        })
    }

    /// Removes a temporary file. If this fails, the next run empties the folder anyway.
    fn discard(&self, temp: &Path) {
        let _ = self.medium.remove_file(temp);
    }

    /// Decides what an error on the medium means for this file.
    fn skip_or_stop(&self, error: &error::Error) -> Result<Skip, Stop> {
        skip_or_stop(self.medium, &self.root, error)
    }

    /// An error that always ends the run.
    fn stop(&self, error: &error::Error) -> Stop {
        stop_for(self.medium, &self.root, error)
    }

    /// An error while writing to `.babawus/tmp/`. If that folder can't be written, nothing can
    /// be backed up, and if it is only this file, the run goes on.
    fn temp_failure(&self, error: &error::Error) -> Result<Copy, Stop> {
        match self.skip_or_stop(error)? {
            Skip::NotWritable => Err(Stop::CannotWrite),
            skip => Ok(Copy::Failed(skip)),
        }
    }
}

fn is_gone(medium: &dyn FileSystem, root: &Path, error: &error::Error) -> bool {
    error.kind() == error::Kind::Gone || !medium.is_there(root)
}

fn skip_or_stop(medium: &dyn FileSystem, root: &Path, error: &error::Error) -> Result<Skip, Stop> {
    if is_gone(medium, root, error) {
        return Err(Stop::MediumGone);
    }
    match error.kind() {
        error::Kind::NoSpace => Ok(Skip::DoesNotFit),
        error::Kind::ReadOnly => Err(Stop::CannotWrite),
        error::Kind::NoPermission => Ok(Skip::NotWritable),
        _ => Ok(Skip::WriteError),
    }
}

/// What an error on the medium means when it has to end the run.
pub(crate) fn stop_for(medium: &dyn FileSystem, root: &Path, error: &error::Error) -> Stop {
    match skip_or_stop(medium, root, error) {
        Err(stop) => stop,
        Ok(Skip::DoesNotFit) => Stop::MediumFull,
        Ok(_) => Stop::CannotWrite,
    }
}

/// Why a source file that was found earlier can't be used.
pub(crate) fn source_skip(error: &error::Error) -> Skip {
    match error.kind() {
        error::Kind::NotFound => Skip::Disappeared,
        _ => Skip::Unreadable,
    }
}

fn is_no_folder(error: &error::Error) -> bool {
    error.kind() == error::Kind::NotFound
}

fn file_name(path: &Path) -> &OsStr {
    path.file_name().expect("a backed up file has a name")
}

/// Reads until `chunk` is full or the file ends, and returns the number of bytes read.
fn fill(reader: &mut dyn ReadFile, chunk: &mut [u8]) -> error::Result<usize> {
    let mut length = 0;
    while length < chunk.len() {
        match reader.read(&mut chunk[length..]) {
            Ok(0) => break,
            Ok(read) => length += read,
            Err(error) => return Err(error),
        }
    }
    Ok(length)
}

#[cfg(test)]
mod tests;
