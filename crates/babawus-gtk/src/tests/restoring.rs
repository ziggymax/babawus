//! The Restore window (T-259).

use gtk4::prelude::*;
use gtk4::{CheckButton, Label, Window};

use super::display::on_display;
use super::driver::{
    A, Babawus, all, button, can_press, everywhere, press, row, sees, sees_no, sees_part, tick,
    wait_for,
};
use super::looks;

const TITLE: &str = "Restore from BACKUP-A";
const IN_PLACE: &str = "Put them back in the folders they came from";
const ELSEWHERE: &str = "Put them in another folder:";
const ANNA: &str = "BabawusTest/Letters/anna.txt";

/// Babawus with a backup on BACKUP-A, and its Restore window open.
fn restoring() -> Babawus {
    let babawus = Babawus::new();
    babawus.add_file(ANNA, b"Dear Anna");
    babawus.add_file("BabawusTest/Letters/old/draft.txt", b"A draft");
    babawus.add_file("BabawusTest/Photos/big.bin", b"Big");
    babawus.set_up(A, &["BabawusTest"]);
    babawus.plug_in(&[A]);
    babawus.start();
    press("Start backup");
    sees("All good");
    press("Back");
    press("Restore files…");
    babawus.window(TITLE);
    sees("Your home folder");
    babawus
}

fn open_folders(names: &[&str]) {
    for name in names {
        row(name).open();
    }
}

/// The folder that the window suggests to restore into.
fn suggested(babawus: &Babawus) -> String {
    let window = babawus.window(TITLE);
    wait_for("the suggested folder", || {
        let mut labels = all::<Label>(&window).into_iter();
        let found = labels.find(|label| label.text().contains("/Restored from BACKUP-A"))?;
        Some(found.text().to_string())
    })
}

fn sees_it_gone(babawus: &Babawus) {
    wait_for("the Restore window to close", || {
        (babawus.window_count() == 1).then_some(())
    });
}

fn is_chosen(text: &str) -> bool {
    let mut checks = everywhere::<CheckButton>().into_iter();
    let check = checks.find(|check| check.label().as_deref() == Some(text));
    check.unwrap().is_active()
}

#[test]
fn the_ticked_files_go_into_another_folder() {
    on_display(|| {
        let babawus = restoring();
        assert!(!Window::is_modal(&babawus.window(TITLE)));
        sees_part("Restore files for ");
        sees("Versions");
        sees("Select a file to see its versions.");
        assert!(is_chosen(IN_PLACE));
        let restore = button("Restore").unwrap();
        assert!(!restore.is_sensitive());
        assert_eq!(
            restore.tooltip_text().as_deref(),
            Some("Tick the files and folders to restore first")
        );

        open_folders(&["BabawusTest", "Letters"]);
        row("Letters").click();
        row("anna.txt").click();
        looks("anna.txt", "[ ] ~anna.txt~ (Left out)");
        looks("Letters", "[-] Letters");
        looks("BabawusTest", "[-] BabawusTest");
        looks("Your home folder", "[-] Your home folder");

        tick(ELSEWHERE);
        let folder = suggested(&babawus);
        press("Restore");
        sees_part("1 file restored (");
        assert!(can_press("Open folder"));
        let draft = format!("{folder}/BabawusTest/Letters/old/draft.txt");
        assert_eq!(babawus.contents(draft).as_deref(), Some("A draft"));
        let anna = format!("{folder}/{ANNA}");
        assert_eq!(babawus.contents(anna), None);
        // The ticks are gone, and the folders still open.
        looks("Letters", "[ ] Letters");
        looks("anna.txt", "[ ] anna.txt");
        assert_ne!(suggested(&babawus), folder);
    });
}

#[test]
fn a_file_already_there_is_kept_beside_the_restored_one() {
    on_display(|| {
        let babawus = restoring();
        babawus.add_file(ANNA, b"Dear Anna, again");
        open_folders(&["BabawusTest", "Letters"]);
        row("anna.txt").click();
        press("Restore");
        sees("One of the files is already there");
        for answer in ["Replace them", "Skip them", "Cancel"] {
            assert!(can_press(answer));
        }
        press("Keep both");
        sees_part("1 file restored (");
        let folder = babawus.in_home("BabawusTest/Letters");
        let mut names = babawus.names_in(&folder);
        names.retain(|name| name.starts_with("anna (") && name.ends_with(").txt"));
        assert_eq!(names.len(), 1);
        assert_eq!(
            babawus.contents(folder.join(&names[0])).as_deref(),
            Some("Dear Anna")
        );
        assert_eq!(
            babawus.contents(babawus.in_home(ANNA)).as_deref(),
            Some("Dear Anna, again")
        );
    });
}

#[test]
fn a_files_versions_show_beside_the_tree() {
    on_display(|| {
        let babawus = restoring();
        babawus.add_file(ANNA, b"Dear Anna, second letter");
        press("Close");
        sees_it_gone(&babawus);
        press("Start backup");
        sees("All good");
        press("Back");
        press("Restore files…");
        open_folders(&["BabawusTest", "Letters"]);
        row("anna.txt").select();
        sees("Versions of anna.txt");
        let versions = wait_for("the versions", || {
            let checks = everywhere::<CheckButton>().into_iter();
            let texts = checks.filter_map(|check| check.label()).collect::<Vec<_>>();
            let found: Vec<_> = texts
                .into_iter()
                .filter(|text| {
                    text.starts_with("Newest copy, changed ") || text.starts_with("Replaced ")
                })
                .collect();
            (found.len() == 2).then_some(found)
        });
        tick(&versions[1]);
        wait_for("the note of the version", || {
            row("anna.txt")
                .looks()
                .contains("Version of ")
                .then_some(())
        });
        tick(ELSEWHERE);
        let folder = suggested(&babawus);
        press("Restore");
        sees_part("1 file restored (");
        assert_eq!(
            babawus.contents(format!("{folder}/{ANNA}")).as_deref(),
            Some("Dear Anna")
        );
    });
}

/// Starts to restore `big.bin` into another folder, and gives what holds it and that folder.
fn restore_big(babawus: &Babawus) -> (babawus_core::fs::fake::Held, String) {
    let user = gtk4::glib::user_name();
    let copy = format!(
        "/media/usera/BACKUP-A/backup/mint/{}/BabawusTest/Photos/big.bin",
        user.to_string_lossy()
    );
    let held = babawus.hold(copy);
    open_folders(&["BabawusTest", "Photos"]);
    row("big.bin").click();
    tick(ELSEWHERE);
    let folder = suggested(babawus);
    press("Restore");
    sees("Restoring… 0 of 1 files");
    (held, folder)
}

#[test]
fn a_cancelled_restore_leaves_no_part_of_a_file() {
    on_display(|| {
        let babawus = restoring();
        let (held, folder) = restore_big(&babawus);
        assert!(!can_press("Restore"));
        press("Cancel");
        drop(held);
        sees("The restore was stopped. Nothing was restored.");
        assert!(babawus.files_below(&folder).is_empty());
    });
}

#[test]
fn closing_the_window_during_a_restore_asks_first() {
    on_display(|| {
        let babawus = restoring();
        let (held, _) = restore_big(&babawus);
        press("Close");
        sees("Stop restoring?");
        press("Keep restoring");
        sees_no("Stop restoring?");
        sees("Restoring… 0 of 1 files");
        press("Close");
        sees("Stop restoring?");
        press("Stop");
        drop(held);
        sees_it_gone(&babawus);

        // It opens as the first time.
        press("Restore files…");
        babawus.window(TITLE);
        sees("Your home folder");
        sees("Select a file to see its versions.");
    });
}

#[test]
fn ejecting_the_stick_closes_its_restore_window() {
    on_display(|| {
        let babawus = restoring();
        babawus.press_eject("BACKUP-A");
        sees("You can pull out BACKUP-A now.");
        babawus.plug_in(&[]);
        wait_for("the Restore window to close", || {
            let mut windows = Window::list_toplevels().into_iter();
            let title = |window: gtk4::Widget| window.downcast::<Window>().ok()?.title();
            (!windows.any(|window| title(window).as_deref() == Some(TITLE))).then_some(())
        });
        press("OK");
        sees("Plug in your backup stick");
        babawus.plug_in(&[A]);
        babawus.stick_row("BACKUP-A");
    });
}
