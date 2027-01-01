//! The reminder, its switch in the menu, and Babawus open for another account (T-259).

use std::cell::RefCell;
use std::rc::Rc;

use super::display::on_display;
use super::driver::{A, Babawus, can_press, press, sees, wait_for};
use crate::{activate, show_reminder};

const SWITCH: &str = "Remind me at login";

#[test]
fn the_reminder_closes_or_opens_babawus() {
    on_display(|| {
        let babawus = Babawus::new();
        let (app, ports) = babawus.parts();
        let lock = Rc::new(RefCell::new(None));
        show_reminder(app, ports, 9, &lock);
        sees("Your last backup was 9 days ago.");
        sees("Do you want to back up now?");
        press("Not now");
        babawus.sees_it_closed();

        show_reminder(app, ports, 9, &lock);
        press("Back up now");
        sees("Plug in your backup stick");
        assert_eq!(babawus.window_count(), 1);
    });
}

#[test]
fn a_backup_notes_its_time_and_days_for_the_reminder() {
    on_display(|| {
        let babawus = Babawus::new();
        babawus.add_file("Documents/letter.txt", b"Dear");
        babawus.set_up(A, &["Documents"]);
        babawus.plug_in(&[A]);
        babawus.start();
        press("Start backup");
        sees("All good");
        let noted = babawus.contents(babawus.in_home(".local/state/babawus/last_backup"));
        assert_eq!(
            noted.as_deref(),
            Some("last_backup = \"2027-01-15 08:00:00 +0000\"\nrun_check_days = 7\n")
        );
    });
}

#[test]
fn the_reminder_is_switched_in_the_menu_under_advanced() {
    on_display(|| {
        let babawus = Babawus::new();
        let entry =
            babawus.in_home(".config/autostart/io.github.ziggymax.Babawus-reminder.desktop");
        babawus.start();
        assert!(!babawus.menu().contains(&SWITCH.to_owned()));
        babawus.turn_advanced_on();
        let menu = babawus.menu();
        let place = menu
            .iter()
            .position(|item| item == SWITCH)
            .expect("the switch");
        assert_eq!((&*menu[place - 1], &*menu[place + 1]), ("Advanced", "Help"));
        assert!(!babawus.is_ticked("reminder"));

        babawus.choose(&[SWITCH]);
        let text = babawus.contents(&entry).expect("the entry");
        assert!(text.contains("babawus --checklastbackup"), "{text}");
        babawus.close();
        babawus.start();
        babawus.turn_advanced_on();
        assert!(babawus.is_ticked("reminder"));
        babawus.choose(&[SWITCH]);
        assert!(!babawus.is_ticked("reminder"));
        assert_eq!(babawus.contents(&entry), None);
    });
}

#[test]
fn babawus_opens_once_per_computer_and_once_per_user() {
    on_display(|| {
        let babawus = Babawus::new();
        let (app, ports) = babawus.parts();
        let lock = Rc::new(RefCell::new(None));
        *babawus.locks().computer_lock.lock().unwrap() = Some("anna".to_owned());
        activate(app, ports, &lock);
        sees("Babawus is already open for anna on this computer.");
        sees("Ask them to close it, or switch to their account. #4");
        assert!(can_press("OK"));
        press("OK");
        babawus.sees_it_closed();

        *babawus.locks().computer_lock.lock().unwrap() = None;
        activate(app, ports, &lock);
        sees("Plug in your backup stick");
        activate(app, ports, &lock);
        wait_for("still one window", || {
            (babawus.window_count() == 1).then_some(())
        });
    });
}
