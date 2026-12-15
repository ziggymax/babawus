//! "Choose what to back up…": a tree of the home folder with a tick box on each row, the name
//! patterns, and live totals, with Done and Cancel. See issues 82 and 86-89. The choice, and
//! what each row shows, are the core's ([`babawus_core::app::ChooseView`]); this module puts
//! them on the screen and passes on what the user does.
//!
//! Folders are read when they are opened, on the main thread: one folder is quick to list.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;

use babawus_core::app::{ChooseEvent, ChooseView};
use babawus_core::choose_screen::{Entry, Row};
use babawus_core::fs::FileKind;
use babawus_core::start_screen::Mark;
use gtk4::prelude::*;
use gtk4::{
    Align, Box, Button, CheckButton, Entry as TextEntry, Expander, Image, Label, ListItem,
    ListView, NoSelection, Orientation, PolicyType, ScrolledWindow, Separator,
    SignalListItemFactory, Spinner, Switch, TreeExpander, TreeListModel, TreeListRow, gio, glib,
};

use crate::icons;
use crate::names_list::NamesList;

const MARGIN: i32 = 32;
const SPACING: i32 = 12;
/// The tree's least height. It grows to fill whatever height the window has
/// (`ui-review/UiReview.md` T01 at ccbfb96).
const TREE_HEIGHT: i32 = 72;
/// The height the tree keeps while a section below it is open, if there is room for it.
const TREE_WANTED_HEIGHT: i32 = 120;
/// How tall the name patterns, and the names that can't be stored, grow before they scroll, so
/// that opening them never makes the window taller. Only one of the two is open at a time.
const SECTION_HEIGHT: i32 = 160;

/// What the page asks of the window: the tree's rows, as GTK shows them, and where what the
/// user does goes.
pub trait ChooseHost {
    /// What is in the folder `entry`.
    fn children(&self, entry: &Entry) -> Vec<Entry>;
    /// How the row for `entry` looks, while the screen is open.
    fn row(&self, entry: &Entry) -> Option<Row>;
    fn send(&self, event: ChooseEvent);
}

/// The widgets of one row of the tree. GTK reuses them for whichever row is in view.
struct RowWidgets {
    check: CheckButton,
    name: Label,
    note: Label,
    icon: Image,
    entry: RefCell<Option<Entry>>,
}

/// What the tree's rows need, shared with GTK's callbacks.
struct Shared {
    host: Rc<dyn ChooseHost>,
    /// Set while rows are filled in, so that their tick boxes' signals are ignored.
    updating: Cell<bool>,
    /// The widgets of each row GTK has made, by its list item.
    rows: RefCell<HashMap<ListItem, Rc<RowWidgets>>>,
}

impl Shared {
    /// Fills in `row` for `entry`.
    fn show_row(&self, row: &RowWidgets, entry: &Entry) {
        let Some(shown) = self.host.row(entry) else {
            return;
        };
        self.updating.set(true);
        // The theme draws a tick over the dash if the box is also checked. A click goes by the
        // choice, not by the box, so this changes only how it looks.
        row.check.set_active(shown.ticked && !shown.partly);
        row.check.set_inconsistent(shown.partly);
        row.check.set_sensitive(shown.can_toggle);
        self.updating.set(false);
        let name = glib::markup_escape_text(&entry.name);
        if shown.crossed {
            row.name.set_markup(&format!("<s>{name}</s>"));
        } else {
            row.name.set_markup(&name);
        }
        row.note
            .set_label(shown.note.as_deref().unwrap_or_default());
        row.note.set_visible(shown.note.is_some());
        let icon = match entry.kind {
            FileKind::Dir => "folder",
            FileKind::File => "text-x-generic",
            FileKind::Other => "emblem-symbolic-link",
        };
        row.icon.set_icon_name(Some(icon));
    }

    /// Shows every row in view again, after the choice changed.
    fn refresh(&self) {
        let rows: Vec<Rc<RowWidgets>> = self.rows.borrow().values().cloned().collect();
        for row in rows {
            let entry = row.entry.borrow().clone();
            if let Some(entry) = entry {
                self.show_row(&row, &entry);
            }
        }
    }
}

/// What the tree was built for, and the rows shown for, to tell what to show again.
#[derive(Clone, PartialEq)]
struct Drawn {
    home: Entry,
    show_hidden: bool,
    revision: u64,
    patterns: Vec<String>,
    remove: &'static str,
}

pub struct ChoosePage {
    pub root: Box,
    title: Label,
    intro: Label,
    hidden_label: Label,
    hidden: Switch,
    tree_scroll: ScrolledWindow,
    /// The tree as shown, to keep its open folders open when it is built again.
    tree: RefCell<Option<TreeListModel>>,
    patterns_section: Expander,
    patterns_heading: Label,
    patterns_detail: Label,
    patterns: Box,
    pattern_entry: TextEntry,
    pattern_add: Button,
    pattern_problem: Label,
    counting: Spinner,
    totals: Label,
    warning: Label,
    warning_row: Box,
    /// The names that can't be stored, if there are any.
    names_row: Box,
    names_section: Expander,
    names_title: Label,
    names_detail: Label,
    names_list: NamesList,
    pub done: Button,
    pub cancel: Button,
    shared: Rc<Shared>,
    /// What is drawn, or `None` while the screen isn't open.
    drawn: RefCell<Option<Drawn>>,
}

fn label(class: Option<&str>) -> Label {
    let label = Label::builder().xalign(0.0).wrap(true).build();
    if let Some(class) = class {
        label.add_css_class(class);
    }
    label
}

fn column() -> Box {
    Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(SPACING)
        .build()
}

impl ChoosePage {
    pub fn new(host: Rc<dyn ChooseHost>) -> Rc<Self> {
        let title = label(Some("babawus-title"));
        let intro = label(None);
        let hidden_label = label(None);
        let hidden = Switch::builder().valign(Align::Center).build();
        let hidden_row = Box::new(Orientation::Horizontal, SPACING);
        hidden_row.append(&hidden);
        hidden_row.append(&hidden_label);
        let tree_scroll = ScrolledWindow::builder()
            .hscrollbar_policy(PolicyType::Never)
            .min_content_height(TREE_HEIGHT)
            .max_content_height(TREE_WANTED_HEIGHT)
            .propagate_natural_height(true)
            .vexpand(true)
            .build();
        tree_scroll.add_css_class("frame");

        let counting = Spinner::builder().spinning(true).build();
        let totals = label(Some("babawus-next-step"));
        let totals_row = Box::new(Orientation::Horizontal, 8);
        totals_row.append(&counting);
        totals_row.append(&totals);
        let warning = label(None);
        warning.set_hexpand(true);
        let warning_mark = icons::image(&icons::mark(Mark::Attention), 20);
        warning_mark.set_valign(Align::Start);
        let warning_row = Box::new(Orientation::Horizontal, 8);
        warning_row.append(&warning_mark);
        warning_row.append(&warning);

        let names_title = label(None);
        let names_detail = label(Some("dim-label"));
        let names_list = NamesList::new();
        // What to do about them scrolls with the names, which leaves more room for both.
        let names_box = column();
        names_box.append(&names_detail);
        names_box.append(&names_list.root);
        let names_scroll = ScrolledWindow::builder()
            .hscrollbar_policy(PolicyType::Never)
            .propagate_natural_height(true)
            .max_content_height(SECTION_HEIGHT)
            .child(&names_box)
            .build();
        // Framed like the tree, because on GNOME nothing else tells that there is more to scroll to.
        names_scroll.add_css_class("frame");
        names_scroll.set_margin_top(4);
        for set_margin in [
            WidgetExt::set_margin_top,
            WidgetExt::set_margin_bottom,
            WidgetExt::set_margin_start,
            WidgetExt::set_margin_end,
        ] {
            set_margin(&names_box, 8);
        }
        // Closed at first, like the name patterns: the title alone says that there are some.
        let names_section = Expander::builder()
            .label_widget(&names_title)
            .child(&names_scroll)
            .hexpand(true)
            .build();
        let names_mark = icons::image(&icons::mark(Mark::Attention), 20);
        names_mark.set_valign(Align::Start);
        let names_row = Box::new(Orientation::Horizontal, 8);
        names_row.append(&names_mark);
        names_row.append(&names_section);

        let patterns_heading = label(Some("babawus-next-step"));
        let patterns_detail = label(Some("dim-label"));
        let patterns = Box::new(Orientation::Vertical, 4);
        let pattern_entry = TextEntry::builder().width_chars(20).build();
        let pattern_add = Button::new();
        let add_row = Box::new(Orientation::Horizontal, 8);
        add_row.append(&pattern_entry);
        add_row.append(&pattern_add);
        let pattern_problem = label(Some("dim-label"));
        let patterns_scroll = ScrolledWindow::builder()
            .hscrollbar_policy(PolicyType::Never)
            .propagate_natural_height(true)
            .max_content_height(SECTION_HEIGHT)
            .child(&patterns)
            .build();
        let patterns_box = column();
        patterns_box.set_margin_top(8);
        patterns_box.append(&patterns_detail);
        patterns_box.append(&patterns_scroll);
        patterns_box.append(&add_row);
        patterns_box.append(&pattern_problem);
        // Closed at first, so that the tree gets the room (`ui-review/UiReview.md` T01 at ccbfb96).
        // Its title says what the heading inside it used to.
        let patterns_section = Expander::builder()
            .label_widget(&patterns_heading)
            .child(&patterns_box)
            .build();
        close_when_opened(&names_section, &patterns_section);
        close_when_opened(&patterns_section, &names_section);

        // The tree and the two sections scroll, so the page itself doesn't.
        let page = column();
        page.set_vexpand(true);
        page.set_margin_top(MARGIN);
        page.set_margin_bottom(SPACING);
        page.set_margin_start(MARGIN);
        page.set_margin_end(MARGIN);
        page.append(&title);
        page.append(&intro);
        page.append(&hidden_row);
        page.append(&tree_scroll);
        page.append(&totals_row);
        page.append(&warning_row);
        page.append(&names_row);
        page.append(&Separator::new(Orientation::Horizontal));
        page.append(&patterns_section);

        let done = Button::new();
        done.add_css_class("suggested-action");
        let cancel = Button::new();
        let buttons = Box::new(Orientation::Horizontal, 8);
        buttons.append(&done);
        buttons.append(&cancel);
        let bottom = column();
        bottom.set_margin_bottom(MARGIN);
        bottom.set_margin_start(MARGIN);
        bottom.set_margin_end(MARGIN);
        bottom.append(&Separator::new(Orientation::Horizontal));
        bottom.append(&buttons);
        let root = Box::new(Orientation::Vertical, 0);
        root.append(&page);
        root.append(&bottom);

        let page = Rc::new(Self {
            root,
            title,
            intro,
            hidden_label,
            hidden,
            tree_scroll,
            tree: RefCell::new(None),
            patterns_section,
            patterns_heading,
            patterns_detail,
            patterns,
            pattern_entry,
            pattern_add,
            pattern_problem,
            counting,
            totals,
            warning,
            warning_row,
            names_row,
            names_section,
            names_title,
            names_detail,
            names_list,
            done,
            cancel,
            shared: Rc::new(Shared {
                host,
                updating: Cell::new(false),
                rows: RefCell::new(HashMap::new()),
            }),
            drawn: RefCell::new(None),
        });
        page.connect_signals();
        page
    }

    fn connect_signals(self: &Rc<Self>) {
        let shared = Rc::downgrade(&self.shared);
        self.hidden.connect_active_notify(move |switch| {
            if let Some(shared) = shared.upgrade() {
                shared
                    .host
                    .send(ChooseEvent::ShowHidden(switch.is_active()));
            }
        });
        let shared = Rc::downgrade(&self.shared);
        self.pattern_entry.connect_changed(move |entry| {
            if let Some(shared) = shared.upgrade() {
                shared
                    .host
                    .send(ChooseEvent::Pattern(entry.text().to_string()));
            }
        });
        let shared = Rc::downgrade(&self.shared);
        let add = move || {
            if let Some(shared) = shared.upgrade() {
                shared.host.send(ChooseEvent::AddPattern);
            }
        };
        let add = Rc::new(add);
        let on_click = add.clone();
        self.pattern_add.connect_clicked(move |_| on_click());
        self.pattern_entry.connect_activate(move |_| add());
    }

    /// Shows `view`. The tree is built when the screen opens, and again when hidden files are
    /// shown or the language changes.
    pub fn draw(&self, view: &ChooseView) {
        let drawn = Drawn {
            home: view.home.clone(),
            show_hidden: view.show_hidden,
            revision: view.revision,
            patterns: view.patterns.clone(),
            remove: view.remove,
        };
        let was = self.drawn.replace(Some(drawn.clone()));
        if was.is_none() {
            self.patterns_section.set_expanded(false);
            self.names_section.set_expanded(false);
        }
        self.title.set_label(&view.heading);
        self.intro.set_label(view.intro);
        self.hidden_label.set_label(view.show_hidden_label);
        self.hidden.set_active(view.show_hidden);
        self.patterns_heading.set_label(view.patterns_heading);
        self.patterns_detail.set_label(view.patterns_detail);
        self.pattern_add.set_label(view.add);
        if self.pattern_entry.text() != view.pattern.as_str() {
            self.pattern_entry.set_text(&view.pattern);
        }
        self.pattern_problem
            .set_label(view.pattern_problem.unwrap_or_default());
        self.pattern_problem
            .set_visible(view.pattern_problem.is_some());
        self.done.set_label(view.done);
        self.done.set_tooltip_text(Some(view.done_tooltip));
        self.cancel.set_label(view.cancel);
        self.cancel.set_tooltip_text(Some(view.cancel_tooltip));
        self.counting.set_visible(view.counting);
        self.totals.set_label(&view.totals);
        self.warning
            .set_label(view.too_big.as_deref().unwrap_or_default());
        self.warning_row.set_visible(view.too_big.is_some());
        self.names_row.set_visible(view.names.is_some());
        if let Some(names) = &view.names {
            self.names_title.set_label(&names.title);
            self.names_detail.set_label(&names.detail);
            self.names_list.show(names);
        }

        let was = was.as_ref();
        if was.is_none_or(|was| was.home != drawn.home || was.show_hidden != drawn.show_hidden) {
            self.build_tree(&view.home);
        } else if was.is_some_and(|was| was.revision != drawn.revision) {
            self.shared.refresh();
        }
        if was.is_none_or(|was| was.patterns != drawn.patterns || was.remove != drawn.remove) {
            self.show_patterns(&view.patterns, view.remove);
        }
    }

    /// Lets the tree go, when the screen is left.
    pub fn close(&self) {
        self.drawn.replace(None);
        self.tree_scroll.set_child(None::<&gtk4::Widget>);
        *self.tree.borrow_mut() = None;
        self.shared.rows.borrow_mut().clear();
    }

    /// Builds the tree again from the home folder. The folders that were open stay open, so that
    /// changing the language or showing hidden files doesn't close them; a new tree has the
    /// home folder open.
    fn build_tree(&self, home: &Entry) {
        let open = self.open_folders();
        let root = gio::ListStore::new::<glib::BoxedAnyObject>();
        root.append(&glib::BoxedAnyObject::new(home.clone()));
        let shared = Rc::downgrade(&self.shared);
        let tree = TreeListModel::new(root, false, false, move |item| {
            let shared = shared.upgrade()?;
            let entry = item
                .downcast_ref::<glib::BoxedAnyObject>()?
                .borrow::<Entry>()
                .clone();
            if entry.kind != FileKind::Dir {
                return None;
            }
            let store = gio::ListStore::new::<glib::BoxedAnyObject>();
            for child in shared.host.children(&entry) {
                store.append(&glib::BoxedAnyObject::new(child));
            }
            Some(store.upcast())
        });
        let factory = SignalListItemFactory::new();
        let shared = self.shared.clone();
        factory.connect_setup(move |_, item| {
            let Some(item) = item.downcast_ref::<ListItem>() else {
                return;
            };
            let check = CheckButton::new();
            let icon = Image::new();
            icon.set_pixel_size(20);
            let name = Label::builder().xalign(0.0).build();
            let note = Label::builder().xalign(0.0).hexpand(true).build();
            note.add_css_class("dim-label");
            let content = Box::new(Orientation::Horizontal, 8);
            content.append(&check);
            content.append(&icon);
            content.append(&name);
            content.append(&note);
            let expander = TreeExpander::new();
            expander.set_child(Some(&content));
            item.set_child(Some(&expander));
            let row = Rc::new(RowWidgets {
                check: check.clone(),
                name,
                note,
                icon,
                entry: RefCell::new(None),
            });
            shared.rows.borrow_mut().insert(item.clone(), row.clone());
            let weak = Rc::downgrade(&shared);
            let row_for_toggle = row.clone();
            check.connect_toggled(move |_| {
                let Some(shared) = weak.upgrade() else { return };
                if shared.updating.get() {
                    return;
                }
                let entry = row_for_toggle.entry.borrow().clone();
                match entry {
                    Some(entry) => shared.host.send(ChooseEvent::Toggle(entry)),
                    // A click on a row that shows nothing yet changes nothing.
                    None => shared.refresh(),
                }
            });
        });
        let shared = self.shared.clone();
        factory.connect_teardown(move |_, item| {
            if let Some(item) = item.downcast_ref::<ListItem>() {
                shared.rows.borrow_mut().remove(item);
            }
        });
        let shared = self.shared.clone();
        factory.connect_bind(move |_, item| {
            let Some(item) = item.downcast_ref::<ListItem>() else {
                return;
            };
            let Some(list_row) = item.item().and_downcast::<TreeListRow>() else {
                return;
            };
            let Some(expander) = item.child().and_downcast::<TreeExpander>() else {
                return;
            };
            expander.set_list_row(Some(&list_row));
            let Some(object) = list_row.item().and_downcast::<glib::BoxedAnyObject>() else {
                return;
            };
            let entry = object.borrow::<Entry>().clone();
            let Some(row) = shared.rows.borrow().get(item).cloned() else {
                return;
            };
            shared.show_row(&row, &entry);
            *row.entry.borrow_mut() = Some(entry);
        });
        let view = ListView::new(Some(NoSelection::new(Some(tree.clone()))), Some(factory));
        self.tree_scroll.set_child(Some(&view));
        match open {
            None => {
                if let Some(home) = tree.item(0).and_downcast::<TreeListRow>() {
                    home.set_expanded(true);
                }
            }
            // Opening a folder adds its rows right after it, so one pass down the list reaches
            // folders inside open ones too.
            Some(open) => {
                let mut index = 0;
                while index < tree.n_items() {
                    if let Some(row) = tree.item(index).and_downcast::<TreeListRow>()
                        && row_path(&row).is_some_and(|path| open.contains(&path))
                    {
                        row.set_expanded(true);
                    }
                    index += 1;
                }
            }
        }
        *self.tree.borrow_mut() = Some(tree);
    }

    /// The folders open in the tree as shown, or `None` if there is no tree yet.
    fn open_folders(&self) -> Option<HashSet<PathBuf>> {
        let tree = self.tree.borrow();
        let tree = tree.as_ref()?;
        Some(
            (0..tree.n_items())
                .filter_map(|index| tree.item(index).and_downcast::<TreeListRow>())
                .filter(TreeListRow::is_expanded)
                .filter_map(|row| row_path(&row))
                .collect(),
        )
    }

    /// Lists the name patterns, each with "Remove".
    fn show_patterns(&self, patterns: &[String], remove: &str) {
        while let Some(child) = self.patterns.first_child() {
            self.patterns.remove(&child);
        }
        for pattern in patterns {
            let text = label(None);
            text.set_label(pattern);
            text.set_hexpand(true);
            let button = Button::with_label(remove);
            let shared = Rc::downgrade(&self.shared);
            let pattern = pattern.clone();
            button.connect_clicked(move |_| {
                if let Some(shared) = shared.upgrade() {
                    shared
                        .host
                        .send(ChooseEvent::RemovePattern(pattern.clone()));
                }
            });
            let row = Box::new(Orientation::Horizontal, SPACING);
            row.set_margin_start(SPACING);
            row.append(&text);
            row.append(&button);
            self.patterns.append(&row);
        }
    }
}

/// Closes `other` whenever `section` is opened.
fn close_when_opened(section: &Expander, other: &Expander) {
    let other = other.downgrade();
    section.connect_expanded_notify(move |section| {
        if section.is_expanded()
            && let Some(other) = other.upgrade()
        {
            other.set_expanded(false);
        }
    });
}

/// The path, relative to the home folder, of the entry in `row`.
fn row_path(row: &TreeListRow) -> Option<PathBuf> {
    let object = row.item().and_downcast::<glib::BoxedAnyObject>()?;
    Some(object.borrow::<Entry>().relative.clone())
}
