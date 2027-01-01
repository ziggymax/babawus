//! Tests of the real window, on the core's fakes and a display without a desktop (T-253). They
//! check that what the core says reaches the screen, and that what the user does reaches the
//! core. What the core says is tested there.

mod backing_up;
mod display;
mod driver;
mod ejecting;
mod formatting;
mod reminder;
mod restoring;
mod setting_up;

use display::on_display;
use driver::{Babawus, all, press, row, sees, sees_no, wait_for};
use gtk4::prelude::*;
use gtk4::{Expander, Image, Label, ListBoxRow, SearchEntry, SpinButton, TextView, Window};

#[test]
fn every_text_follows_the_language_and_the_choice_is_kept() {
    on_display(|| {
        let babawus = Babawus::new();
        babawus.start();
        sees("Plug in your backup stick");
        assert_eq!(
            babawus.submenu("Language"),
            ["Dansk", "Deutsch", "English *"]
        );

        babawus.choose(&["Language", "Deutsch"]);
        sees("Steck deinen Sicherungs-Stick ein");
        has_tooltip("Babawus vergisst nie");
        babawus.close();
        babawus.start();
        sees("Steck deinen Sicherungs-Stick ein");

        babawus.choose(&["Sprache", "Dansk"]);
        sees("Sæt dit backup-stik i");
        has_tooltip("Babawus glemmer aldrig");

        babawus.choose(&["Sprog", "English"]);
        sees("Plug in your backup stick");
        has_tooltip("Babawus never forgets");
    });
}

/// Checks that a picture, such as the logo, has the tooltip `text`.
fn has_tooltip(text: &str) {
    let windows = Window::list_toplevels();
    let mut images = windows.iter().flat_map(all::<Image>);
    assert!(images.any(|image| image.tooltip_text().as_deref() == Some(text)));
}

/// The Help window's parts.
struct Help {
    window: Window,
    search: SearchEntry,
    view: TextView,
}

impl Help {
    fn of(window: Window) -> Self {
        Self {
            search: all::<SearchEntry>(&window).remove(0),
            view: all::<TextView>(&window).remove(0),
            window,
        }
    }

    /// The count next to the search field, once it is `count`.
    fn counts(&self, count: &str) {
        wait_for(&format!("the count {count:?}"), || {
            let mut labels = all::<Label>(&self.window).into_iter();
            labels.any(|label| label.text() == count).then_some(())
        });
    }

    /// The line that the orange match is in, once that is in sight.
    fn current_line(&self) -> String {
        let buffer = self.view.buffer();
        let tag = buffer.tag_table().lookup("current").unwrap();
        wait_for("the current match in sight", || {
            let mut start = buffer.start_iter();
            if !start.has_tag(&tag) && !start.forward_to_tag_toggle(Some(&tag)) {
                return None;
            }
            let shown = self.view.visible_rect();
            let place = self.view.iter_location(&start);
            if place.y() < shown.y() || place.y() + place.height() > shown.y() + shown.height() {
                return None;
            }
            start.set_line_offset(0);
            let mut end = start;
            end.forward_to_line_end();
            Some(buffer.text(&start, &end, false).to_string())
        })
    }
}

#[test]
fn the_help_finds_words_and_follows_the_language() {
    on_display(|| {
        let babawus = Babawus::new();
        babawus.start();
        babawus.choose(&["Help"]);
        let help = Help::of(babawus.window("Help"));
        assert!(!help.window.is_modal());
        babawus.choose(&["Help"]);
        assert_eq!(
            babawus.window_count(),
            2,
            "the open Help comes to the front"
        );

        help.search.set_text("#25");
        help.counts("1 of 1");
        assert_eq!(
            help.current_line(),
            "#25 Name has characters this stick can't store."
        );

        help.search.set_text("#14");
        help.counts("3 of 4");
        assert_eq!(help.current_line(), "#14 The stick is full.");
        press("Next match (Enter)");
        help.counts("4 of 4");
        press("Next match (Enter)");
        help.counts("1 of 4");
        press("Previous match (Shift+Enter)");
        help.counts("4 of 4");
        press("Previous match (Shift+Enter)");
        help.counts("3 of 4");

        babawus.choose(&["Language", "Dansk"]);
        assert_eq!(help.window.title().as_deref(), Some("Hjælp"));
        help.counts("3 af 4");
        assert_eq!(help.current_line(), "#14 USB-stikket er fuldt.");
        babawus.choose(&["Sprog", "English"]);

        help.search.set_text("zzqx");
        help.counts("Not found");

        babawus.close();
        assert_eq!(babawus.window_count(), 0, "the Help closes with Babawus");
    });
}

#[test]
fn choose_what_to_back_up_shows_the_choice_and_follows_the_clicks() {
    on_display(|| {
        let babawus = Babawus::new();
        babawus.add_file("BabawusTest/Letters/anna.txt", b"Dear Anna");
        babawus.add_file("BabawusTest/Letters/notes.tmp", b"Scratch");
        babawus.add_file("BabawusTest/Letters/old/draft.txt", b"A draft");
        babawus.add_file("BabawusTest/meeting: notes.txt", b"Notes");
        babawus.add_file("BabawusTest/aux.txt", b"More");
        babawus.add_file(".secret/key", b"Key");
        babawus.plug_in_stick();
        babawus.start();
        babawus.choose(&["Advanced"]);
        press("Continue");
        press("Change setup…");
        press("Choose what to back up…");
        sees("Nothing is chosen yet.");

        row("BabawusTest").click();
        sees_no(".secret");
        row("BabawusTest").open();
        row("Letters").open();
        looks("BabawusTest", "[x] BabawusTest");
        looks("anna.txt", "[x] anna.txt");
        looks(
            "notes.tmp",
            "[ ] ~notes.tmp~ (Left out by the name pattern *.tmp)",
        );
        sees("2 files and folders have names this stick can't store");

        // The two names, in a list that opens.
        let names = expander("2 files and folders have names this stick can't store");
        sees_no("“/home/usera/BabawusTest/aux.txt”");
        names.activate();
        sees("“/home/usera/BabawusTest/aux.txt”");
        sees("“/home/usera/BabawusTest/meeting: notes.txt”");
        row("aux.txt").click();
        sees("1 file or folder has a name this stick can't store");
        sees_no("“/home/usera/BabawusTest/aux.txt”");

        row("old").click();
        looks("old", "[ ] ~old~ (Left out)");
        looks("Letters", "[-] Letters");
        looks("BabawusTest", "[-] BabawusTest");
        row("anna.txt").click();
        looks("anna.txt", "[ ] ~anna.txt~ (Left out)");
        row("anna.txt").click();
        looks("anna.txt", "[x] anna.txt");

        // Done keeps the choice, with its folders closed again.
        press("Done");
        press("Choose what to back up…");
        looks("BabawusTest", "[-] BabawusTest");
    });
}

#[test]
fn the_restore_window_has_a_close_button() {
    on_display(|| {
        let babawus = Babawus::new();
        babawus.plug_in_stick();
        babawus.start();
        press("Restore files…");
        babawus.window("Restore from BACKUP-A");
        press("Close this window");
        wait_for("the Restore window to close", || {
            (babawus.window_count() == 1).then_some(())
        });
    });
}

#[test]
fn a_computer_in_the_setup_is_not_highlighted_under_the_pointer() {
    on_display(|| {
        let babawus = Babawus::new();
        babawus.plug_in_stick();
        babawus.start();
        babawus.choose(&["Advanced"]);
        press("Continue");
        press("Change setup…");
        let spins = wait_for("the backup profile", || {
            let windows = Window::list_toplevels();
            windows.iter().flat_map(all::<SpinButton>).next()
        });
        let entry = spins.ancestor(ListBoxRow::static_type()).unwrap();
        // GTK highlights only the rows that can be activated.
        assert!(!entry.downcast::<ListBoxRow>().unwrap().is_activatable());
    });
}

/// Waits until the row named `name` looks like `wanted`.
fn looks(name: &str, wanted: &str) {
    wait_for(&format!("the row {wanted:?}"), || {
        (row(name).looks() == wanted).then_some(())
    });
}

/// The section that opens, titled `title`.
fn expander(title: &str) -> Expander {
    let windows = Window::list_toplevels();
    let mut expanders = windows.iter().flat_map(all::<Expander>);
    expanders
        .find(|expander| {
            all::<Label>(expander)
                .iter()
                .any(|label| label.text() == title)
        })
        .expect("the section")
}
