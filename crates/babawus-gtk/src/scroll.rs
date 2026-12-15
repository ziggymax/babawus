//! Starting pages at the top. A page that scrolls starts at the top whenever it opens or
//! changes part, so that its heading is always seen first (issue 118). Only the history opens at
//! its end, where the newest run is, below a heading that doesn't scroll (T-221).

use std::cell::Cell;
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{Adjustment, ScrolledWindow, Widget, glib};

/// Scrolls every scrolled area inside `widget`, `widget` included, back to the top.
pub fn to_top(widget: &impl IsA<Widget>) {
    let widget = widget.as_ref();
    if let Some(scroll) = widget.downcast_ref::<ScrolledWindow>() {
        let adjustment = scroll.vadjustment();
        adjustment.set_value(adjustment.lower());
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        to_top(&current);
        child = current.next_sibling();
    }
}

/// While the flag returned is set, `scroll` shows the end of what is in it, also when that grows
/// or the window changes size. Scrolling away from the end clears it.
pub fn keep_at_end(scroll: &ScrolledWindow) -> Rc<Cell<bool>> {
    let end = |adjustment: &Adjustment| {
        (adjustment.upper() - adjustment.page_size()).max(adjustment.lower())
    };
    let at_end = Rc::new(Cell::new(false));
    let adjustment = scroll.vadjustment();
    // This tells the size of what is in it, but in the middle of laying it out, when scrolling
    // would not be drawn. So that is done right after.
    let flag = at_end.clone();
    adjustment.connect_changed(move |adjustment| {
        if !flag.get() {
            return;
        }
        let flag = flag.clone();
        let adjustment = adjustment.clone();
        glib::idle_add_local_full(glib::Priority::HIGH_IDLE, move || {
            if flag.get() {
                adjustment.set_value(end(&adjustment));
            }
            glib::ControlFlow::Break
        });
    });
    let flag = at_end.clone();
    adjustment.connect_value_changed(move |adjustment| {
        if adjustment.value() < end(adjustment) - 1.0 {
            flag.set(false);
        }
    });
    at_end
}
