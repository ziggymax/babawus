//! Fixed IDs for the window's widgets, such as `start-backup`, so that a test can find each of
//! them whatever the language (T-172, issue 192).
//!
//! An ID is the widget's accessible description, which AT-SPI, the accessibility interface,
//! gives to a program that asks. It is only set when Babawus is started with `--debug=ids`,
//! since a screen reader would read a description out. AT-SPI's own "accessible ID" would not
//! be read out, but the GTK 4.14 of Linux Mint 22 doesn't give it.

use std::sync::atomic::{AtomicBool, Ordering};

use gtk4::prelude::*;
use gtk4::{Accessible, accessible};

static ON: AtomicBool = AtomicBool::new(false);

/// Makes [`set`] give widgets their IDs. Called once, before any window opens.
pub fn turn_on() {
    ON.store(true, Ordering::Relaxed);
}

/// Gives the widget the ID, if IDs are on. Widgets of the same kind, such as the rows of a
/// list, share an ID, and a test tells them apart by their texts or their order.
pub fn set(widget: &impl IsA<Accessible>, id: &str) {
    if ON.load(Ordering::Relaxed) {
        widget.update_property(&[accessible::Property::Description(id)]);
    }
}
