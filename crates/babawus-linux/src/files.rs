use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::Path;
use std::time::SystemTime;

use super::errors::domain;
use super::flush;
use babawus_core::error::Result;
use babawus_core::fs::{FileKind, FileSystem, Metadata, ReadFile, WriteFile};

/// The real file systems of the computer: the Files port on Linux.
#[derive(Clone, Copy, Debug, Default)]
pub struct RealFs;

impl FileSystem for RealFs {
    fn metadata(&self, path: &Path) -> Result<Metadata> {
        let metadata = fs::symlink_metadata(path).map_err(domain)?;
        let file_type = metadata.file_type();
        let kind = if file_type.is_file() {
            FileKind::File
        } else if file_type.is_dir() {
            FileKind::Dir
        } else {
            FileKind::Other
        };
        Ok(Metadata {
            kind,
            len: metadata.len(),
            modified: metadata.modified().map_err(domain)?,
            device: flush::device(&metadata),
        })
    }

    fn read_dir(&self, path: &Path) -> Result<Vec<OsString>> {
        let mut names = fs::read_dir(path)
            .and_then(|entries| {
                entries
                    .map(|entry| Ok(entry?.file_name()))
                    .collect::<io::Result<Vec<_>>>()
            })
            .map_err(domain)?;
        names.sort_by(|a, b| a.as_encoded_bytes().cmp(b.as_encoded_bytes()));
        Ok(names)
    }

    fn open(&self, path: &Path) -> Result<Box<dyn ReadFile>> {
        Ok(Box::new(RealReader(File::open(path).map_err(domain)?)))
    }

    fn create_new(&self, path: &Path) -> Result<Box<dyn WriteFile>> {
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(domain)?;
        Ok(Box::new(RealFile(file)))
    }

    fn open_append(&self, path: &Path) -> Result<Box<dyn WriteFile>> {
        let file = OpenOptions::new()
            .append(true)
            .create(true)
            .open(path)
            .map_err(domain)?;
        Ok(Box::new(RealFile(file)))
    }

    fn create_dir(&self, path: &Path) -> Result<()> {
        fs::create_dir(path).map_err(domain)
    }

    fn rename(&self, from: &Path, to: &Path) -> Result<()> {
        fs::rename(from, to).map_err(domain)
    }

    fn remove_file(&self, path: &Path) -> Result<()> {
        fs::remove_file(path).map_err(domain)
    }

    fn free_space(&self, path: &Path) -> Result<u64> {
        flush::free_space(path).map_err(domain)
    }

    /// The file system of a stick that was pulled out keeps answering from memory until it is
    /// unmounted, so this also asks the kernel whether its device is there.
    fn is_there(&self, root: &Path) -> bool {
        fs::symlink_metadata(root).is_ok_and(|metadata| flush::has_device(&metadata))
    }

    fn sync_medium(&self, path: &Path) -> Result<()> {
        flush::flush_file_system(path).map_err(domain)
    }
}

/// A file open for reading, which reads again when the system interrupts it.
struct RealReader(File);

impl ReadFile for RealReader {
    fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
        loop {
            match self.0.read(buf) {
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                result => return result.map_err(domain),
            }
        }
    }
}

struct RealFile(File);

impl WriteFile for RealFile {
    fn write_all(&mut self, data: &[u8]) -> Result<()> {
        self.0.write_all(data).map_err(domain)
    }

    fn set_modified(&mut self, time: SystemTime) -> Result<()> {
        self.0.set_modified(time).map_err(domain)
    }

    fn set_read_only(&mut self) -> Result<()> {
        let mut permissions = self.0.metadata().map_err(domain)?.permissions();
        permissions.set_readonly(true);
        self.0.set_permissions(permissions).map_err(domain)
    }

    fn sync(&mut self) -> Result<()> {
        self.0.sync_all().map_err(domain)
    }
}
