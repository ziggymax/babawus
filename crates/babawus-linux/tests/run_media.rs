//! Whole backups on real exFAT, and restoring from them.
//!
//! These use sudo and loop devices, so a plain `cargo test` ignores them. See `loop_media.rs`.

#[allow(dead_code)]
mod support;

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, SystemTime};

use babawus_core::config::{Config, Loaded, load, save};
use babawus_core::copy::CHUNK_SIZE;
use babawus_core::lock::ThisProcess;
use babawus_core::log::{new_run_id, read_runs};
use babawus_core::medium::{LOCK_FILE, TEMP_FOLDER};
use babawus_core::restore::{self, Choice, Resolution};
use babawus_core::run::{Backup, Ended, Message, Outcome, Progress};
use babawus_core::time::utc_clock;
use babawus_core::verdict::Reason;
use babawus_core::versions::version_folder;
use babawus_linux::{RealFs, System};
use support::LoopMedium;

const MIB: u64 = 1024 * 1024;
/// How far a restored file's date may be from the original's, see Requirements.md.
const TIME_TOLERANCE: Duration = Duration::from_secs(2);
const ID: &str = "0123456789abcdef0123456789abcdef";

/// A home folder that is removed afterwards.
struct Home(PathBuf);

impl Home {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("babawus-home-{}", new_run_id(&System)));
        fs::create_dir_all(path.join("Documents/empty")).unwrap();
        Self(path)
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Test {
    medium: LoopMedium,
    home: Home,
}

impl Test {
    fn new() -> Self {
        let medium = LoopMedium::new(32 * MIB);
        fs::create_dir(medium.path().join(".babawus")).unwrap();
        let mut config = Config::new();
        config.add_computer(ID, "pc", "mint", &[]).unwrap();
        config.add_account(ID, "usera").unwrap();
        config.computers[0].accounts[0].selected = vec!["Documents".to_owned()];
        save(&RealFs, &System, medium.path(), &config).unwrap();
        Self {
            medium,
            home: Home::new(),
        }
    }

    fn root(&self) -> &Path {
        self.medium.path()
    }

    fn write(&self, relative: &str, data: &[u8]) {
        fs::write(self.home.0.join(relative), data).unwrap();
    }

    /// Writes a file that was last changed `seconds` after 1970.
    fn write_dated(&self, relative: &str, data: &[u8], seconds: u64) {
        fs::create_dir_all(self.home.0.join(relative).parent().unwrap()).unwrap();
        self.write(relative, data);
        fs::File::options()
            .write(true)
            .open(self.home.0.join(relative))
            .unwrap()
            .set_modified(date(seconds))
            .unwrap();
    }

    /// Restores `choice` from the stick, plugged in again and write-protected, to `target`.
    fn restore(&mut self, home: &Path, choice: &Choice, target: &Path) -> restore::Outcome {
        self.medium.replug();
        self.medium.remount_read_only();
        let backup = self.restore_from(home);
        let go_on = AtomicBool::new(false);
        let plan = backup.plan(choice, target, &go_on).unwrap();
        backup.restore(&plan, Resolution::Skip, &utc_clock, &mut |_| {}, &go_on)
    }

    fn restore_from(&self, home: &Path) -> restore::Backup<'_> {
        restore::Backup {
            medium: &RealFs,
            root: self.copy_path(""),
            system: &RealFs,
            home: home.to_owned(),
        }
    }

    fn backup(&self) -> Backup {
        Backup {
            medium: Arc::new(RealFs),
            root: self.root().to_owned(),
            system: Arc::new(RealFs),
            this: ThisProcess::read(&System, ID).unwrap(),
            username: "usera".to_owned(),
            hostname: "mint".to_owned(),
            home: self.home.0.clone(),
            locks: Arc::new(System),
            clock: Arc::new(System),
            randomness: Arc::new(System),
            state_file: None,
        }
    }

    fn run(&self) -> Outcome {
        match self
            .backup()
            .run(&AtomicBool::new(false), &mut |_| {}, &mut |_| Ok(()))
        {
            Ended::Finished(outcome) => outcome,
            Ended::Busy(holder) => panic!("busy: {holder:?}"),
        }
    }

    fn copy_path(&self, relative: &str) -> PathBuf {
        self.root().join("backup/pc/usera").join(relative)
    }
}

fn date(seconds: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(seconds)
}

/// `len` bytes that differ from place to place, so that a part in the wrong place shows.
fn varied(len: usize) -> Vec<u8> {
    let mut state: u32 = 1;
    std::iter::repeat_with(|| {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 24) as u8
    })
    .take(len)
    .collect()
}

/// Every file below `folder`, by its path from there, with its content and date.
fn files_below(folder: &Path) -> BTreeMap<PathBuf, (Vec<u8>, SystemTime)> {
    let mut files = BTreeMap::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(each) = folders.pop() {
        for entry in fs::read_dir(each).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let modified = fs::metadata(&path).unwrap().modified().unwrap();
            let relative = path.strip_prefix(folder).unwrap().to_owned();
            files.insert(relative, (fs::read(&path).unwrap(), modified));
        }
    }
    files
}

fn assert_date(shown: SystemTime, expected: SystemTime, what: &Path) {
    let difference = shown
        .duration_since(expected)
        .unwrap_or_else(|error| error.duration());
    assert!(
        difference <= TIME_TOLERANCE,
        "{}: off by {difference:?}",
        what.display()
    );
}

#[test]
#[ignore = "uses sudo and a loop device"]
fn runs_change_and_catch_up_on_exfat() {
    let test = Test::new();
    test.write("Documents/a.txt", b"first");
    test.write("Documents/b.txt", &vec![7; 5 * MIB as usize]);

    let first = test.run();

    assert_eq!(first.reason, Reason::None);
    assert_eq!(first.stats.copied_files, 2);
    assert_eq!(first.stats.copied_bytes, 5 * MIB + 5);
    assert!(first.stats.free_bytes > 0);
    let a = test.copy_path("Documents/a.txt");
    assert_eq!(fs::read(&a).unwrap(), b"first");
    assert!(test.copy_path("Documents/empty").is_dir());

    let second = test.run();

    assert_eq!(second.reason, Reason::None);
    assert_eq!(second.stats.copied_files, 0);

    test.write("Documents/a.txt", b"changed");
    let later = SystemTime::now() + Duration::from_secs(60);
    fs::File::options()
        .write(true)
        .open(test.home.0.join("Documents/a.txt"))
        .unwrap()
        .set_modified(later)
        .unwrap();

    let third = test.run();

    assert_eq!(third.stats.copied_files, 1);
    assert_eq!(fs::read(&a).unwrap(), b"changed");
    let folder = version_folder(OsStr::new("a.txt"));
    let versions = test.copy_path("Documents").join(folder);
    let older = fs::read_dir(versions).unwrap().next().unwrap().unwrap();
    assert_eq!(fs::read(older.path()).unwrap(), b"first");

    assert!(!test.root().join(LOCK_FILE).exists());
    let temp = fs::read_dir(test.root().join(TEMP_FOLDER)).unwrap();
    assert_eq!(temp.count(), 0);
    let runs = read_runs(&RealFs, test.root()).unwrap();
    assert_eq!(runs.len(), 3);
    assert!(runs.iter().all(|run| run.counts_as_backup()));
}

#[test]
#[ignore = "uses sudo and a loop device"]
fn a_worker_thread_runs_a_backup_on_exfat() {
    let test = Test::new();
    test.write("Documents/a.txt", b"first");

    let running = test.backup().start();
    let messages: Vec<Message> = running.messages.iter().collect();

    assert_eq!(messages[0], Message::Progress(Progress::Scanning));
    let last = messages.last().unwrap();
    assert!(matches!(
        last,
        Message::Ended(Ended::Finished(outcome)) if outcome.reason == Reason::None
    ));
    assert!(test.copy_path("Documents/a.txt").exists());
}

#[test]
#[ignore = "uses sudo and a loop device"]
fn a_new_hostname_is_saved_on_exfat() {
    let test = Test::new();
    test.write("Documents/a.txt", b"first");
    let mut backup = test.backup();
    backup.hostname = "new-name".to_owned();

    let ended = backup.run(&AtomicBool::new(false), &mut |_| {}, &mut |_| Ok(()));

    assert!(matches!(ended, Ended::Finished(outcome) if outcome.reason == Reason::None));
    let Loaded::Ready(config) = load(&RealFs, test.root()).unwrap() else {
        panic!("the configuration is not in order");
    };
    assert_eq!(config.computer(ID).unwrap().hostname, "new-name");
}

#[test]
#[ignore = "uses sudo and a loop device"]
fn everything_comes_back_on_a_new_computer_from_exfat() {
    let mut test = Test::new();
    // Larger than a chunk, and not a whole number of them.
    let large = varied(2 * CHUNK_SIZE + 12_345);
    test.write_dated("Documents/letter.txt", b"Dear Anna", 1_247_541_945);
    test.write_dated("Documents/nothing.txt", b"", 1_700_000_001);
    test.write_dated("Documents/film.bin", &large, 1_751_371_199);
    test.write_dated(
        "Documents/Fotos \u{e6}\u{f8}\u{e5}/Gr\u{fc}\u{df}e \u{1f418}.jpg",
        &varied(70_000),
        1_767_225_599,
    );
    let original = files_below(&test.home.0);
    let backup = test.run();
    assert_eq!(backup.reason, Reason::None);
    assert_eq!(backup.stats.copied_files, 4);

    let new = Home::new();
    let everything = Choice {
        ticked: vec![PathBuf::new()],
        ..Choice::default()
    };
    let outcome = test.restore(&new.0, &everything, &new.0);

    assert_eq!(outcome.failed, []);
    assert_eq!(outcome.restored, 4);
    let restored = files_below(&new.0);
    assert!(restored.keys().eq(original.keys()), "{:?}", restored.keys());
    for (path, (content, modified)) in &original {
        // Not with assert_eq, which would print megabytes.
        assert!(restored[path].0 == *content, "{} differs", path.display());
        assert_date(restored[path].1, *modified, path);
    }
}

#[test]
#[ignore = "uses sudo and a loop device"]
fn an_older_version_comes_back_from_exfat() {
    let mut test = Test::new();
    let letter = Path::new("Documents/letter.txt");
    let texts: [&[u8]; 3] = [b"first", b"second", b"the third"];
    for (each, seconds) in texts
        .iter()
        .zip([1_700_000_001, 1_710_000_001, 1_720_000_001])
    {
        test.write_dated("Documents/letter.txt", each, seconds);
        assert_eq!(test.run().reason, Reason::None);
    }

    let versions = test.restore_from(&test.home.0).versions(letter).unwrap();
    assert_eq!(versions.len(), 3);
    let first = versions.iter().find(|version| version.len == 5).unwrap();
    let mut choice = Choice::default();
    assert!(choice.pick(letter, first.copy.clone()));
    let target = test.home.0.join("Restored");
    let home = test.home.0.clone();
    let outcome = test.restore(&home, &choice, &target);

    assert_eq!(outcome.failed, []);
    assert_eq!(outcome.restored, 1);
    let restored = files_below(&target);
    assert_eq!(restored.len(), 1);
    assert_eq!(restored[letter].0, b"first");
    assert_date(restored[letter].1, date(1_700_000_001), letter);
    assert_eq!(fs::read(home.join(letter)).unwrap(), b"the third");
}
