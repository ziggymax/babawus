//! Ejects a USB medium for checking by hand: it is unmounted and, if possible, powered off.
//!
//! `cargo run -p babawus-linux --example eject` lists the USB media.
//! `cargo run -p babawus-linux --example eject -- <object path>` ejects one.

use std::time::Instant;

use babawus_core::ports::Sticks;
use babawus_linux::RealSticks;

fn main() {
    let udisks = RealSticks::connect().expect("connect to udisks2");
    let snapshot = udisks.snapshot();
    let Some(path) = std::env::args().nth(1) else {
        println!("USB media:");
        for drive in snapshot.drives.iter().filter(|drive| drive.is_usb_medium()) {
            let power = if drive.can_power_off {
                "can power off"
            } else {
                "can't power off"
            };
            println!(
                "  {} ({} {}, {power})",
                drive.object_path, drive.vendor, drive.model
            );
        }
        return;
    };
    let drive = snapshot
        .drive(&path)
        .expect("a drive with that object path");
    let start = Instant::now();
    let result = udisks.eject(drive);
    println!("{result:?} after {:.1} s", start.elapsed().as_secs_f64());
}
