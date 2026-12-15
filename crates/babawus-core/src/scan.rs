//! The single pass over the source that finds what a backup has to do.
//!
//! See "What is copied", "Exclusions" and "Names that cannot be stored" in Requirements.md.

use crate::error;
use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::copy::{Skip, differs, source_skip};
use crate::exclude::Exclusions;
use crate::fs::{FileKind, FileSystem, Metadata};
use crate::names::{MAX_PATH, NameRules, fold, name_problem};
use crate::versions::Format;

/// What an account wants backed up.
#[derive(Clone, Debug)]
pub struct Selection {
    pub home: PathBuf,
    /// Selected files and folders, relative to the home folder.
    pub selected: Vec<PathBuf>,
    pub exclusions: Exclusions,
}

/// Where the backup goes.
pub struct Destination<'a> {
    /// What is there already, to find what has changed. Without it every file needs a copy,
    /// which is enough to find the names that can't be stored.
    pub medium: Option<&'a dyn FileSystem>,
    /// The root folder of the medium.
    pub root: PathBuf,
    /// The folder for this account, relative to the root. See [`account_folder`].
    pub account: PathBuf,
    pub format: Format,
    /// The rules names on the stick follow.
    pub names: NameRules,
}

/// `backup/<computer folder>/<username>`, with the user name in lower case, because exFAT does
/// not distinguish case and both file systems must behave the same.
pub fn account_folder(computer_folder: &str, username: &str) -> PathBuf {
    let username = username.to_lowercase();
    Path::new("backup").join(computer_folder).join(username)
}

/// Something to back up. Paths are relative to the home folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    File {
        relative: PathBuf,
        len: u64,
        /// An unchanged file is still visited, because its version folder may need pruning.
        needs_copy: bool,
    },
    Folder {
        relative: PathBuf,
    },
}

/// A file or folder that can't be backed up. A skipped folder is one entry, with the number of
/// files in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skipped {
    pub relative: PathBuf,
    pub reason: Skip,
    pub files: u64,
    /// It is known to be a folder.
    pub folder: bool,
}

/// What a scan found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Scan {
    pub entries: Vec<Entry>,
    pub skipped: Vec<Skipped>,
    pub files_scanned: u64,
    pub files_to_copy: u64,
    pub bytes_to_copy: u64,
}

impl Scan {
    /// The files and folders whose names can't be stored on the medium.
    pub fn names(&self) -> Vec<Skipped> {
        let names = self.skipped.iter().filter(|each| each.reason.is_name());
        names.cloned().collect()
    }
}

/// Scans the selection. Returns `None` if `cancel` was set.
pub fn scan(
    source: &dyn FileSystem,
    selection: &Selection,
    destination: &Destination,
    cancel: &AtomicBool,
) -> Option<Scan> {
    let mut selected = selection.selected.clone();
    selected.sort();
    let mut scanner = Scanner {
        source,
        selection,
        destination,
        cancel,
        seen: HashSet::new(),
        claimed: HashSet::new(),
        result: Scan::default(),
    };
    for relative in selected {
        scanner.selected(&relative)?;
    }
    Some(scanner.result)
}

struct Scanner<'a> {
    source: &'a dyn FileSystem,
    selection: &'a Selection,
    destination: &'a Destination<'a>,
    cancel: &'a AtomicBool,
    /// Paths already handled, because selections can overlap.
    seen: HashSet<PathBuf>,
    /// On exFAT, the paths taken on the medium, in the form that ignores case.
    claimed: HashSet<String>,
    result: Scan,
}

impl Scanner<'_> {
    fn source_path(&self, relative: &Path) -> PathBuf {
        self.selection.home.join(relative)
    }

    fn medium_path(&self, relative: &Path) -> PathBuf {
        let destination = self.destination;
        destination.root.join(&destination.account).join(relative)
    }

    fn cancelled(&self) -> Option<()> {
        (!self.cancel.load(Ordering::Relaxed)).then_some(())
    }

    fn skip(&mut self, relative: &Path, reason: Skip, files: u64, folder: bool) {
        self.result.skipped.push(Skipped {
            relative: relative.to_owned(),
            reason,
            files,
            folder,
        });
    }

    /// Skips a file or folder whose name can't be stored, with the number of files in it.
    /// Returns `None` if the scan was cancelled.
    fn skip_name(
        &mut self,
        relative: &Path,
        reason: Skip,
        metadata: &Metadata,
        device: u64,
    ) -> Option<()> {
        let files = self.count_files(relative, metadata, device)?;
        self.skip(relative, reason, files, metadata.kind == FileKind::Dir);
        Some(())
    }

    /// Whether `relative` is in a folder that was skipped for its name, and so is counted with
    /// that folder. What is on another drive, or behind a link, isn't.
    fn in_skipped_folder(&self, relative: &Path) -> bool {
        let metadata = |path: &Path| self.source.metadata(&self.source_path(path)).ok();
        self.result.skipped.iter().any(|skipped| {
            skipped.folder
                && skipped.reason.is_name()
                && relative.starts_with(&skipped.relative)
                && metadata(&skipped.relative).is_some_and(|folder| {
                    relative
                        .ancestors()
                        .take_while(|path| *path != skipped.relative)
                        .all(|path| {
                            metadata(path).is_some_and(|below| match below.kind {
                                FileKind::File => true,
                                FileKind::Dir => below.device == folder.device,
                                FileKind::Other => false,
                            })
                        })
                })
        })
    }

    /// Handles one selected file or folder. Returns `None` if the scan was cancelled.
    fn selected(&mut self, relative: &Path) -> Option<()> {
        self.cancelled()?;
        let inside_home = relative
            .components()
            .all(|part| matches!(part, Component::Normal(_) | Component::CurDir));
        if !inside_home {
            self.skip(relative, Skip::OutsideHome, 0, false);
            return Some(());
        }
        if self.selection.exclusions.excludes(relative) {
            return Some(());
        }
        let metadata = match self.source.metadata(&self.source_path(relative)) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == error::Kind::NotFound => {
                self.skip(relative, Skip::SelectionMissing, 0, false);
                return Some(());
            }
            Err(_) => {
                self.skip(relative, Skip::Unreadable, 0, false);
                return Some(());
            }
        };
        if metadata.kind == FileKind::Other {
            return Some(());
        }
        let names = self.destination.names;
        if let Some(reason) = relative.iter().find_map(|part| name_problem(part, names)) {
            // A folder above it that is selected too may have reported it already.
            if !self.seen.insert(relative.to_owned()) || self.in_skipped_folder(relative) {
                return Some(());
            }
            return self.skip_name(relative, reason, &metadata, metadata.device);
        }
        // A selected folder may be on any file system. Only what is below it has to match.
        self.visit(relative, &metadata, metadata.device)
    }

    /// Handles a file or folder that has passed the exclusions and name rules.
    fn visit(&mut self, relative: &Path, metadata: &Metadata, device: u64) -> Option<()> {
        if !self.seen.insert(relative.to_owned()) {
            return Some(());
        }
        if self.destination.format == Format::ExFat
            && !self.claimed.insert(fold(&relative.to_string_lossy()))
        {
            return self.skip_name(relative, Skip::CaseClash, metadata, device);
        }
        if self.medium_path(relative).as_os_str().len() > MAX_PATH {
            return self.skip_name(relative, Skip::PathTooLong, metadata, device);
        }
        match metadata.kind {
            FileKind::File => self.file(relative, metadata),
            FileKind::Dir => return self.folder(relative, device),
            FileKind::Other => {}
        }
        Some(())
    }

    fn file(&mut self, relative: &Path, metadata: &Metadata) {
        let copy = self
            .destination
            .medium
            .and_then(|medium| medium.metadata(&self.medium_path(relative)).ok());
        let needs_copy = copy.is_none_or(|copy| differs(metadata, &copy, self.destination.format));
        self.result.files_scanned += 1;
        if needs_copy {
            self.result.files_to_copy += 1;
            self.result.bytes_to_copy += metadata.len;
        }
        self.result.entries.push(Entry::File {
            relative: relative.to_owned(),
            len: metadata.len,
            needs_copy,
        });
    }

    fn folder(&mut self, relative: &Path, device: u64) -> Option<()> {
        let names = match self.source.read_dir(&self.source_path(relative)) {
            Ok(names) => names,
            Err(error) => {
                self.skip(relative, source_skip(&error), 0, true);
                return Some(());
            }
        };
        self.result.entries.push(Entry::Folder {
            relative: relative.to_owned(),
        });
        for name in names {
            self.cancelled()?;
            let child = relative.join(&name);
            if self.selection.exclusions.excludes(&child) {
                continue;
            }
            let metadata = match self.source.metadata(&self.source_path(&child)) {
                Ok(metadata) => metadata,
                Err(error) => {
                    self.skip(&child, source_skip(&error), 0, false);
                    continue;
                }
            };
            let other_device = metadata.kind == FileKind::Dir && metadata.device != device;
            if metadata.kind == FileKind::Other || other_device {
                continue;
            }
            if let Some(reason) = name_problem(&name, self.destination.names) {
                if self.seen.insert(child.clone()) {
                    self.skip_name(&child, reason, &metadata, device)?;
                }
                continue;
            }
            self.visit(&child, &metadata, device)?;
        }
        Some(())
    }

    /// The number of files in a skipped folder, or 1 for a skipped file. Returns `None` if the
    /// scan was cancelled.
    fn count_files(&self, relative: &Path, metadata: &Metadata, device: u64) -> Option<u64> {
        match metadata.kind {
            FileKind::File => return Some(1),
            FileKind::Other => return Some(0),
            FileKind::Dir => {}
        }
        let names = self.source.read_dir(&self.source_path(relative));
        let mut files = 0;
        for name in names.unwrap_or_default() {
            self.cancelled()?;
            let child = relative.join(name);
            if self.selection.exclusions.excludes(&child) {
                continue;
            }
            let Ok(metadata) = self.source.metadata(&self.source_path(&child)) else {
                continue;
            };
            let other_device = metadata.kind == FileKind::Dir && metadata.device != device;
            if !other_device {
                files += self.count_files(&child, &metadata, device)?;
            }
        }
        Some(files)
    }
}

#[cfg(test)]
mod tests;
