//! Backing up, the history, stopping a backup, and pulling out the stick in the middle of one
//! (T-259).

use std::time::Duration;

use gtk4::ProgressBar;
use gtk4::prelude::*;

use super::display::on_display;
use super::driver::{
    A, B, Babawus, button, can_press, everywhere, press, row, sees, sees_no, sees_part,
    shown_texts, wait_for,
};

const BIG: &str = "BabawusTest/Photos/big.bin";
const HOUR: Duration = Duration::from_secs(60 * 60);

/// Babawus with BACKUP-A ready to back up `BabawusTest`.
fn ready() -> Babawus {
    let babawus = Babawus::new();
    babawus.add_test_files();
    babawus.set_up(A, &["BabawusTest"]);
    babawus.plug_in(&[A]);
    babawus.start();
    sees("Ready");
    babawus
}

/// Backs up, up to the verdict.
fn back_up(verdict: &str) {
    press("Start backup");
    press("Back up the rest");
    sees(verdict);
}

#[test]
fn a_backup_shows_the_names_its_progress_and_its_verdict() {
    on_display(|| {
        let babawus = ready();
        babawus.add_secret();
        let held = babawus.hold(babawus.in_home(BIG));
        press("Start backup");
        sees("2 files and folders have names this stick can't store");
        sees_part("/home/usera/BabawusTest/meeting: notes.txt");
        sees_part("#25");
        sees_part("/home/usera/BabawusTest/aux.txt");
        sees_part("#64");
        assert!(!shown_texts().iter().any(|text| text.contains("secret.txt")));
        assert!(can_press("Cancel"));

        let flush = babawus.hold("/media/usera/BACKUP-A");
        press("Back up the rest");
        sees("Backing up…");
        sees_part("To back up: ");
        sees_part("Files left: ");
        sees_part("Left to copy: ");
        assert!(!everywhere::<ProgressBar>().is_empty());
        drop(held);
        sees("Finishing… Don't pull out the stick yet.");
        assert!(!can_press("Cancel"));
        drop(flush);

        sees("Some files were skipped");
        sees_part("Name has characters this stick can't store: 1 file #25");
        sees_part("Name is one Windows keeps for a device, such as CON or LPT1: 1 file #64");
        sees_part("Couldn't be read: 1 file #19");
        sees("Look up its number in Help to see what to do.");
        sees_part("Copied: 3 files (");
        sees_part("Last backup: today at ");
        assert!(can_press("Eject BACKUP-A"));

        press("Back");
        back_up("Some files were skipped");
        sees("Copied: 0 files (0 bytes)");
    });
}

#[test]
fn the_history_shows_every_run_and_the_log_only_under_advanced() {
    on_display(|| {
        let babawus = ready();
        back_up("Some files were skipped");
        press("Back");
        babawus.later(HOUR);
        back_up("Some files were skipped");
        press("Back");
        press("Show history");
        sees("Backups to this stick");
        sees("Today, 08:00:00");
        let texts = shown_texts();
        let place = |text: &str| texts.iter().position(|shown| shown == text).unwrap();
        assert!(
            place("Today, 08:00:00") < place("Today, 09:00:00"),
            "{texts:#?}"
        );
        let times = |text: &str| texts.iter().filter(|shown| *shown == text).count();
        assert_eq!(times("Some files were skipped"), 2);
        assert_eq!(times("Skipped: 2 files"), 2);
        assert_eq!(
            texts
                .iter()
                .filter(|text| text.ends_with(" on mint"))
                .count(),
            2
        );

        assert!(button("Open the log").is_none());
        babawus.turn_advanced_on();
        assert!(can_press("Open the log"));
        press("Back");
        sees("Ready");
    });
}

#[test]
fn whats_backed_up_lists_what_is_chosen_and_left_out() {
    on_display(|| {
        let babawus = Babawus::new();
        babawus.add_test_files();
        babawus.set_up(A, &["BabawusTest"]);
        babawus.plug_in(&[A]);
        babawus.start();
        babawus.turn_advanced_on();
        press("Change setup…");
        press("Choose what to back up…");
        row("BabawusTest").open();
        row("Letters").open();
        row("anna.txt").click();
        press("Done");
        press("Save");
        sees("Stick setup saved.");
        press("Back");

        press("What's backed up");
        sees("What's backed up to this stick");
        sees_part("BabawusTest");
        sees("Left out:");
        sees_part("BabawusTest/Letters/anna.txt");
        sees_part(".local/share/Trash");
        sees_part("Anything named ");
    });
}

#[test]
fn a_stick_another_account_uses_gets_this_account_too() {
    on_display(|| {
        let babawus = Babawus::new();
        babawus.add_test_files();
        babawus.set_up_for(B, "standard", &["StandardTest"]);
        babawus.plug_in(&[B]);
        babawus.start();
        sees("Not set up for you");
        babawus.turn_advanced_on();
        press("Change setup…");
        sees_part("standard · 1 file or folder chosen");
        let add = wait_for("the button to add the account", || {
            let texts = everywhere::<gtk4::Button>().into_iter();
            texts
                .filter_map(|button| button.label())
                .find(|label| label.starts_with("Add “"))
        });
        press(&add);
        press("Choose what to back up…");
        row("BabawusTest").click();
        press("Done");
        sees_part("(you) · 1 file or folder chosen");
        press("Save");
        sees("Stick setup saved.");
        press("Back");
        sees("Ready");
        sees("No backup yet");
        assert!(babawus.setup_file(B).contains("username = \"standard\""));
        back_up("Some files were skipped");
        press("Back");
        assert_eq!(babawus.selected(), "BACKUP-B");
    });
}

#[test]
fn cancel_at_the_names_goes_back_at_once() {
    on_display(|| {
        let babawus = ready();
        press("Start backup");
        sees("2 files and folders have names this stick can't store");
        press("Cancel");
        sees("Ready");
        sees("No backup yet");
        assert_eq!(babawus.window_count(), 1);
    });
}

#[test]
fn a_backup_is_stopped_only_after_a_question() {
    on_display(|| {
        let babawus = ready();
        let held = babawus.hold(babawus.in_home(BIG));
        press("Start backup");
        press("Back up the rest");
        sees("Backing up…");
        press("Cancel");
        sees("Stop the backup?");
        press("Keep going");
        sees_no("Stop the backup?");
        sees("Backing up…");
        drop(held);
        sees("Some files were skipped");
        press("Back");

        babawus.add_file(BIG, b"Changed");
        let held = babawus.hold(babawus.in_home(BIG));
        press("Start backup");
        press("Back up the rest");
        sees("Backing up…");
        press("Cancel");
        press("Stop backup");
        sees("Stopping at a safe point…");
        drop(held);
        sees("Backup not finished");
        sees("You stopped the backup.");
        press("Back");

        // Closing the window asks the same.
        babawus.add_file(BIG, b"Changed again");
        let held = babawus.hold(babawus.in_home(BIG));
        press("Start backup");
        press("Back up the rest");
        sees("Backing up…");
        babawus.ask_to_close();
        sees("Stop the backup?");
        press("Stop backup");
        sees("Stopping at a safe point…");
        drop(held);
        babawus.sees_it_closed();

        babawus.start();
        press("Show history");
        sees("Some files were skipped");
        let texts = shown_texts();
        let stopped = texts.iter().filter(|text| *text == "Backup not finished");
        assert_eq!(stopped.count(), 2);
    });
}

#[test]
fn a_question_about_a_backup_that_has_finished_goes_away() {
    on_display(|| {
        let babawus = ready();
        let held = babawus.hold(babawus.in_home(BIG));
        press("Start backup");
        press("Back up the rest");
        sees("Backing up…");
        press("Cancel");
        sees("Stop the backup?");
        drop(held);
        sees_no("Stop the backup?");
        sees("Some files were skipped");
    });
}

#[test]
fn a_stick_pulled_out_during_a_backup_catches_up_later() {
    on_display(|| {
        let babawus = ready();
        let held = babawus.hold(babawus.in_home(BIG));
        press("Start backup");
        press("Back up the rest");
        sees("Backing up…");
        babawus.pull_out_during(held);
        babawus.plug_in(&[]);
        sees("Backup not finished");
        sees("The stick was removed. #10");
        sees("Run the backup again. If it happens again, look up its number in Help.");
        let texts = shown_texts();
        assert!(
            !texts
                .iter()
                .any(|text| text.contains("Couldn't be written")),
            "{texts:#?}"
        );

        babawus.put_back();
        babawus.plug_in(&[A]);
        press("Back");
        babawus.select("BACKUP-A");
        sees("Ready");
        babawus.later(HOUR);
        back_up("Some files were skipped");
        assert_eq!(
            babawus.contents(
                "/media/usera/BACKUP-A/backup/mint/".to_owned()
                    + &gtk4::glib::user_name().to_string_lossy()
                    + "/"
                    + BIG
            ),
            Some("Big".to_owned())
        );
        press("Back");
        press("Show history");
        sees("The backup was interrupted. #11");
        sees("Some files were skipped");
    });
}

#[test]
fn a_backup_without_trouble_is_all_good() {
    on_display(|| {
        let babawus = Babawus::new();
        babawus.add_file("Documents/letter.txt", b"Dear");
        babawus.set_up(A, &["Documents"]);
        babawus.plug_in(&[A]);
        babawus.start();
        press("Start backup");
        sees("All good");
    });
}
