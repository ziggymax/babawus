//! What udisks2 reports about real media, and the status of a real Babawus medium.
//!
//! These use sudo and loop devices, and the udisks2 service, so a plain `cargo test` skips them.
//! A loop device has no drive, so it is never a USB medium: the tests check what udisks2 reports
//! about its file system, and treat it as if it were on a USB stick for the status.

#[allow(dead_code)]
mod support;

use std::path::Path;
use std::time::{Duration, Instant};

use babawus_core::config::{Config, save};
use babawus_core::identity::this_computer_id;
use babawus_core::lock::ThisProcess;
use babawus_core::media::{Drive, Medium, Snapshot, Status, Viewer, Volume};
use babawus_core::platform::RealSticks;
use babawus_core::platform::{RealFs, System};
use babawus_core::ports::Sticks;
use babawus_core::versions::Format;
use gio::glib;
use support::{LoopMedium, MediumFormat};

const MIB: u64 = 1024 * 1024;
const WAIT: Duration = Duration::from_secs(20);

fn volume_at<'a>(snapshot: &'a Snapshot, root: &Path) -> Option<&'a Volume> {
    snapshot
        .volumes
        .iter()
        .find(|volume| volume.mount_point.as_deref() == Some(root))
}

/// Runs `test` with a connection of its own to udisks2.
fn with_udisks(test: impl FnOnce(&RealSticks)) {
    let udisks = RealSticks::connect().expect("connect to udisks2");
    test(&udisks);
}

/// Waits until `done` holds, or fails after a while.
fn wait_until(done: impl FnMut() -> bool) {
    wait_for(done, || "(not recorded for this wait)".to_owned());
}

/// Like [`wait_until`], but a failure also says what `seen` returns: what udisks2 reported
/// instead, so that a failure on CI shows why (T-044).
fn wait_for(mut done: impl FnMut() -> bool, seen: impl Fn() -> String) {
    let start = Instant::now();
    while !done() {
        assert!(
            start.elapsed() < WAIT,
            "udisks2 did not report the change. It reported: {}",
            seen()
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// What udisks2 reports about the file system mounted at `root`, for a failure message.
fn reported(udisks: &RealSticks, root: &Path) -> String {
    match volume_at(&udisks.snapshot(), root) {
        Some(volume) => format!("{volume:?}"),
        None => "no volume mounted there".to_owned(),
    }
}

fn reports_the_file_system(format: MediumFormat, name: &str) {
    with_udisks(|udisks| {
        let medium = LoopMedium::new(format, 32 * MIB);

        // udisks2 reads the mount table on its own schedule, and can list the mount before it
        // has probed the label and file system, so wait for those too.
        let mut snapshot = Snapshot::default();
        wait_for(
            || {
                snapshot = udisks.snapshot();
                volume_at(&snapshot, medium.path()).is_some_and(|volume| {
                    !volume.label.is_empty() && !volume.file_system.is_empty()
                })
            },
            || reported(udisks, medium.path()),
        );

        let volume = volume_at(&snapshot, medium.path()).unwrap();
        assert_eq!(volume.label, "BACKUP-A");
        assert_eq!(volume.file_system, name);
        assert!(!volume.read_only);
        assert!(volume.size > 0);
        assert_eq!(volume.drive, "/", "a loop device has no drive");
        assert!(
            snapshot
                .media()
                .iter()
                .all(|listed| listed.root != medium.path()),
            "a loop device is not a USB medium"
        );
    });
}

#[test]
#[ignore = "needs sudo, loop devices and udisks2"]
fn exfat_is_reported() {
    reports_the_file_system(MediumFormat::ExFat, "exfat");
}

#[test]
#[ignore = "needs sudo, loop devices and udisks2"]
fn ext4_is_reported() {
    reports_the_file_system(MediumFormat::Ext4, "ext4");
}

/// The connection's thread spawns tasks that may only be dropped on that thread, so dropping
/// the connection must leave the last of them there.
#[test]
#[ignore = "needs udisks2"]
fn drops_after_listening_for_changes() {
    let udisks = RealSticks::connect().expect("connect to udisks2");
    let _changes = udisks.changes();
    let _ = udisks.snapshot();

    drop(udisks);
}

/// The window's thread owns GLib's default main context, so the connection must not need it.
#[test]
#[ignore = "needs udisks2"]
fn connects_while_another_thread_owns_the_default_main_context() {
    let default = glib::MainContext::default();
    let _owner = default.acquire().expect("own the default main context");

    let udisks = RealSticks::connect().expect("connect to udisks2");

    let _ = udisks.snapshot();
}

#[test]
#[ignore = "needs sudo, loop devices and udisks2"]
fn changes_are_reported() {
    with_udisks(|udisks| {
        let changes = udisks.changes();

        let medium = LoopMedium::new(MediumFormat::ExFat, 32 * MIB);
        let mut notices = 0;
        wait_until(|| {
            notices += changes.try_iter().count();
            notices > 0 && volume_at(&udisks.snapshot(), medium.path()).is_some()
        });

        let root = medium.path().to_owned();
        let before = notices;
        drop(medium);
        wait_until(|| {
            notices += changes.try_iter().count();
            notices > before && volume_at(&udisks.snapshot(), &root).is_none()
        });
    });
}

#[test]
#[ignore = "needs sudo, loop devices and udisks2"]
fn a_real_babawus_medium_is_ready() {
    for (format, real_format) in [
        (MediumFormat::ExFat, Format::ExFat),
        (MediumFormat::Ext4, Format::Ext4),
    ] {
        with_udisks(|udisks| {
            let loop_medium = LoopMedium::new(format, 32 * MIB);
            let root = loop_medium.path();
            let computer_id = this_computer_id(&System).unwrap().expect("a computer ID");
            let this = ThisProcess::read(&System, &computer_id).unwrap();
            let username = glib::user_name().to_string_lossy().into_owned();

            std::fs::create_dir(root.join(".babawus")).unwrap();
            let mut config = Config::new();
            config
                .add_computer(&computer_id, "pc", "mint", &[])
                .unwrap();
            config.add_account(&computer_id, &username).unwrap();
            save(&RealFs, &System, root, real_format, &config).unwrap();

            // The status depends on the file system, which udisks2 can report after the mount.
            let mut snapshot = Snapshot::default();
            wait_for(
                || {
                    snapshot = udisks.snapshot();
                    volume_at(&snapshot, root).is_some_and(|volume| !volume.file_system.is_empty())
                },
                || reported(udisks, root),
            );
            let medium = Medium {
                drive: Drive::default(),
                volume: volume_at(&snapshot, root).unwrap().clone(),
                root: root.to_owned(),
            };
            let viewer = Viewer {
                system: &RealFs,
                locks: &System,
                this: &this,
                username: &username,
            };

            assert_eq!(
                viewer.status(&RealFs, &medium),
                Status::Ready { last_backup: None },
                "{format:?}"
            );

            loop_medium.remount_read_only();
            wait_until(|| {
                volume_at(&udisks.snapshot(), root).is_some_and(|volume| volume.read_only)
            });
            let medium = Medium {
                volume: volume_at(&udisks.snapshot(), root).unwrap().clone(),
                ..medium
            };
            assert_eq!(
                viewer.status(&RealFs, &medium),
                Status::WriteProtected,
                "{format:?}"
            );
        });
    }
}
