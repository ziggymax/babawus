//! The list of files and folders whose names a stick can't store, as the backup screen and
//! "Choose what to back up…" show it. What it says is the core's
//! ([`babawus_core::names_screen`]).

use std::cell::RefCell;

use babawus_core::names_screen::NamesShown;
use gtk4::pango::{AttrInt, AttrList, WrapMode};
use gtk4::prelude::*;
use gtk4::{Box, Label, Orientation};

const SPACING: i32 = 12;

pub struct NamesList {
    pub root: Box,
    list: RefCell<Box>,
    more: Label,
    /// What is in the list, to leave it alone while that stays the same.
    shown: RefCell<Option<NamesShown>>,
}

fn label() -> Label {
    Label::builder().xalign(0.0).wrap(true).build()
}

fn column(spacing: i32) -> Box {
    Box::new(Orientation::Vertical, spacing)
}

impl NamesList {
    pub fn new() -> Self {
        let list = column(SPACING);
        let more = label();
        let root = column(SPACING);
        root.append(&list);
        root.append(&more);
        Self {
            root,
            list: RefCell::new(list),
            more,
            shown: RefCell::new(None),
        }
    }

    /// Shows the names in `shown`, and how many more there are.
    pub fn show(&self, shown: &NamesShown) {
        if self.shown.borrow().as_ref() == Some(shown) {
            return;
        }
        // A new list, filled before it is put in place: GTK 4.14 can keep the height of a list
        // from before it was filled, and then draws what follows on top of it.
        let list = column(SPACING);
        for name in &shown.names {
            let path = label();
            // A long name without spaces mustn't make the window wider.
            path.set_wrap_mode(WrapMode::WordChar);
            // Nor may a hyphen that isn't in it show where it is broken.
            let attributes = AttrList::new();
            attributes.insert(AttrInt::new_insert_hyphens(false));
            path.set_attributes(Some(&attributes));
            path.set_label(&name.path);
            let reason = label();
            reason.set_margin_start(2 * SPACING);
            reason.set_label(&name.reason);
            let row = column(2);
            row.append(&path);
            row.append(&reason);
            list.append(&row);
        }
        let old = self.list.replace(list.clone());
        self.root.insert_child_after(&list, Some(&old));
        self.root.remove(&old);
        self.more
            .set_label(shown.more.as_deref().unwrap_or_default());
        self.more.set_visible(shown.more.is_some());
        self.shown.replace(Some(shown.clone()));
    }
}
