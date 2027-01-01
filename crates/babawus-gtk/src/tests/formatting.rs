//! Advanced, and preparing a stick (T-259).

use gtk4::prelude::*;
use gtk4::{Entry, ScrolledWindow};

use super::display::on_display;
use super::driver::{
    A, B, BLANK_A, BLANK_B, Babawus, button, can_press, everywhere, press, sees, sees_no, tick,
    wait_for,
};

const UNDERSTOOD: &str = "I understand that everything on this stick will be erased";

fn name_field() -> Entry {
    wait_for("the field for the name", || everywhere::<Entry>().pop())
}

#[test]
fn advanced_asks_first_and_shows_a_marker_until_it_is_off() {
    on_display(|| {
        let babawus = Babawus::new();
        babawus.plug_in(&[BLANK_A]);
        babawus.start();
        babawus.select("15.5 GB");
        sees("Not a backup medium");
        assert!(button("Start backup").is_none());
        assert!(button("Prepare…").is_none());

        babawus.choose(&["Advanced"]);
        sees("Turn on the advanced functions?");
        press("Cancel");
        sees_no("Turn on the advanced functions?");
        assert!(!babawus.has_marker());
        assert!(!babawus.is_ticked("advanced"));

        babawus.turn_advanced_on();
        assert!(can_press("Prepare…"));

        // Off again, without a question.
        babawus.choose(&["Advanced"]);
        wait_for("no marker", || (!babawus.has_marker()).then_some(()));
        assert!(button("Prepare…").is_none());

        babawus.turn_advanced_on();
        babawus.close();
        babawus.start();
        assert!(!babawus.has_marker(), "Advanced is off at every start");
    });
}

#[test]
fn a_blank_stick_is_formatted_once_it_has_a_name_and_the_box_is_ticked() {
    on_display(|| {
        let babawus = Babawus::new();
        babawus.plug_in(&[BLANK_A]);
        babawus.start();
        babawus.select("15.5 GB");
        babawus.turn_advanced_on();
        press("Prepare…");
        sees("Prepare a stick");
        sees("Kingston DataTraveler 3.0 · 15.5 GB");
        assert_eq!(name_field().text(), "BACKUP-A");
        assert!(!can_press("Erase and format"));
        nothing_needs_scrolling();

        let rule = "Use 1 to 11 letters, digits and dashes, with no spaces.";
        tick(UNDERSTOOD);
        name_field().set_text("BACK UP");
        sees(rule);
        assert!(!can_press("Erase and format"));
        name_field().set_text("BACKUP-A");
        sees_no(rule);
        let erase = button("Erase and format").unwrap();
        assert!(erase.is_sensitive() && erase.has_css_class("destructive-action"));

        babawus.format(A, &[A], || {
            sees("Formatting BACKUP-A…");
            assert!(button("Back").is_none());
            babawus.ask_to_close();
            sees("Formatting BACKUP-A…");
            assert_eq!(babawus.window_count(), 1, "it can't be closed");
        });
        press("Back");
        sees("Not set up for you");
        assert_eq!(babawus.selected(), "BACKUP-A");
        let start = button("Start backup").unwrap();
        assert!(!start.is_sensitive());
        assert!(start.tooltip_text().is_some());
    });
}

/// Checks that no screen that shows is taller than its window.
fn nothing_needs_scrolling() {
    for scroll in everywhere::<ScrolledWindow>() {
        let adjustment = scroll.vadjustment();
        assert!(adjustment.upper() <= adjustment.page_size());
    }
}

#[test]
fn a_second_stick_gets_the_next_name() {
    on_display(|| {
        let babawus = Babawus::new();
        babawus.prepare(A);
        babawus.plug_in(&[A, BLANK_B]);
        babawus.start();
        babawus.select("31.0 GB");
        babawus.turn_advanced_on();
        press("Prepare…");
        sees("Kingston DataTraveler 3.0 · 31.0 GB");
        assert_eq!(name_field().text(), "BACKUP-B");
        nothing_needs_scrolling();
        tick(UNDERSTOOD);
        babawus.format(B, &[A, B], || sees("Formatting BACKUP-B…"));
        press("Back");
        wait_for("both sticks", || {
            (babawus.sticks() == ["BACKUP-A", "BACKUP-B"]).then_some(())
        });
    });
}

#[test]
fn turning_advanced_off_leaves_prepare_a_stick() {
    on_display(|| {
        let babawus = Babawus::new();
        babawus.plug_in(&[BLANK_A]);
        babawus.start();
        babawus.select("15.5 GB");
        babawus.turn_advanced_on();
        press("Prepare…");
        sees("Prepare a stick");
        babawus.choose(&["Advanced"]);
        sees_no("Prepare a stick");
        sees("Not a backup medium");
        assert!(!babawus.has_marker());
    });
}
