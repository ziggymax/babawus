//! Ejecting a stick, from the list and after a backup (T-259).

use babawus_core::ports::EjectError;

use super::display::on_display;
use super::driver::{A, B, Babawus, can_press, press, sees, sees_no, wait_for};

const A_IS_OUT: &str = "You can pull out BACKUP-A now.";
const IN_USE: &str = "BACKUP-A is still in use by a program, for example a terminal or a file being copied. Close it, or wait until it has finished, and try again. #33";

/// Babawus with both sticks in, each ready to back up a file, and BACKUP-A selected.
fn with_two_sticks() -> Babawus {
    let babawus = Babawus::new();
    babawus.add_file("Documents/letter.txt", b"Dear");
    babawus.set_up(A, &["Documents"]);
    babawus.set_up(B, &["Documents"]);
    babawus.plug_in(&[A, B]);
    babawus.start();
    babawus.select("BACKUP-A");
    sees("Ready");
    babawus
}

fn lists(babawus: &Babawus, names: &[&str]) {
    wait_for(&format!("the sticks {names:?}"), || {
        (babawus.sticks() == names).then_some(())
    });
}

#[test]
fn a_stick_is_ejected_after_its_backup() {
    on_display(|| {
        let babawus = with_two_sticks();
        press("Start backup");
        sees("All good");
        babawus.eject(
            || press("Eject BACKUP-A"),
            || sees("Ejecting BACKUP-A…"),
            &[B],
        );
        sees(A_IS_OUT);
        press("OK");
        sees_no(A_IS_OUT);
        lists(&babawus, &["BACKUP-B"]);

        babawus.plug_in(&[A, B]);
        lists(&babawus, &["BACKUP-A", "BACKUP-B"]);
    });
}

#[test]
fn a_stick_in_use_stays_until_it_is_free() {
    on_display(|| {
        let babawus = with_two_sticks();
        babawus.ejecting_fails(EjectError::Busy);
        babawus.press_eject("BACKUP-A");
        sees(IN_USE);
        press("OK");
        sees_no(IN_USE);
        lists(&babawus, &["BACKUP-A", "BACKUP-B"]);

        babawus.ejecting_works();
        babawus.press_eject("BACKUP-A");
        sees(A_IS_OUT);
        babawus.plug_in(&[B]);
        press("OK");
        lists(&babawus, &["BACKUP-B"]);
    });
}

#[test]
fn ejecting_one_stick_leaves_the_other_selected() {
    on_display(|| {
        let babawus = with_two_sticks();
        babawus.press_eject("BACKUP-B");
        sees("You can pull out BACKUP-B now.");
        babawus.plug_in(&[A]);
        press("OK");
        lists(&babawus, &["BACKUP-A"]);
        assert_eq!(babawus.selected(), "BACKUP-A");
        assert!(can_press("Start backup"));
    });
}
