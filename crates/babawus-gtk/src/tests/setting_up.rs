//! Setting up a stick, from "Change setup…" to the file on the stick (T-259).

use super::display::on_display;
use super::driver::{A, Babawus, can_press, number, press, row, sees, sees_no, sees_part};
use super::looks;

const OLDER: &str = "Older versions to keep:";
const DAYS: &str = "Remind after days without a backup:";

/// Babawus with an empty BACKUP-A selected, and Advanced on.
fn with_an_empty_stick() -> Babawus {
    let babawus = Babawus::new();
    babawus.add_file("BabawusTest/Letters/anna.txt", b"Dear Anna");
    babawus.add_file("BabawusTest/Letters/notes.tmp", b"Scratch");
    babawus.add_file("BabawusTest/Letters/old/draft.txt", b"A draft");
    babawus.add_file("BabawusTest/meeting: notes.txt", b"Notes");
    babawus.add_file("BabawusTest/aux.txt", b"More");
    babawus.add_file(".local/share/Trash/old.txt", b"Gone");
    babawus.add_file(".secret/key", b"Key");
    babawus.prepare(A);
    babawus.plug_in(&[A]);
    babawus.start();
    babawus.select("BACKUP-A");
    babawus.turn_advanced_on();
    babawus
}

#[test]
fn a_stick_is_set_up_and_then_ready() {
    on_display(|| {
        let babawus = with_an_empty_stick();
        press("Change setup…");
        sees("Setup of this stick");
        sees_part("This computer (mint) isn't set up on this stick yet.");
        press("Add this computer and your account");
        sees("mint (this computer)");
        sees_part("(you) · nothing chosen yet");
        assert_eq!(number(OLDER).value(), 10.0);
        assert_eq!(number(DAYS).value(), 7.0);
        assert!(can_press("Save"));

        press("Back");
        sees("Leave without saving?");
        press("Keep editing");
        sees_no("Leave without saving?");
        sees("mint (this computer)");

        press("Choose what to back up…");
        sees("Your home folder");
        sees_no(".secret");
        row(".local").open();
        row("share").open();
        looks("Trash", "[ ] ~Trash~ (Left out)");
        row("BabawusTest").click();
        row("BabawusTest").open();
        row("Letters").open();
        looks(
            "notes.tmp",
            "[ ] ~notes.tmp~ (Left out by the name pattern *.tmp)",
        );
        sees("2 files and folders have names this stick can't store");
        sees_part("Chosen: 4 files (");
        sees_part("free on the stick");
        row("anna.txt").click();
        looks("anna.txt", "[ ] ~anna.txt~ (Left out)");
        looks("Letters", "[-] Letters");
        sees_part("Chosen: 3 files (");
        press("Done");
        sees_part("(you) · 1 file or folder chosen");

        press("Save");
        sees("Stick setup saved.");
        press("Back");
        sees("Ready");
        sees("No backup yet");
        assert!(can_press("Start backup"));

        let file = babawus.setup_file(A);
        for line in [
            "config_format = 3",
            "older_versions = 10",
            "run_check_days = 7",
            "exclude_files = [\"BabawusTest/Letters/anna.txt\"]",
            concat!("config_app_version = \"", env!("CARGO_PKG_VERSION"), "\""),
            "config_update_utc = \"2027-01-15 08:00:00 UTC\"",
        ] {
            assert!(file.contains(line), "no {line:?} in {file}");
        }
    });
}

#[test]
fn a_stick_that_is_exfat_already_is_set_up_without_formatting_it() {
    on_display(|| {
        let babawus = Babawus::new();
        babawus.add_photo(A);
        babawus.plug_in(&[A]);
        babawus.start();
        babawus.select("BACKUP-A");
        babawus.sees_in_list("BACKUP-A", "Not set up for you");
        assert!(!can_press("Start backup"));
        babawus.turn_advanced_on();
        press("Change setup…");
        press("Add this computer and your account");
        press("Save");
        sees("Stick setup saved.");
        press("Back");
        sees("No backup yet");
        babawus.sees_in_list("BACKUP-A", "Ready");
        assert!(babawus.has_photo(A));
    });
}

#[test]
fn turning_advanced_off_asks_about_unsaved_changes() {
    on_display(|| {
        let babawus = Babawus::new();
        babawus.plug_in_stick();
        babawus.start();
        babawus.turn_advanced_on();
        press("Change setup…");
        number(OLDER).set_value(11.0);
        babawus.choose(&["Advanced"]);
        sees("Leave without saving?");
        press("Keep editing");
        sees_no("Leave without saving?");
        sees("Setup of this stick");
        assert_eq!(number(OLDER).value(), 11.0);
        assert!(babawus.is_ticked("advanced"));

        babawus.choose(&["Advanced"]);
        press("Leave without saving");
        sees_no("Setup of this stick");
        sees("Ready");
        assert!(!babawus.has_marker());
        assert!(babawus.setup_file(A).contains("older_versions = 10"));
    });
}

#[test]
fn a_setup_changed_by_hand_is_checked_and_saved_again() {
    on_display(|| {
        let babawus = Babawus::new();
        babawus.plug_in_stick();
        babawus.change_setup_file(A, "older_versions = 10", "older_versions = 11");
        babawus.start();
        babawus.select("BACKUP-A");
        sees("Needs attention");

        babawus.turn_advanced_on();
        press("Change setup…");
        sees_part("The setup on this stick was changed outside Babawus, or is damaged.");
        assert_eq!(number(OLDER).value(), 11.0);
        number(OLDER).set_value(10.0);
        number(DAYS).set_value(8.0);
        press("Save");
        sees("Stick setup saved.");
        press("Back");
        sees("Ready");
        let file = babawus.setup_file(A);
        assert!(file.contains("older_versions = 10") && file.contains("run_check_days = 8"));
    });
}
