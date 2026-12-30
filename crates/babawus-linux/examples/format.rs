//! Formats a USB medium for checking by hand. This erases everything on the drive.
//!
//! `cargo run -p babawus-linux --example format` lists the drives that may be formatted.
//! `cargo run -p babawus-linux --example format -- <object path> <label> --erase-everything`
//! formats one as exFAT, after the same checks as Babawus.

use std::time::Instant;

use babawus_core::format::suggest_label;
use babawus_core::ports::Sticks;
use babawus_linux::RealSticks;

const CONFIRM: &str = "--erase-everything";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let udisks = RealSticks::connect().expect("connect to udisks2");
    let snapshot = udisks.snapshot();
    let [path, label, confirm] = args.as_slice() else {
        println!("Drives that may be formatted:");
        for target in snapshot.formattable() {
            let drive = &target.drive;
            println!(
                "  {} ({} {}, {} bytes, {:?}, {} mounted)",
                drive.object_path,
                drive.vendor,
                drive.model,
                drive.size,
                target.table,
                target.mounted.len()
            );
        }
        let labels = snapshot.volumes.iter().map(|volume| volume.label.as_str());
        println!("Suggested label: {}", suggest_label(labels));
        println!("To format one: <object path> <label> {CONFIRM}");
        return;
    };
    assert_eq!(confirm, CONFIRM, "confirm with {CONFIRM}");

    let drive = snapshot.drive(path).expect("a drive with that object path");
    println!("Formatting…");
    let start = Instant::now();
    let result = udisks.format(drive, label);
    let seconds = start.elapsed().as_secs_f64();
    match result {
        Ok(root) => println!("Done in {seconds:.1} s, mounted at {}", root.display()),
        Err(error) => println!(
            "Failed after {seconds:.1} s, nothing erased: {}: {error:?}",
            error.nothing_erased()
        ),
    }
}
