//! The Restore window: the user's backup on a stick as a tree with tick boxes, a side pane with
//! the selected file's versions, where the files go, and "Restore". It isn't modal, there is at
//! most one per stick, and it closes when its stick goes. See "Restore files" in
//! Requirements.md and issue 161. What it shows, and the restoring itself, are the core's
//! ([`babawus_core::app::RestoreView`]); this module puts it on the screen and passes on what
//! the user does.
//!
//! Folders are read when they are opened, on the main thread: one folder is quick to list.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use babawus_core::app::{Question, RestoreIntent, RestoreRow, RestoreView, VersionView};
use babawus_core::fs::FileKind;
use babawus_core::restore::Item;
use gtk4::prelude::*;
use gtk4::{
    AlertDialog, Align, Box, Button, CheckButton, FileDialog, Image, Label, ListBox, ListItem,
    ListView, Orientation, Paned, PolicyType, ProgressBar, ScrolledWindow, SelectionMode,
    Separator, SignalListItemFactory, SingleSelection, Spinner, TreeExpander, TreeListModel,
    TreeListRow, gio, glib,
};

const WIDTH: i32 = 1000;
const HEIGHT: i32 = 640;
const MARGIN: i32 = 24;
const SPACING: i32 = 12;
/// Where the divider between the tree and the versions starts.
const TREE_WIDTH: i32 = 600;

/// What the window asks of the main window: the tree's rows, as GTK shows them, and where
/// what the user does goes.
pub trait RestoreHost {
    /// What is in the folder `item` of the backup.
    fn children(&self, item: &Item) -> Vec<Item>;
    /// How the row for `item` looks, while the window is open.
    fn row(&self, item: &Item) -> Option<RestoreRow>;
    fn send(&self, intent: RestoreIntent);
}

/// The widgets of one row of the tree. GTK reuses them for whichever row is in view.
struct RowWidgets {
    check: CheckButton,
    name: Label,
    note: Label,
    icon: Image,
    item: RefCell<Option<Item>>,
}

/// What the window's parts need, shared with GTK's callbacks.
struct Shared {
    host: Rc<dyn RestoreHost>,
    /// Set while the window is drawn, so that the signals that causes are ignored.
    updating: Cell<bool>,
    rows: RefCell<HashMap<ListItem, Rc<RowWidgets>>>,
}

impl Shared {
    fn show_row(&self, row: &RowWidgets, item: &Item) {
        let Some(shown) = self.host.row(item) else {
            return;
        };
        let was = self.updating.replace(true);
        row.check.set_active(shown.ticked && !shown.partly);
        row.check.set_inconsistent(shown.partly);
        row.check.set_sensitive(shown.can_toggle);
        self.updating.set(was);
        let name = glib::markup_escape_text(&item.name);
        if shown.crossed {
            row.name.set_markup(&format!("<s>{name}</s>"));
        } else {
            row.name.set_markup(&name);
        }
        row.note
            .set_label(shown.note.as_deref().unwrap_or_default());
        row.note.set_visible(shown.note.is_some());
        let is_dir = item.kind == FileKind::Dir;
        row.icon
            .set_icon_name(Some(if is_dir { "folder" } else { "text-x-generic" }));
    }

    fn refresh(&self) {
        let rows: Vec<Rc<RowWidgets>> = self.rows.borrow().values().cloned().collect();
        for row in rows {
            let item = row.item.borrow().clone();
            if let Some(item) = item {
                self.show_row(&row, &item);
            }
        }
    }

    /// Passes on what the user did, unless drawing caused it.
    fn send(&self, intent: RestoreIntent) {
        if !self.updating.get() {
            self.host.send(intent);
        }
    }
}

/// What the tree was built for, and the rows shown for, to tell what to show again.
#[derive(Clone, PartialEq)]
struct Drawn {
    home: Item,
    tree_revision: u64,
    revision: u64,
}

/// The versions as shown, to build them again only when they change.
type ShownVersions = (Vec<VersionView>, bool, &'static str);

pub struct RestoreWindow {
    pub window: gtk4::Window,
    heading: Label,
    intro: Label,
    tree_scroll: ScrolledWindow,
    tree: RefCell<Option<TreeListModel>>,
    versions_heading: Label,
    versions_hint: Label,
    versions: ListBox,
    counting: Spinner,
    totals: Label,
    /// Never shown: the versions are grouped with it, so that a file with only one version gets
    /// a round radio button too, not a square checkbox (T-102).
    version_group: CheckButton,
    where_heading: Label,
    back_in_place: CheckButton,
    into_folder: CheckButton,
    folder: Label,
    /// Says whether the folder is Babawus's suggestion or one the user chose (issue 168).
    folder_note: Label,
    choose: Button,
    progress_row: Box,
    progress_text: Label,
    progress: ProgressBar,
    cancel: Button,
    result: Label,
    details: Label,
    open_folder: Button,
    restore: Button,
    close_button: Button,
    shared: Rc<Shared>,
    drawn: RefCell<Option<Drawn>>,
    shown_versions: RefCell<Option<ShownVersions>>,
    /// The title and starting folder of the folder dialog.
    choose_dialog: RefCell<(String, PathBuf)>,
    shown_question: Rc<RefCell<Option<(u64, gio::Cancellable)>>>,
    /// Set once the app has let the window go, so that closing it isn't asked about.
    closing: Cell<bool>,
}

fn label(class: Option<&str>) -> Label {
    let label = Label::builder().xalign(0.0).wrap(true).build();
    if let Some(class) = class {
        label.add_css_class(class);
    }
    label
}

impl RestoreWindow {
    /// Opens a Restore window, which shows what `host` gives it.
    pub fn open(app: &gtk4::Application, host: Rc<dyn RestoreHost>) -> Rc<Self> {
        let heading = label(Some("babawus-title"));
        let intro = label(None);
        let tree_scroll = ScrolledWindow::builder()
            .hscrollbar_policy(PolicyType::Automatic)
            .vexpand(true)
            .hexpand(true)
            .build();
        tree_scroll.add_css_class("frame");
        let versions_heading = label(Some("babawus-next-step"));
        let versions_hint = label(Some("dim-label"));
        let versions = ListBox::builder()
            .selection_mode(SelectionMode::None)
            .build();
        let versions_scroll = ScrolledWindow::builder()
            .hscrollbar_policy(PolicyType::Never)
            .vexpand(true)
            .child(&versions)
            .build();
        let side = Box::new(Orientation::Vertical, SPACING);
        side.set_margin_start(SPACING);
        side.append(&versions_heading);
        side.append(&versions_hint);
        side.append(&versions_scroll);
        let paned = Paned::builder()
            .orientation(Orientation::Horizontal)
            .start_child(&tree_scroll)
            .end_child(&side)
            .position(TREE_WIDTH)
            .shrink_start_child(false)
            .shrink_end_child(false)
            .vexpand(true)
            .build();

        let counting = Spinner::builder().spinning(true).build();
        let totals = label(Some("babawus-next-step"));
        let totals_row = Box::new(Orientation::Horizontal, 8);
        totals_row.append(&counting);
        totals_row.append(&totals);

        let where_heading = label(Some("babawus-next-step"));
        let back_in_place = CheckButton::new();
        let into_folder = CheckButton::new();
        into_folder.set_group(Some(&back_in_place));
        back_in_place.set_active(true);
        let folder = Label::builder()
            .xalign(0.0)
            .ellipsize(gtk4::pango::EllipsizeMode::Middle)
            .hexpand(true)
            .build();
        let choose = Button::new();
        let folder_row = Box::new(Orientation::Horizontal, 8);
        folder_row.append(&into_folder);
        folder_row.append(&folder);
        folder_row.append(&choose);
        let folder_note = label(Some("dim-label"));
        // In line with the radio button's label.
        folder_note.set_margin_start(20);

        let progress_text = Label::builder().xalign(0.0).build();
        let progress = ProgressBar::builder()
            .hexpand(true)
            .valign(Align::Center)
            .build();
        let cancel = Button::new();
        let progress_row = Box::new(Orientation::Horizontal, SPACING);
        progress_row.append(&progress_text);
        progress_row.append(&progress);
        progress_row.append(&cancel);
        progress_row.set_visible(false);
        let result = label(Some("babawus-next-step"));
        result.set_visible(false);
        let details = label(None);
        details.set_selectable(true);
        details.set_visible(false);
        let details_scroll = ScrolledWindow::builder()
            .hscrollbar_policy(PolicyType::Never)
            .propagate_natural_height(true)
            .max_content_height(120)
            .child(&details)
            .build();

        let open_folder = Button::new();
        open_folder.set_visible(false);
        let restore = Button::new();
        restore.add_css_class("suggested-action");
        let buttons = Box::new(Orientation::Horizontal, 8);
        let close_button = Button::new();
        buttons.append(&restore);
        buttons.append(&close_button);
        buttons.append(&open_folder);

        let page = Box::new(Orientation::Vertical, SPACING);
        page.set_margin_top(MARGIN);
        page.set_margin_bottom(MARGIN);
        page.set_margin_start(MARGIN);
        page.set_margin_end(MARGIN);
        page.append(&heading);
        page.append(&intro);
        page.append(&paned);
        page.append(&totals_row);
        page.append(&Separator::new(Orientation::Horizontal));
        page.append(&where_heading);
        page.append(&back_in_place);
        page.append(&folder_row);
        page.append(&folder_note);
        page.append(&progress_row);
        page.append(&result);
        page.append(&details_scroll);
        page.append(&buttons);

        let window = gtk4::Window::builder()
            .application(app)
            .default_width(WIDTH)
            .default_height(HEIGHT)
            .child(&page)
            .build();
        let restore_window = Rc::new(Self {
            window,
            heading,
            intro,
            tree_scroll,
            tree: RefCell::new(None),
            versions_heading,
            versions_hint,
            versions,
            counting,
            totals,
            version_group: CheckButton::new(),
            where_heading,
            back_in_place,
            into_folder,
            folder,
            folder_note,
            choose,
            progress_row,
            progress_text,
            progress,
            cancel,
            result,
            details,
            open_folder,
            restore,
            close_button,
            shared: Rc::new(Shared {
                host,
                updating: Cell::new(false),
                rows: RefCell::new(HashMap::new()),
            }),
            drawn: RefCell::new(None),
            shown_versions: RefCell::new(None),
            choose_dialog: RefCell::new((String::new(), PathBuf::new())),
            shown_question: Rc::default(),
            closing: Cell::new(false),
        });
        restore_window.connect_signals();
        restore_window.window.present();
        restore_window
    }

    fn connect_signals(self: &Rc<Self>) {
        let send_on = |button: &Button, intent: RestoreIntent| {
            let shared = Rc::downgrade(&self.shared);
            button.connect_clicked(move |_| {
                if let Some(shared) = shared.upgrade() {
                    shared.send(intent.clone());
                }
            });
        };
        send_on(&self.restore, RestoreIntent::Restore);
        send_on(&self.cancel, RestoreIntent::Stop);
        send_on(&self.open_folder, RestoreIntent::OpenFolder);
        for (button, intent) in [
            (&self.back_in_place, RestoreIntent::BackInPlace),
            (&self.into_folder, RestoreIntent::IntoFolder),
        ] {
            let shared = Rc::downgrade(&self.shared);
            button.connect_toggled(move |button| {
                if button.is_active()
                    && let Some(shared) = shared.upgrade()
                {
                    shared.send(intent.clone());
                }
            });
        }
        let weak = Rc::downgrade(self);
        self.choose.connect_clicked(move |_| {
            if let Some(window) = weak.upgrade() {
                window.choose_folder();
            }
        });
        // The same as the window's own close button, for those who don't think of that one.
        let weak = Rc::downgrade(self);
        self.close_button.connect_clicked(move |_| {
            if let Some(window) = weak.upgrade() {
                window.window.close();
            }
        });
        // Closing asks the app, which may ask the user first.
        let weak = Rc::downgrade(self);
        self.window.connect_close_request(move |_| {
            let Some(window) = weak.upgrade() else {
                return glib::Propagation::Proceed;
            };
            if window.closing.get() {
                return glib::Propagation::Proceed;
            }
            window.shared.send(RestoreIntent::Close);
            // GTK ignores `close()` while it asks whether to close, so a window the app let go
            // just now closes here.
            if window.closing.get() {
                glib::Propagation::Proceed
            } else {
                glib::Propagation::Stop
            }
        });
    }

    /// Closes the window, which the app has let go.
    pub fn close(&self) {
        self.closing.set(true);
        if let Some((_, closing)) = self.shown_question.take() {
            closing.cancel();
        }
        self.window.close();
    }

    /// Lets the user pick or make another folder, in the system's folder dialog.
    fn choose_folder(&self) {
        let (title, home) = self.choose_dialog.borrow().clone();
        let dialog = FileDialog::builder()
            .title(title)
            .modal(true)
            .initial_folder(&gio::File::for_path(&home))
            .build();
        let shared = Rc::downgrade(&self.shared);
        dialog.select_folder(
            Some(&self.window),
            None::<&gio::Cancellable>,
            move |chosen| {
                if let Some(shared) = shared.upgrade()
                    && let Some(path) = chosen.ok().and_then(|file| file.path())
                {
                    shared.send(RestoreIntent::FolderChosen(path));
                }
            },
        );
    }

    /// Shows `view`.
    pub fn draw(self: &Rc<Self>, view: &RestoreView) {
        self.shared.updating.set(true);
        self.window.set_title(Some(&view.title));
        self.heading.set_label(&view.heading);
        self.intro.set_label(view.intro);
        self.where_heading.set_label(view.where_heading);
        self.back_in_place.set_label(Some(view.back_in_place));
        self.back_in_place
            .set_tooltip_text(Some(view.back_in_place_tooltip));
        self.into_folder.set_label(Some(view.into_folder));
        self.into_folder
            .set_tooltip_text(Some(view.into_folder_tooltip));
        if view.into_folder_chosen {
            self.into_folder.set_active(true);
        } else {
            self.back_in_place.set_active(true);
        }
        self.folder.set_label(&view.folder);
        self.folder.set_tooltip_text(Some(&view.folder));
        self.folder_note.set_label(view.folder_note);
        self.choose.set_label(view.choose);
        self.choose.set_tooltip_text(Some(view.choose_tooltip));
        *self.choose_dialog.borrow_mut() = (view.choose_title.to_owned(), view.home_folder.clone());
        self.cancel.set_label(view.cancel);
        self.cancel.set_tooltip_text(Some(view.cancel_tooltip));
        self.restore.set_label(view.restore);
        self.restore.set_sensitive(view.restore_enabled);
        self.restore.set_tooltip_text(Some(view.restore_tooltip));
        self.close_button.set_label(view.close);
        self.close_button.set_tooltip_text(Some(view.close_tooltip));

        self.counting.set_visible(view.counting);
        self.totals.set_label(&view.totals);

        let busy = view.busy;
        self.tree_scroll.set_sensitive(!busy);
        self.back_in_place.set_sensitive(!busy);
        self.into_folder.set_sensitive(!busy);
        self.choose.set_sensitive(!busy);
        self.folder_note.set_sensitive(!busy);
        self.progress_row.set_visible(view.progress.is_some());
        if let Some((text, fraction)) = &view.progress {
            self.progress_text.set_label(text);
            self.progress.set_fraction(*fraction);
        }
        self.result
            .set_label(view.result.as_deref().unwrap_or_default());
        self.result.set_visible(view.result.is_some());
        self.details
            .set_label(view.details.as_deref().unwrap_or_default());
        self.details.set_visible(view.details.is_some());
        if let Some((text, tooltip)) = view.open_folder {
            self.open_folder.set_label(text);
            self.open_folder.set_tooltip_text(Some(tooltip));
        }
        self.open_folder.set_visible(view.open_folder.is_some());

        let drawn = Drawn {
            home: view.home.clone(),
            tree_revision: view.tree_revision,
            revision: view.revision,
        };
        let was = self.drawn.replace(Some(drawn.clone()));
        match was {
            Some(was) if was.home == drawn.home && was.tree_revision == drawn.tree_revision => {
                if was.revision != drawn.revision {
                    self.shared.refresh();
                }
            }
            _ => self.build_tree(&view.home),
        }
        self.draw_versions(view);
        self.shared.updating.set(false);
        self.draw_question(view.question.as_ref());
    }

    /// Builds the tree again from the top of the backup, with the home folder open.
    fn build_tree(&self, home: &Item) {
        let root = gio::ListStore::new::<glib::BoxedAnyObject>();
        root.append(&glib::BoxedAnyObject::new(home.clone()));
        let shared = Rc::downgrade(&self.shared);
        let tree = TreeListModel::new(root, false, false, move |object| {
            let shared = shared.upgrade()?;
            let item = object
                .downcast_ref::<glib::BoxedAnyObject>()?
                .borrow::<Item>()
                .clone();
            if item.kind != FileKind::Dir {
                return None;
            }
            let store = gio::ListStore::new::<glib::BoxedAnyObject>();
            for child in shared.host.children(&item) {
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
                item: RefCell::new(None),
            });
            shared.rows.borrow_mut().insert(item.clone(), row.clone());
            let weak = Rc::downgrade(&shared);
            let row_for_toggle = row.clone();
            check.connect_toggled(move |_| {
                let Some(shared) = weak.upgrade() else { return };
                if shared.updating.get() {
                    return;
                }
                let item = row_for_toggle.item.borrow().clone();
                match item {
                    Some(item) => shared.host.send(RestoreIntent::Toggle(item)),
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
            let entry = object.borrow::<Item>().clone();
            let Some(row) = shared.rows.borrow().get(item).cloned() else {
                return;
            };
            shared.show_row(&row, &entry);
            *row.item.borrow_mut() = Some(entry);
        });
        let selection = SingleSelection::builder()
            .model(&tree)
            .autoselect(false)
            .can_unselect(true)
            .build();
        let shared = Rc::downgrade(&self.shared);
        selection.connect_selected_item_notify(move |selection| {
            let Some(shared) = shared.upgrade() else {
                return;
            };
            let item = selection
                .selected_item()
                .and_downcast::<TreeListRow>()
                .and_then(|row| row.item().and_downcast::<glib::BoxedAnyObject>())
                .map(|object| object.borrow::<Item>().clone());
            shared.send(RestoreIntent::Select(item));
        });
        // Nothing is selected at first, so the side pane asks for a file.
        selection.set_selected(gtk4::INVALID_LIST_POSITION);
        let open = self.open_folders();
        let view = ListView::new(Some(selection), Some(factory));
        self.tree_scroll.set_child(Some(&view));
        // Folders that were open stay open, after a restore or a change of language. Opening a
        // folder adds its rows right after it, so one pass down the list reaches folders inside
        // open ones too.
        let mut index = 0;
        while index < tree.n_items() {
            if let Some(row) = tree.item(index).and_downcast::<TreeListRow>()
                && (index == 0 || row_path(&row).is_some_and(|path| open.contains(&path)))
            {
                row.set_expanded(true);
            }
            index += 1;
        }
        *self.tree.borrow_mut() = Some(tree);
    }

    /// The folders open in the tree as shown.
    fn open_folders(&self) -> Vec<PathBuf> {
        let tree = self.tree.borrow();
        let Some(tree) = tree.as_ref() else {
            return Vec::new();
        };
        (0..tree.n_items())
            .filter_map(|index| tree.item(index).and_downcast::<TreeListRow>())
            .filter(TreeListRow::is_expanded)
            .filter_map(|row| row_path(&row))
            .collect()
    }

    /// Shows the selected file's versions in the side pane, with the one that is picked chosen.
    fn draw_versions(&self, view: &RestoreView) {
        self.versions_heading.set_label(&view.versions_heading);
        self.versions_hint
            .set_label(view.versions_hint.unwrap_or_default());
        self.versions_hint.set_visible(view.versions_hint.is_some());
        let shown = (
            view.versions.clone(),
            view.versions_enabled,
            view.version_tooltip,
        );
        if self.shown_versions.borrow().as_ref() == Some(&shown) {
            return;
        }
        while let Some(child) = self.versions.first_child() {
            self.versions.remove(&child);
        }
        for version in &view.versions {
            let button = CheckButton::with_label(&version.text);
            button.set_tooltip_text(Some(view.version_tooltip));
            button.set_sensitive(view.versions_enabled);
            button.set_group(Some(&self.version_group));
            button.set_active(version.active);
            let shared = Rc::downgrade(&self.shared);
            let copy = version.copy.clone();
            button.connect_toggled(move |button| {
                let Some(shared) = shared.upgrade() else {
                    return;
                };
                if !button.is_active() || shared.updating.get() {
                    return;
                }
                let intent = RestoreIntent::Pick(copy.clone());
                // The versions are shown again after this signal, not inside it.
                let shared = Rc::downgrade(&shared);
                glib::idle_add_local_once(move || {
                    if let Some(shared) = shared.upgrade() {
                        shared.send(intent);
                    }
                });
            });
            self.versions.append(&button);
        }
        *self.shown_versions.borrow_mut() = Some(shown);
    }

    /// Shows the window's question, unless it is showing already, and closes one it no longer
    /// asks. The answer goes back to the app.
    fn draw_question(&self, question: Option<&Question>) {
        let shown = self
            .shown_question
            .borrow()
            .as_ref()
            .map(|(serial, _)| *serial);
        if shown == question.map(|question| question.serial) {
            return;
        }
        if let Some((_, closing)) = self.shown_question.take() {
            closing.cancel();
        }
        let Some(question) = question else { return };
        let mut dialog = AlertDialog::builder()
            .message(&question.message)
            .buttons(
                question
                    .buttons
                    .iter()
                    .map(String::as_str)
                    .collect::<Vec<_>>(),
            )
            .cancel_button(question.cancel as i32)
            .default_button(question.default as i32)
            .modal(true);
        if let Some(detail) = &question.detail {
            dialog = dialog.detail(detail);
        }
        let closing = gio::Cancellable::new();
        let serial = question.serial;
        let shared = Rc::downgrade(&self.shared);
        let shown_question = Rc::clone(&self.shown_question);
        dialog
            .build()
            .choose(Some(&self.window), Some(&closing), move |answer| {
                let Some(shared) = shared.upgrade() else {
                    return;
                };
                // A question that was closed because the app no longer asks it isn't answered.
                let current = shown_question.borrow().as_ref().map(|(each, _)| *each);
                if current != Some(serial) {
                    return;
                }
                shown_question.borrow_mut().take();
                let answer = answer.ok().and_then(|button| usize::try_from(button).ok());
                shared.send(RestoreIntent::Answer(answer));
            });
        *self.shown_question.borrow_mut() = Some((serial, closing));
    }
}

/// The path, relative to the home folder, of the item in `row`.
fn row_path(row: &TreeListRow) -> Option<PathBuf> {
    let object = row.item().and_downcast::<glib::BoxedAnyObject>()?;
    Some(object.borrow::<Item>().relative.clone())
}
