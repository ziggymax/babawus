//! The small file system interface that all logic runs against.
//!
//! This is the Files port. The platform layer has the real thing, `RealFs`. [`fake::FakeFs`]
//! keeps everything in memory and can inject faults. `tests/fs_contract.rs` runs the same tests
//! against both, and on real exFAT, so that the fake can't drift away from how real file systems
//! behave.

use std::ffi::OsString;
use std::path::Path;
use std::time::SystemTime;

use crate::error::{Kind, Result};

pub mod fake;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    File,
    Dir,
    /// Symbolic links and special files. Babawus treats these alike: it neither follows nor
    /// copies them.
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Metadata {
    pub kind: FileKind,
    pub len: u64,
    pub modified: SystemTime,
    /// Identifies the file system that holds the file, to tell when a folder is on another one.
    pub device: u64,
}

pub trait FileSystem: Send + Sync {
    /// The metadata of `path` itself. Symbolic links are not followed.
    fn metadata(&self, path: &Path) -> Result<Metadata>;

    /// The names in the folder `path`, sorted by their bytes.
    fn read_dir(&self, path: &Path) -> Result<Vec<OsString>>;

    fn open(&self, path: &Path) -> Result<Box<dyn ReadFile>>;

    /// Creates a file in a single operation that fails if it already exists.
    fn create_new(&self, path: &Path) -> Result<Box<dyn WriteFile>>;

    /// Opens a file for adding to its end, and creates it if needed.
    fn open_append(&self, path: &Path) -> Result<Box<dyn WriteFile>>;

    fn create_dir(&self, path: &Path) -> Result<()>;

    /// Moves `from` to `to`, replacing a file that is already there.
    fn rename(&self, from: &Path, to: &Path) -> Result<()>;

    fn remove_file(&self, path: &Path) -> Result<()>;

    /// The bytes an ordinary user can still write to the file system that holds `path`.
    fn free_space(&self, path: &Path) -> Result<u64>;

    /// Whether the medium with the root folder `root` is still attached. A platform that can
    /// still answer [`metadata`](Self::metadata) from memory after a medium was pulled out has to
    /// look further.
    fn is_there(&self, root: &Path) -> bool {
        self.metadata(root).is_ok()
    }

    /// Flushes everything on the file system that holds `path`, including renames and folder
    /// changes, which flushing a file does not cover.
    fn sync_medium(&self, path: &Path) -> Result<()>;
}

/// A file that is open for reading.
pub trait ReadFile: Send {
    /// Reads into `buf`, and says how many bytes it read: 0 at the end of the file. A read that
    /// the system interrupted is tried again by the platform, not reported.
    fn read(&mut self, buf: &mut [u8]) -> Result<usize>;

    /// Reads everything that is left.
    fn read_to_end(&mut self, data: &mut Vec<u8>) -> Result<usize> {
        let start = data.len();
        let mut chunk = [0; 64 * 1024];
        loop {
            match self.read(&mut chunk)? {
                0 => return Ok(data.len() - start),
                count => data.extend_from_slice(&chunk[..count]),
            }
        }
    }
}

/// Reads the whole file at `path`.
pub fn read(fs: &dyn FileSystem, path: &Path) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    fs.open(path)?.read_to_end(&mut data)?;
    Ok(data)
}

/// Whether `path` is there, telling "not there" apart from not being able to look.
pub fn exists(fs: &dyn FileSystem, path: &Path) -> Result<bool> {
    match fs.metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == Kind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

/// A file that is open for writing.
pub trait WriteFile: Send {
    fn write_all(&mut self, data: &[u8]) -> Result<()>;

    /// Sets the modification time. Do this before [`sync`](Self::sync), so that it is flushed too.
    fn set_modified(&mut self, time: SystemTime) -> Result<()>;

    /// Write-protects the file, for whoever opens it from now on. It can still be read, replaced
    /// and removed.
    fn set_read_only(&mut self) -> Result<()>;

    /// Flushes this file's content to the medium.
    fn sync(&mut self) -> Result<()>;
}
