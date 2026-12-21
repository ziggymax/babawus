//! The Files port's contract, [`babawus_core::ports::contract::files`], on real file systems.
//!
//! A real folder is always tested. The test on exFAT uses sudo and loop devices, so a
//! plain `cargo test` ignores them. See `loop_media.rs`.

#[allow(dead_code)]
mod support;

use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use babawus_core::fs::{FileKind, FileSystem};
use babawus_core::ports::contract::{files, files_ignoring_case};
use babawus_linux::RealFs;
use support::LoopMedium;

/// A new folder below the test's temporary folder, removed when the test ends.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir = format!("{name}-{}", std::process::id());
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(dir);
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn real_folder() {
    let dir = TempDir::new("contract");

    files(&RealFs, &dir.0);
}

#[test]
fn real_symbolic_links_are_not_followed() {
    let dir = TempDir::new("links");
    let link = dir.0.join("link");
    symlink(&dir.0, &link).unwrap();

    assert_eq!(RealFs.metadata(&link).unwrap().kind, FileKind::Other);
}

#[test]
#[ignore = "needs sudo and loop devices"]
fn exfat() {
    let medium = LoopMedium::new(32 * 1024 * 1024);

    files(&RealFs, medium.path());
    files_ignoring_case(&RealFs, medium.path());
}
