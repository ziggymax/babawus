//! Telling processes apart by their program, with real processes.

use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, SystemTime};

use babawus_core::fs::fake::FakeFs;
use babawus_core::lock::{Holder, ThisProcess, live_holder};
use babawus_core::log::new_run_id;
use babawus_core::medium::LOCK_FILE;
use babawus_core::ports::fake::RANDOMNESS;
use babawus_linux::System;

const COMPUTER: &str = "0123456789abcdef0123456789abcdef";
const SLEEP_IN_CHILD: &str = "BABAWUS_TEST_SLEEP";

fn root() -> PathBuf {
    PathBuf::from("/medium")
}

fn lock_path() -> PathBuf {
    root().join(LOCK_FILE)
}

fn holder(process_id: u32) -> Holder {
    Holder {
        run_id: new_run_id(&RANDOMNESS),
        account: "userb@mint".to_owned(),
        computer_id: COMPUTER.to_owned(),
        boot_id: String::new(),
        process_id,
    }
}

/// Keeps a copy of this test program running, for the test below.
#[test]
fn sleeps_when_started_by_another_test() {
    if std::env::var_os(SLEEP_IN_CHILD).is_some() {
        std::thread::sleep(Duration::from_secs(60));
    }
}

/// Starts a copy of this test program, and waits until it runs as this program. Until `exec`
/// has replaced it, the new process still has the name of the test thread that started it.
fn start_copy_of_this_program() -> Child {
    let child = Command::new(std::env::current_exe().unwrap())
        .args(["sleeps_when_started_by_another_test", "--exact"])
        .env(SLEEP_IN_CHILD, "1")
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let own = std::fs::read_to_string("/proc/self/comm").unwrap();
    let name = format!("/proc/{}/comm", child.id());
    let start = std::time::Instant::now();
    while std::fs::read_to_string(&name).ok().as_ref() != Some(&own) {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "the copy did not start"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    child
}

#[test]
fn real_processes_are_told_apart() {
    let this = ThisProcess::read(&System, COMPUTER).unwrap();
    assert_eq!(
        this.boot_id.len(),
        "11111111-2222-3333-4444-555555555555".len()
    );
    let medium = FakeFs::new();
    medium.add_file(root().join(".babawus/file"), b"", SystemTime::UNIX_EPOCH);
    let check = |process: &Child| {
        let holder = Holder {
            boot_id: this.boot_id.clone(),
            ..holder(process.id())
        };
        medium.add_file(
            lock_path(),
            toml::to_string(&holder).unwrap().as_bytes(),
            SystemTime::UNIX_EPOCH,
        );
        live_holder(&medium, &root(), &System, &this)
            .unwrap()
            .is_some()
    };

    let mut other_program = Command::new("sleep").arg("60").spawn().unwrap();
    assert!(!check(&other_program));
    other_program.kill().unwrap();
    other_program.wait().unwrap();

    let mut copy = start_copy_of_this_program();
    assert!(check(&copy));
    copy.kill().unwrap();
    copy.wait().unwrap();
    assert!(!check(&copy));
}
