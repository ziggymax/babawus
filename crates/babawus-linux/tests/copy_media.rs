//! The safe copy and versioning on real exFAT.
//!
//! These use sudo and loop devices, so a plain `cargo test` ignores them. See `loop_media.rs`.

#[allow(dead_code)]
mod support;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, SystemTime};

use babawus_core::copy::{CHUNK_SIZE, FileCopier, Pruned, Skip, Stop, Visit};
use babawus_core::fs::FileSystem;
use babawus_linux::RealFs;
use support::LoopMedium;

const MIB: u64 = 1024 * 1024;
const TARGET: &str = "backup/mint/user/report.pdf";
const COPIED: Visit = Visit::Copied(Pruned {
    removed: 0,
    failed: false,
});
const UNCHANGED: Visit = Visit::Unchanged(Pruned {
    removed: 0,
    failed: false,
});

struct Test {
    medium: LoopMedium,
    source_dir: PathBuf,
    clock: Mutex<String>,
    /// The number of older versions to keep.
    keep: usize,
}

impl Test {
    fn new() -> Self {
        let medium = LoopMedium::new(32 * MIB);
        fs::create_dir(medium.path().join(".babawus")).unwrap();
        let source_dir = medium.path().with_file_name("source");
        fs::create_dir(&source_dir).unwrap();
        Self {
            medium,
            source_dir,
            clock: Mutex::new("2026-11-03_175400".to_owned()),
            keep: 2,
        }
    }

    fn source(&self) -> PathBuf {
        self.source_dir.join("report.pdf")
    }

    fn write_source(&self, data: &[u8], modified: SystemTime) {
        fs::write(self.source(), data).unwrap();
        let file = fs::File::options().write(true).open(self.source()).unwrap();
        file.set_modified(modified).unwrap();
    }

    fn visit(&self) -> Result<Visit, Stop> {
        let now = || self.clock.lock().unwrap().clone();
        let cancel = AtomicBool::new(false);
        let root = self.medium.path().to_owned();
        let mut copier = FileCopier::new(&RealFs, &RealFs, root, self.keep, &now, &cancel);
        copier.empty_temp_folder()?;
        let visit = copier.visit(&self.source(), Path::new(TARGET), &mut |_| {})?;
        copier.flush_medium()?;
        Ok(visit)
    }

    fn newest(&self) -> PathBuf {
        self.medium.path().join(TARGET)
    }

    fn versions(&self) -> Vec<String> {
        let folder = self.newest().with_file_name("report[]pdf");
        let entries = RealFs.read_dir(&folder).unwrap_or_default();
        entries
            .iter()
            .map(|name| name.to_string_lossy().into_owned())
            .collect()
    }
}

fn time(seconds: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)
}

#[test]
#[ignore = "needs sudo and loop devices"]
fn copies_and_keeps_versions() {
    let test = Test::new();

    test.write_source(b"first", time(1_600_000_000));
    assert_eq!(test.visit(), Ok(COPIED));
    assert_eq!(test.visit(), Ok(UNCHANGED));

    test.write_source(b"second", time(1_600_000_100));
    *test.clock.lock().unwrap() = "2026-11-04_080000".to_owned();
    assert_eq!(test.visit(), Ok(COPIED));

    assert_eq!(fs::read(test.newest()).unwrap(), b"second");
    assert_eq!(test.versions(), ["report[2026-11-04_080000].pdf"]);
    let version = test
        .newest()
        .with_file_name("report[]pdf/report[2026-11-04_080000].pdf");
    assert_eq!(fs::read(version).unwrap(), b"first");
}

#[test]
#[ignore = "needs sudo and loop devices"]
fn prunes_to_the_limit() {
    let test = Test::new();
    test.write_source(b"0", time(1_600_000_000));
    test.visit().unwrap();

    for version in 1..=4_u64 {
        test.write_source(b"x", time(1_600_000_000 + version * 100));
        *test.clock.lock().unwrap() = format!("2026-11-0{version}_080000");
        test.visit().unwrap();
    }

    assert_eq!(
        test.versions(),
        [
            "report[2026-11-03_080000].pdf",
            "report[2026-11-04_080000].pdf"
        ]
    );
}

#[test]
#[ignore = "needs sudo and loop devices"]
fn copies_a_file_of_several_chunks() {
    let test = Test::new();
    let data = vec![7; CHUNK_SIZE * 2 + 10];
    test.write_source(&data, time(1_600_000_000));

    assert_eq!(test.visit(), Ok(COPIED));

    assert_eq!(fs::read(test.newest()).unwrap(), data);
    assert_eq!(test.visit(), Ok(UNCHANGED));
}

#[test]
#[ignore = "needs sudo and loop devices"]
fn skips_a_file_that_does_not_fit() {
    let test = Test::new();
    test.write_source(&vec![7; 40 * MIB as usize], time(1_600_000_000));

    assert_eq!(test.visit(), Ok(Visit::Skipped(Skip::DoesNotFit)));

    assert!(!test.newest().exists());
}

#[test]
#[ignore = "needs sudo and loop devices"]
fn a_lowered_limit_makes_room_on_a_full_medium() {
    // Issue 177: the versions beyond the limit go before the new copy is checked to fit.
    let mut test = Test::new();
    test.keep = 10;
    for version in 0..3_u64 {
        test.write_source(
            &vec![version as u8; 8 * MIB as usize],
            time(1_600_000_000 + version * 100),
        );
        *test.clock.lock().unwrap() = format!("2026-11-0{}_080000", version + 1);
        assert_eq!(test.visit(), Ok(COPIED));
    }
    test.write_source(&vec![3; 8 * MIB as usize], time(1_600_000_300));
    *test.clock.lock().unwrap() = "2026-11-04_080000".to_owned();
    assert_eq!(test.visit(), Ok(Visit::Skipped(Skip::DoesNotFit)));

    test.keep = 1;
    assert_eq!(
        test.visit(),
        Ok(Visit::Copied(Pruned {
            removed: 2,
            failed: false
        }))
    );

    assert_eq!(fs::read(test.newest()).unwrap(), vec![3; 8 * MIB as usize]);
    assert_eq!(test.versions(), ["report[2026-11-04_080000].pdf"]);
}

#[test]
#[ignore = "needs sudo and loop devices"]
fn a_file_from_before_1980_is_not_copied_again() {
    let test = Test::new();
    test.write_source(b"old file", time(1000));

    assert_eq!(test.visit(), Ok(COPIED));

    assert_eq!(test.visit(), Ok(UNCHANGED));
}

#[test]
#[ignore = "needs sudo and loop devices"]
fn a_file_from_the_far_future_is_not_copied_again() {
    let test = Test::new();
    // The year 2200.
    test.write_source(b"future file", time(7_258_118_400));

    assert_eq!(test.visit(), Ok(COPIED));

    assert_eq!(test.visit(), Ok(UNCHANGED));
}
