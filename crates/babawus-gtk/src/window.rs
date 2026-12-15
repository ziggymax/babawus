//! The main window. It draws the view of [`babawus_core::app::App`], and sends the user's
//! intents to it: the start screen with the media list on the left and the selected stick's
//! details on the right, and the backup, history, format and setup screens. See "The
//! G-interface: a presentation model" in `design_and_architecture/design_architecture.md`.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use babawus_core::app::{
    App, BackupView, ChooseEvent, DetailsView, Effect, FormatView, InfoView, Intent, LogIntent,
    MenuView, Question, RestoreIntent, RestoreRow, Screen, SetupView, StartView,
};
use babawus_core::choose_screen::{Entry, Row};
use babawus_core::debug::Debug;
use babawus_core::fs::FileSystem;
use babawus_core::language::{Language, Languages};
use babawus_core::ports::Ports;
use babawus_core::restore::Item;
use babawus_core::settings::Settings;
use babawus_core::start_screen::{self, Action};
use babawus_core::text::{self, Text};
use babawus_core::versions::Format;
use gtk4::prelude::*;
use gtk4::{
    AboutDialog, AlertDialog, Align, Application, ApplicationWindow, Box, Button, HeaderBar, Image,
    Label, ListBox, ListBoxRow, MenuButton, Orientation, Overlay, PolicyType, ScrolledWindow,
    SelectionMode, Separator, Spinner, Stack, gio, glib,
};

use crate::backup_page::BackupPage;
use crate::choose_page::{ChooseHost, ChoosePage};
use crate::format_page::FormatPage;
use crate::help_window::HelpWindow;
use crate::icons;
use crate::info_page::InfoPage;
use crate::log_window::LogWindow;
use crate::restore_window::{RestoreHost, RestoreWindow};
use crate::setup_page::{Instead, SetupPage};

const MARGIN: i32 = 24;
const SPACING: i32 = 12;
/// Narrow enough that the user's four buttons fit on one line at 1024 × 768, in German too
/// (issue 125).
const LIST_WIDTH: i32 = 240;
/// How often the app is asked for news: the sticks, and the work it runs. The backup screen is
/// then updated at most about 10 times a second. See "Responsiveness" in Requirements.md.
const POLL: Duration = Duration::from_millis(50);
const LOGO_SIZE: i32 = 80;
/// Leaves room for the logo in the upper right corner of the details.
const LOGO_ROOM: i32 = LOGO_SIZE + MARGIN;
/// The size of a stick in the media list (issue 120).
const STICK_SIZE: i32 = 48;
/// The size of the marks in the explanation, close to the height of its text.
const MARK_SIZE: i32 = 18;
/// The size of each row's Eject button, whose picture has a circle of its own.
const EJECT_SIZE: i32 = 36;

const CSS: &str = "
.babawus-row-label { font-weight: bold; }
.babawus-stick-row {
    border: 1px solid alpha(currentColor, 0.5);
    border-radius: 8px;
    margin: 3px 6px;
}
/* The picture draws the button's circle itself. */
.babawus-eject {
    background: none;
    border: none;
    box-shadow: none;
    min-width: 0;
    min-height: 0;
    padding: 0;
}
.babawus-eject:hover { opacity: 0.85; }
.babawus-eject:active { opacity: 0.7; }
.babawus-eject:disabled { opacity: 0.4; }
/* Green on the selected row too, whose colours would otherwise win (issue 134). */
.babawus-start-backup {
    font-size: 18pt;
    padding: 4px 12px;
    border: 2px solid white;
    background: #6db442;
    color: white;
}
.babawus-start-backup:hover { background: #5fa138; }
.babawus-start-backup:active { background: #538f30; }
.babawus-start-backup:disabled { background: #a8c99a; color: #f2f2f2; }
.babawus-title { font-size: 20pt; font-weight: bold; }
.babawus-status { font-size: 13pt; }
.babawus-last-backup { font-size: 13pt; }
.babawus-plug-in { font-size: 16pt; }
.babawus-verdict { font-size: 18pt; font-weight: bold; }
.babawus-next-step { font-weight: bold; }
/* The stick that the format view will erase (issue 183). */
.babawus-format-target {
    border: 1px solid alpha(currentColor, 0.5);
    border-radius: 8px;
    background-color: alpha(currentColor, 0.08);
    padding: 8px;
}
.babawus-advanced {
    background-color: #f0a020;
    color: #3a2400;
    border-radius: 6px;
    padding: 1px 8px;
    font-weight: bold;
}
";

/// One row of the media list: the stick, its label and its Eject button, and below them
/// "Start backup" while it is the selected Babawus stick (issue 134).
struct RowWidgets {
    row: ListBoxRow,
    stick: Image,
    label: Label,
    spinner: Spinner,
    eject: Button,
    start_backup: Button,
}

/// The parts of the details that change.
struct DetailsWidgets {
    pages: Stack,
    plug_in: Label,
    /// What to do, below the empty page's heading, such as "Pull it out and plug it back in.".
    empty_advice: Label,
    /// A notice on the empty page, such as "You can pull out BACKUP-A now.".
    empty_notice: Label,
    title: Label,
    mark: Image,
    spinner: Spinner,
    status: Label,
    about: Label,
    last_backup: Label,
    skipped: Image,
    explanation: Label,
    buttons: HashMap<Action, Button>,
    /// The line between the texts and the buttons, hidden when there are no buttons.
    buttons_line: Separator,
    /// A notice in the explanation, such as "Ejecting BACKUP-A…".
    notice: Label,
    logo: Image,
}

struct Window {
    window: ApplicationWindow,
    app: RefCell<App>,
    /// The start screen, the backup screen, and the others.
    screens: Stack,
    backup_page: BackupPage,
    info_page: InfoPage,
    format_page: FormatPage,
    setup_page: SetupPage,
    choose_page: Rc<ChoosePage>,
    title: Label,
    advanced_marker: Label,
    menu: MenuButton,
    list: ListBox,
    rows: RefCell<Vec<RowWidgets>>,
    details: DetailsWidgets,

    /// Set while the view is drawn, so that the signals its changes cause are ignored.
    drawing: Cell<bool>,
    /// The name of the screen shown, so that a newly shown screen starts at the top.
    shown_screen: Cell<&'static str>,
    /// The language the texts were last set in.
    shown_language: Cell<Option<Language>>,
    /// The menu as last built.
    shown_menu: RefCell<Option<MenuView>>,
    /// The question shown, by its serial, and what closes it.
    shown_question: RefCell<Option<(u64, gio::Cancellable)>>,
    /// The app asked to close the window, so it closes without asking.
    closing: Cell<bool>,

    /// The open log windows, by the name of their medium: at most one per stick (issue 135).
    log_windows: RefCell<HashMap<String, Rc<LogWindow>>>,
    /// The Help window, while it is open.
    help_window: RefCell<Option<Rc<HelpWindow>>>,
    /// The open Restore windows, by the name of their medium: at most one per stick (issue
    /// 161).
    restore_windows: RefCell<HashMap<String, Rc<RestoreWindow>>>,
}

/// Opens the main window.
pub fn show(app: &Application, ports: Arc<Ports>) {
    add_css();
    let language = current_language(&*ports.files, &ports.locations.settings_file());
    let username = glib::user_name().to_string_lossy().into_owned();
    let debug = DEBUG.get().cloned().unwrap_or_default();
    let model = App::new(ports, languages(), language, &username, debug);

    let title = Label::new(None);
    title.add_css_class("title");
    let advanced_marker = Label::builder()
        .visible(false)
        .valign(Align::Center)
        .build();
    advanced_marker.add_css_class("babawus-advanced");
    let title_box = Box::new(Orientation::Horizontal, SPACING);
    title_box.append(&title);
    title_box.append(&advanced_marker);
    let menu = MenuButton::builder()
        .icon_name("open-menu-symbolic")
        .build();
    let header = HeaderBar::new();
    header.set_title_widget(Some(&title_box));
    header.pack_end(&menu);

    let list = ListBox::builder()
        .selection_mode(SelectionMode::Single)
        .build();
    list.add_css_class("navigation-sidebar");
    let list_scroll = ScrolledWindow::builder()
        .hscrollbar_policy(PolicyType::Never)
        .width_request(LIST_WIDTH)
        .child(&list)
        .build();

    let (details, details_view) = details_widgets();
    let content = Box::new(Orientation::Horizontal, 0);
    content.append(&list_scroll);
    content.append(&Separator::new(Orientation::Vertical));
    content.append(&details_view);
    let backup_page = BackupPage::new();
    // Each screen asks only for the width and height it needs itself. Otherwise the widest and
    // tallest screens, even hidden ones, set the window's least size: long texts, as in German,
    // push its width past what a small screen has, and a hidden "Choose what to back up…",
    // which doesn't scroll as a whole, made the window grow taller after Cancel (T-049).
    let screens = Stack::builder()
        .hhomogeneous(false)
        .vhomogeneous(false)
        .build();
    screens.add_named(&content, Some("start"));
    screens.add_named(&backup_page.root, Some("backup"));
    let info_page = InfoPage::new();
    screens.add_named(&info_page.root, Some("info"));
    let format_page = FormatPage::new();
    screens.add_named(&format_page.root, Some("format"));
    // The pages pass what is done in them to the window, which only exists further down.
    let host = Host::default();
    let events = host.clone();
    let setup_page = SetupPage::new(move |event| {
        if let Some(window) = events.window() {
            window.send(Intent::Setup(event));
        }
    });
    screens.add_named(&setup_page.root, Some("setup"));
    let choose_page = ChoosePage::new(Rc::new(host.clone()));
    screens.add_named(&choose_page.root, Some("choose"));

    let window = ApplicationWindow::builder()
        .application(app)
        // Opens at 700 × 680 with its title bar, which fits a screen 800 high with a top bar or a
        // panel, and is enough for "Prepare a stick" without scrolling (issues 118, 173, 183). A
        // stick's buttons wrap onto centred lines when they don't fit on one (issue 165).
        .default_width(700)
        .default_height(680)
        .titlebar(&header)
        .child(&screens)
        .build();

    let this_window = Rc::new(Window {
        window,
        app: RefCell::new(model),
        screens,
        backup_page,
        info_page,
        format_page,
        setup_page,
        choose_page,
        title,
        advanced_marker,
        menu,
        list,
        rows: RefCell::new(Vec::new()),
        details,
        drawing: Cell::new(false),
        shown_screen: Cell::new("start"),
        shown_language: Cell::new(None),
        shown_menu: RefCell::new(None),
        shown_question: RefCell::new(None),
        closing: Cell::new(false),
        log_windows: RefCell::new(HashMap::new()),
        help_window: RefCell::new(None),
        restore_windows: RefCell::new(HashMap::new()),
    });
    *host.0.borrow_mut() = Rc::downgrade(&this_window);
    this_window.connect_signals();
    this_window.add_actions();
    this_window.update();
    let weak = Rc::downgrade(&this_window);
    glib::timeout_add_local(POLL, move || {
        let Some(window) = weak.upgrade() else {
            return glib::ControlFlow::Break;
        };
        let changed = window.app.borrow_mut().poll();
        if changed {
            window.update();
        }
        glib::ControlFlow::Continue
    });
    // The window keeps its state alive until it is destroyed. The handlers only hold weak
    // references, so this is the one strong one.
    let state = RefCell::new(Some(this_window.clone()));
    this_window.window.connect_destroy(move |_| {
        // The log windows close with Babawus, which would otherwise go on running for them.
        if let Some(window) = state.take() {
            window.close_log_windows();
        }
    });
    this_window.window.present();
}

/// The test and debug output that is on, from `--debug` (T-128).
static DEBUG: std::sync::OnceLock<Debug> = std::sync::OnceLock::new();

/// Keeps what `--debug` turned on. Called once, before any window opens.
pub fn set_debug(debug: Debug) {
    DEBUG.set(debug).expect("--debug is only read once");
}

/// The languages read at start, before any window opens.
static LANGUAGES: std::sync::OnceLock<Languages> = std::sync::OnceLock::new();

/// Keeps the languages read at start, for every window. Called once, before any window opens.
pub fn set_languages(languages: Languages) {
    LANGUAGES
        .set(languages)
        .expect("the languages are only read once");
}

/// The languages read at start.
pub fn languages() -> &'static Languages {
    LANGUAGES
        .get()
        .expect("the languages are read before any window opens")
}

/// The language to show at the start: the user's choice, otherwise the system's.
pub fn current_language(files: &dyn FileSystem, settings_path: &std::path::Path) -> Language {
    let settings = Settings::load(files, settings_path);
    let system_names = glib::language_names();
    settings.language(languages(), system_names.iter().map(|name| name.as_str()))
}

fn add_css() {
    let provider = gtk4::CssProvider::new();
    provider.load_from_string(CSS);
    if let Some(display) = gtk4::gdk::Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

impl Window {
    fn connect_signals(self: &Rc<Self>) {
        let clicked = |button: &Button, intent: Intent| {
            let weak = Rc::downgrade(self);
            button.connect_clicked(move |_| {
                if let Some(window) = weak.upgrade() {
                    window.send(intent.clone());
                }
            });
        };
        clicked(&self.backup_page.cancel, Intent::StopBackup);
        clicked(&self.backup_page.back_up_the_rest, Intent::BackUpTheRest);
        clicked(&self.backup_page.eject, Intent::EjectBackedUp);
        clicked(&self.backup_page.back, Intent::Back);
        clicked(&self.info_page.back, Intent::Back);
        let format = &self.format_page;
        clicked(&format.erase, Intent::Erase);
        clicked(&format.try_again, Intent::FormatAgain);
        clicked(&format.back, Intent::Back);
        clicked(&format.add, Intent::SetUpFormatted);
        let weak = Rc::downgrade(self);
        format.label.connect_changed(move |entry| {
            if let Some(window) = weak.upgrade() {
                window.send(Intent::FormatLabel(entry.text().to_string()));
            }
        });
        for (button, file_system) in [(&format.exfat, Format::ExFat), (&format.ext4, Format::Ext4)]
        {
            let weak = Rc::downgrade(self);
            button.connect_toggled(move |button| {
                if button.is_active()
                    && let Some(window) = weak.upgrade()
                {
                    window.send(Intent::FormatFileSystem(file_system));
                }
            });
        }
        let weak = Rc::downgrade(self);
        format.understood.connect_toggled(move |button| {
            if let Some(window) = weak.upgrade() {
                window.send(Intent::FormatUnderstood(button.is_active()));
            }
        });
        let setup = &self.setup_page;
        clicked(&setup.choose, Intent::OpenChoose);
        clicked(&setup.save, Intent::SaveSetup);
        clicked(&setup.back, Intent::Back);
        clicked(&setup.start_new, Intent::StartNewSetup);
        clicked(&self.choose_page.done, Intent::CloseChoose(true));
        clicked(&self.choose_page.cancel, Intent::CloseChoose(false));
        // Closing asks the app, which may ask the user first, or refuse.
        let weak = Rc::downgrade(self);
        self.window.connect_close_request(move |_| {
            let Some(window) = weak.upgrade() else {
                return glib::Propagation::Proceed;
            };
            if !window.closing.get() {
                window.send(Intent::Close);
            }
            // GTK ignores `close()` while it asks whether to close, so the app letting Babawus
            // close just now is seen here.
            if !window.closing.get() {
                return glib::Propagation::Stop;
            }
            // The log windows close with Babawus, which would otherwise go on running for them.
            window.close_log_windows();
            glib::Propagation::Proceed
        });
        let weak = Rc::downgrade(self);
        self.list.connect_row_selected(move |_, row| {
            if let Some(window) = weak.upgrade() {
                let name = row.map(|row| row.widget_name().to_string());
                window.send(Intent::Select(name));
            }
        });
        for (&action, button) in &self.details.buttons {
            clicked(button, Intent::Act(action));
        }
        let weak = Rc::downgrade(self);
        self.menu.connect_active_notify(move |menu| {
            if menu.is_active()
                && let Some(window) = weak.upgrade()
            {
                window.send(Intent::MenuOpened);
            }
        });
    }

    /// The menu's actions, and those of the rows and the history.
    fn add_actions(self: &Rc<Self>) {
        let language = self.app.borrow().language();
        let action = |name: &str, parameter: bool, state: Option<glib::Variant>| {
            let parameter = parameter.then_some(glib::VariantTy::STRING);
            let action = match state {
                Some(state) => gio::SimpleAction::new_stateful(name, parameter, &state),
                None => gio::SimpleAction::new(name, parameter),
            };
            self.window.add_action(&action);
            action
        };
        let intent_of = |name: &str,
                         parameter: bool,
                         state: Option<glib::Variant>,
                         intent: fn(&str) -> Option<Intent>| {
            let weak = Rc::downgrade(self);
            action(name, parameter, state).connect_activate(move |_, parameter| {
                let parameter = parameter
                    .and_then(|parameter| parameter.str())
                    .unwrap_or("");
                if let Some(window) = weak.upgrade()
                    && let Some(intent) = intent(parameter)
                {
                    window.send(intent);
                }
            });
        };
        intent_of(
            "language",
            true,
            Some(language.code().to_variant()),
            |code| languages().find(code).map(Intent::ChooseLanguage),
        );
        intent_of("advanced", false, Some(false.to_variant()), |_| {
            Some(Intent::SwitchAdvanced)
        });
        // "Remind me at login", in the menu under Advanced: an entry in the autostart folder,
        // which every desktop reads (issue 174).
        intent_of("reminder", false, Some(false.to_variant()), |_| {
            Some(Intent::SwitchReminder)
        });
        // Each row's Eject, with the name of its row (issues 134 and 183).
        intent_of("eject-stick", true, None, |name| {
            Some(Intent::Eject(name.to_owned()))
        });
        intent_of("start-backup", false, None, |_| Some(Intent::StartBackup));
        // "Show in the log", for a run in the history, by its run ID.
        intent_of("show-in-log", true, None, |run_id| {
            Some(Intent::ShowInLog(run_id.to_owned()))
        });

        let weak = Rc::downgrade(self);
        action("help", false, None).connect_activate(move |_, _| {
            if let Some(window) = weak.upgrade() {
                window.show_help();
            }
        });
        if let Some(app) = self.window.application() {
            app.set_accels_for_action("win.help", &["F1"]);
        }
        let weak = Rc::downgrade(self);
        action("about", false, None).connect_activate(move |_, _| {
            if let Some(window) = weak.upgrade() {
                window.show_about();
            }
        });
    }

    fn simple_action(&self, name: &str) -> Option<gio::SimpleAction> {
        self.window
            .lookup_action(name)
            .and_then(|action| action.downcast::<gio::SimpleAction>().ok())
    }

    /// Sends `intent` to the app, and shows what came of it. What drawing the view itself
    /// causes is ignored.
    fn send(self: &Rc<Self>, intent: Intent) {
        if self.drawing.get() {
            return;
        }
        self.app.borrow_mut().intent(intent);
        self.update();
    }

    /// Does what the app asks of the window, and draws its view.
    fn update(self: &Rc<Self>) {
        let effects = self.app.borrow_mut().take_effects();
        for effect in effects {
            match effect {
                Effect::OpenLog(name) => self.open_log(name),
                Effect::OpenRestore(name) => self.open_restore(name),
                Effect::CloseRestore(name) => {
                    let restore_window = self.restore_windows.borrow_mut().remove(&name);
                    if let Some(restore_window) = restore_window {
                        restore_window.close();
                    }
                }
                Effect::OpenFolder(folder) => {
                    let uri = gio::File::for_path(folder).uri();
                    // The file manager not opening changes nothing about the restore.
                    let _ =
                        gio::AppInfo::launch_default_for_uri(&uri, None::<&gio::AppLaunchContext>);
                }
                Effect::Gone(names) => self.close_windows_of(&names),
                Effect::Close => {
                    self.closing.set(true);
                    self.window.close();
                    return;
                }
            }
        }
        let view = self.app.borrow().view();
        self.drawing.set(true);
        self.draw_texts(view.language);
        self.window.set_title(Some(view.title));
        self.title.set_label(view.title);
        match view.advanced_marker {
            Some((marker, tooltip)) => {
                self.advanced_marker.set_label(marker);
                self.advanced_marker.set_tooltip_text(Some(tooltip));
                self.advanced_marker.set_visible(true);
            }
            None => self.advanced_marker.set_visible(false),
        }
        self.draw_menu(&view.menu);
        self.draw_screen(&view.screen, view.language);
        self.draw_restore_windows();
        self.draw_log_windows();
        self.drawing.set(false);
        self.draw_question(view.question.as_ref());
    }

    /// Sets the texts that only change with the language.
    fn draw_texts(&self, language: Language) {
        if self.shown_language.replace(Some(language)) == Some(language) {
            return;
        }
        self.details
            .logo
            .set_tooltip_text(Some(Text::Logo.get(language)));
        for (&action, button) in &self.details.buttons {
            button.set_label(action.label(language));
        }
        self.format_page.set_texts(language);
        if let Some(help_window) = self.help_window.borrow().clone() {
            help_window.set_language(language);
        }
    }

    fn draw_menu(&self, shown: &MenuView) {
        if let Some(action) = self.simple_action("language") {
            action.set_state(&shown.chosen.to_variant());
        }
        if let Some(action) = self.simple_action("advanced") {
            action.set_state(&shown.advanced_on.to_variant());
            action.set_enabled(shown.advanced_enabled);
        }
        if let Some(action) = self.simple_action("reminder")
            && let Some((_, on)) = shown.reminder
        {
            action.set_state(&on.to_variant());
        }
        if self.shown_menu.borrow().as_ref() == Some(shown) {
            return;
        }
        let submenu = gio::Menu::new();
        for (code, name) in &shown.languages {
            let item = gio::MenuItem::new(Some(name), None);
            item.set_action_and_target_value(Some("win.language"), Some(&code.to_variant()));
            submenu.append_item(&item);
        }
        let menu = gio::Menu::new();
        menu.append_submenu(Some(shown.language), &submenu);
        menu.append(Some(shown.advanced), Some("win.advanced"));
        if let Some((reminder, _)) = shown.reminder {
            menu.append(Some(reminder), Some("win.reminder"));
        }
        menu.append(Some(shown.help), Some("win.help"));
        menu.append(Some(shown.about), Some("win.about"));
        self.menu.set_menu_model(Some(&menu));
        self.menu.set_tooltip_text(Some(shown.tooltip));
        *self.shown_menu.borrow_mut() = Some(shown.clone());
    }

    fn draw_screen(&self, screen: &Screen, language: Language) {
        let name = match screen {
            Screen::Start(start) => {
                self.draw_start(start, language);
                "start"
            }
            Screen::Backup(backup) => {
                self.draw_backup(backup, language);
                "backup"
            }
            Screen::Info(info) => {
                self.draw_info(info, language);
                "info"
            }
            Screen::Format(format) => {
                self.draw_format(format, language);
                "format"
            }
            Screen::Setup(setup) => {
                self.draw_setup(setup, language);
                "setup"
            }
            Screen::Choose(choose) => {
                self.choose_page.draw(choose);
                "choose"
            }
        };
        let was = self.shown_screen.replace(name);
        if was == name {
            return;
        }
        if was == "choose" {
            self.choose_page.close();
        }
        // A screen that is shown anew starts at the top (issue 118).
        if let Some(child) = self.screens.child_by_name(name) {
            crate::scroll::to_top(&child);
        }
        self.screens.set_visible_child_name(name);
    }

    fn draw_start(&self, start: &StartView, language: Language) {
        let mut rows = self.rows.borrow_mut();
        let same_rows = rows.len() == start.rows.len()
            && rows
                .iter()
                .zip(&start.rows)
                .all(|(row, shown)| row.row.widget_name() == shown.name.as_str());
        if !same_rows {
            self.list.remove_all();
            *rows = start
                .rows
                .iter()
                .map(|shown| {
                    let row = new_row(&shown.name);
                    self.list.append(&row.row);
                    row
                })
                .collect();
        }
        for (row, shown) in rows.iter().zip(&start.rows) {
            row.label.set_label(&shown.row.label);
            row.stick
                .set_paintable(Some(&icons::stick(shown.row.babawus)));
            row.row.set_tooltip_text(Some(&shown.row.tooltip));
            row.spinner.set_visible(shown.row.checking);
            row.eject.set_tooltip_text(Some(&shown.row.eject_tooltip));
            row.eject.set_sensitive(shown.eject_enabled);
            match &shown.start_backup {
                Some(start_backup) => {
                    row.start_backup.set_label(start_backup.label);
                    row.start_backup.set_sensitive(start_backup.enabled);
                    row.start_backup
                        .set_tooltip_text(Some(&start_backup.tooltip));
                    row.start_backup.set_visible(true);
                }
                None => row.start_backup.set_visible(false),
            }
        }
        let selected = start.selected.as_ref().and_then(|selected| {
            rows.iter()
                .find(|row| row.row.widget_name() == selected.as_str())
        });
        match selected {
            Some(row) => self.list.select_row(Some(&row.row)),
            None => self.list.unselect_all(),
        }
        self.draw_details(&start.details, language);
    }

    fn draw_details(&self, details: &DetailsView, language: Language) {
        let widgets = &self.details;
        let (details, notice) = match details {
            DetailsView::Empty {
                text,
                advice,
                notice,
            } => {
                widgets.plug_in.set_label(text);
                set_optional(&widgets.empty_advice, *advice);
                set_optional(&widgets.empty_notice, notice.as_deref());
                widgets.pages.set_visible_child_name("empty");
                return;
            }
            DetailsView::Stick { details, notice } => (details, notice),
        };
        widgets.empty_notice.set_visible(false);
        set_optional(&widgets.notice, notice.as_deref());
        widgets.pages.set_visible_child_name("medium");
        widgets.title.set_label(&details.label);
        widgets.status.set_label(&details.status);
        widgets.spinner.set_visible(details.mark.is_none());
        widgets.mark.set_visible(details.mark.is_some());
        if let Some(mark) = details.mark {
            widgets.mark.set_paintable(Some(&icons::mark(mark)));
        }
        widgets.about.set_label(&details.about);
        match &details.last_backup {
            Some((text, skipped)) => {
                widgets.last_backup.set_label(text);
                widgets.last_backup.set_visible(true);
                widgets.skipped.set_visible(*skipped);
                widgets
                    .skipped
                    .set_tooltip_text(Some(Text::SkippedMark.get(language)));
            }
            None => {
                widgets.last_backup.set_visible(false);
                widgets.skipped.set_visible(false);
            }
        }
        set_optional(&widgets.explanation, details.explanation.as_deref());
        for (action, button) in &widgets.buttons {
            match details.buttons.iter().find(|shown| shown.action == *action) {
                Some(shown) => {
                    button.set_visible(true);
                    button.set_tooltip_text(Some(&shown.tooltip));
                }
                None => button.set_visible(false),
            }
        }
        widgets
            .buttons_line
            .set_visible(!details.buttons.is_empty());
    }

    fn draw_backup(&self, backup: &BackupView, language: Language) {
        match backup {
            BackupView::Progress { label, shown } => {
                self.backup_page.show_progress(label, shown, language);
            }
            BackupView::Names { label, shown } => {
                self.backup_page.show_names(label, shown, language);
            }
            BackupView::Verdict {
                label,
                shown,
                notice,
                ejecting,
            } => {
                self.backup_page
                    .show_verdict(label, shown, notice.as_deref(), *ejecting, language);
            }
        }
    }

    fn draw_info(&self, info: &InfoView, language: Language) {
        let page = &self.info_page;
        match info {
            InfoView::Loading { label, heading } => page.show_loading(label, *heading, language),
            InfoView::History {
                label,
                rows,
                advanced,
            } => page.show_history(label, rows.as_deref(), *advanced, language),
            InfoView::Coverage { label, shown } => page.show_coverage(label, shown, language),
        }
    }

    fn draw_format(&self, format: &FormatView, language: Language) {
        let page = &self.format_page;
        match format {
            FormatView::Choosing {
                target,
                label,
                file_system,
                understood,
                label_problem,
                warning,
                can_format,
                ext4_allowed,
                ext4_note,
            } => {
                page.set_target(target.as_ref());
                if page.label.text() != label.as_str() {
                    page.label.set_text(label);
                }
                let chosen = match file_system {
                    Format::ExFat => &page.exfat,
                    Format::Ext4 => &page.ext4,
                };
                chosen.set_active(true);
                page.understood.set_active(*understood);
                page.show_choice(label_problem.as_deref(), warning.as_deref(), *can_format);
                page.show_ext4(*ext4_allowed, *ext4_note);
            }
            FormatView::Working { label } => page.show_working(label, language),
            FormatView::Result(shown) => page.show_result(shown),
        }
    }

    fn draw_setup(&self, setup: &SetupView, language: Language) {
        let page = &self.setup_page;
        match setup {
            SetupView::Loading { label, notice } => {
                page.show_instead(label, Instead::Loading, notice.as_deref(), language);
            }
            SetupView::Message {
                label,
                text,
                start_new,
                notice,
            } => page.show_instead(
                label,
                Instead::Message(text, *start_new),
                notice.as_deref(),
                language,
            ),
            SetupView::Overview {
                label,
                shown,
                allow_any_names,
                notice,
                busy,
            } => page.show_overview(
                label,
                shown,
                *allow_any_names,
                notice.as_deref(),
                *busy,
                language,
            ),
        }
    }

    /// Shows the app's question, unless it is showing already, and closes one it no longer
    /// asks. The answer goes back to the app.
    fn draw_question(self: &Rc<Self>, question: Option<&Question>) {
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
            .default_button(question.cancel as i32)
            .modal(true);
        if let Some(detail) = &question.detail {
            dialog = dialog.detail(detail);
        }
        let closing = gio::Cancellable::new();
        let serial = question.serial;
        let weak = Rc::downgrade(self);
        dialog
            .build()
            .choose(Some(&self.window), Some(&closing), move |answer| {
                let Some(window) = weak.upgrade() else { return };
                // A question that was closed because the app no longer asks it isn't answered.
                let current = window
                    .shown_question
                    .borrow()
                    .as_ref()
                    .map(|(each, _)| *each);
                if current != Some(serial) {
                    return;
                }
                window.shown_question.take();
                let answer = answer.ok().and_then(|button| usize::try_from(button).ok());
                window.send(Intent::Answer(answer));
            });
        *self.shown_question.borrow_mut() = Some((serial, closing));
    }

    /// Opens the log window of the medium named `name`, or brings it to the front.
    fn open_log(self: &Rc<Self>, name: String) {
        let open = self.log_windows.borrow().get(&name).cloned();
        if let Some(log_window) = open {
            log_window.window.present();
            return;
        }
        let Some(app) = self.window.application() else {
            return;
        };
        let log = self.app.borrow().log_file(&name);
        let weak = Rc::downgrade(self);
        let changed = name.clone();
        let log_window = LogWindow::open(&app, log.as_deref(), move || {
            if let Some(window) = weak.upgrade() {
                window.send(Intent::Log {
                    name: changed.clone(),
                    intent: LogIntent::Changed,
                });
            }
        });
        let weak = Rc::downgrade(self);
        let closed = name.clone();
        log_window.window.connect_close_request(move |_| {
            if let Some(window) = weak.upgrade() {
                window.log_windows.borrow_mut().remove(&closed);
                window.app.borrow_mut().intent(Intent::Log {
                    name: closed.clone(),
                    intent: LogIntent::Closed,
                });
            }
            glib::Propagation::Proceed
        });
        self.log_windows.borrow_mut().insert(name, log_window);
    }

    /// Draws each open log window.
    fn draw_log_windows(&self) {
        let open: Vec<(String, Rc<LogWindow>)> = self
            .log_windows
            .borrow()
            .iter()
            .map(|(name, open)| (name.clone(), Rc::clone(open)))
            .collect();
        for (name, log_window) in open {
            let view = self.app.borrow().log_view(&name);
            if let Some(view) = view {
                log_window.draw(&view);
            }
        }
    }

    /// Opens the Restore window of the medium named `name`, or brings it to the front (issue
    /// 161).
    fn open_restore(self: &Rc<Self>, name: String) {
        let open = self.restore_windows.borrow().get(&name).cloned();
        if let Some(open) = open {
            open.window.present();
            return;
        }
        let Some(app) = self.window.application() else {
            return;
        };
        let host = RestoreHostOf {
            window: Rc::downgrade(self),
            name: name.clone(),
        };
        let restore_window = RestoreWindow::open(&app, Rc::new(host));
        self.restore_windows
            .borrow_mut()
            .insert(name, restore_window);
    }

    /// Draws each open Restore window.
    fn draw_restore_windows(&self) {
        let open: Vec<(String, Rc<RestoreWindow>)> = self
            .restore_windows
            .borrow()
            .iter()
            .map(|(name, open)| (name.clone(), Rc::clone(open)))
            .collect();
        for (name, restore_window) in open {
            let view = self.app.borrow().restore_view(&name);
            if let Some(view) = view {
                restore_window.draw(&view);
            }
        }
    }

    /// Closes the log and Restore windows of media that have gone, stopping a restore that is
    /// going on (issues 135 and 161).
    fn close_windows_of(&self, names: &[String]) {
        for name in names {
            let log_window = self.log_windows.borrow_mut().remove(name);
            if let Some(log_window) = log_window {
                log_window.window.close();
            }
            let restore_window = self.restore_windows.borrow_mut().remove(name);
            if let Some(restore_window) = restore_window {
                restore_window.close();
            }
        }
    }

    /// Closes every log and Restore window, and the Help, which close with Babawus.
    fn close_log_windows(&self) {
        let restore_windows: Vec<Rc<RestoreWindow>> = self
            .restore_windows
            .borrow_mut()
            .drain()
            .map(|(_, open)| open)
            .collect();
        for restore_window in restore_windows {
            restore_window.close();
        }
        let help_window = self.help_window.borrow_mut().take();
        if let Some(help_window) = help_window {
            help_window.window.close();
        }
        let open: Vec<Rc<LogWindow>> = self
            .log_windows
            .borrow_mut()
            .drain()
            .map(|(_, open)| open)
            .collect();
        for log_window in open {
            log_window.window.close();
        }
    }

    /// Opens the Help, or brings it to the front if it is open (issue 154).
    fn show_help(self: &Rc<Self>) {
        let open = self.help_window.borrow().clone();
        if let Some(help_window) = open {
            help_window.window.present();
            return;
        }
        let Some(app) = self.window.application() else {
            return;
        };
        let help_window = HelpWindow::open(&app, self.app.borrow().language());
        let weak = Rc::downgrade(self);
        help_window.window.connect_close_request(move |_| {
            if let Some(window) = weak.upgrade() {
                window.help_window.borrow_mut().take();
            }
            glib::Propagation::Proceed
        });
        *self.help_window.borrow_mut() = Some(help_window);
    }

    fn show_about(&self) {
        let language = self.app.borrow().language();
        let dialog = AboutDialog::builder()
            .transient_for(&self.window)
            .modal(true)
            .program_name("Babawus")
            .version(babawus_core::VERSION)
            .comments(text::about_comments(language))
            .logo(&icons::logo())
            .website("https://github.com/ziggymax/babawus")
            .build();
        // GTK gives the first selectable text the focus, which selects all of it: the name.
        // Nothing in the dialog needs copying (`ui-review/UiReview.md` W05 at ccbfb96).
        unselectable(dialog.upcast_ref());
        // The comment is markup, which `AboutDialog` would show as it is (issue 132).
        use_markup_for(dialog.upcast_ref(), &text::about_comments(language));
        dialog.present();
    }
}

fn wrapping_label() -> Label {
    Label::builder().wrap(true).xalign(0.0).build()
}

/// The details pane, and the widgets in it that change. From the top: the label, the stick's
/// details, a thin line, and the explanation, which starts with the status and holds every
/// message about the stick. See `ui-review/UiReview.md` item G01 at ccbfb96.
fn details_widgets() -> (DetailsWidgets, Overlay) {
    // A long name is cut short rather than widening the window (issue 183).
    let title = Label::builder()
        .xalign(0.0)
        .ellipsize(gtk4::pango::EllipsizeMode::End)
        .build();
    title.add_css_class("babawus-title");
    let about = wrapping_label();
    about.add_css_class("dim-label");
    // As tall as the logo, so that the line below it passes under the logo.
    let heading = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(4)
        .margin_end(LOGO_ROOM)
        .height_request(LOGO_SIZE - MARGIN / 2)
        .build();
    heading.append(&title);
    heading.append(&about);

    let mark = icons::image(&icons::mark(start_screen::Mark::Ready), MARK_SIZE);
    let spinner = Spinner::builder().spinning(true).build();
    let status = Label::builder().xalign(0.0).build();
    let status_row = Box::new(Orientation::Horizontal, 8);
    status_row.append(&mark);
    status_row.append(&spinner);
    status_row.append(&status);
    let last_backup = Label::builder().xalign(0.0).build();
    let skipped = icons::image(&icons::mark(start_screen::Mark::Attention), MARK_SIZE);
    let last_backup_row = Box::new(Orientation::Horizontal, 8);
    last_backup_row.append(&last_backup);
    last_backup_row.append(&skipped);
    let explanation = wrapping_label();
    let notice = wrapping_label();
    notice.set_visible(false);
    let explained = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(6)
        .build();
    explained.append(&status_row);
    explained.append(&last_backup_row);
    explained.append(&explanation);
    explained.append(&notice);

    // The everyday buttons, then the advanced ones, on one row that wraps like words when the
    // window is narrow, or the texts are long, as in German, so that the window needn't grow
    // (issue 134).
    let actions = action_row();
    let mut buttons = HashMap::new();
    for action in Action::ALL {
        let button = Button::builder().halign(Align::Start).build();
        actions.append(&button);
        buttons.insert(action, button);
    }
    let buttons_line = Separator::new(Orientation::Horizontal);

    let medium_page = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(SPACING)
        .build();
    medium_page.append(&heading);
    medium_page.append(&Separator::new(Orientation::Horizontal));
    medium_page.append(&explained);
    medium_page.append(&buttons_line);
    medium_page.append(&actions);

    let plug_in = Label::builder()
        .wrap(true)
        .justify(gtk4::Justification::Center)
        .valign(Align::Center)
        .halign(Align::Center)
        .build();
    plug_in.add_css_class("babawus-plug-in");
    let centred_label = || {
        Label::builder()
            .wrap(true)
            .justify(gtk4::Justification::Center)
            .halign(Align::Center)
            .visible(false)
            .build()
    };
    let empty_advice = centred_label();
    let empty_notice = centred_label();

    let empty_page = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(SPACING)
        .valign(Align::Center)
        .build();
    empty_page.append(&plug_in);
    empty_page.append(&empty_advice);
    empty_page.append(&empty_notice);

    let pages = Stack::builder().vexpand(true).build();
    pages.add_named(&medium_page, Some("medium"));
    pages.add_named(&empty_page, Some("empty"));

    let pane = Box::builder()
        .orientation(Orientation::Vertical)
        .margin_top(MARGIN)
        .margin_bottom(MARGIN)
        .margin_start(MARGIN)
        .margin_end(MARGIN)
        .hexpand(true)
        .build();
    pane.append(&pages);

    let logo = icons::image(&icons::logo_with_name(), LOGO_SIZE);
    logo.set_halign(Align::End);
    logo.set_valign(Align::Start);
    logo.set_margin_top(MARGIN / 2);
    logo.set_margin_end(MARGIN / 2);
    let overlay = Overlay::builder().child(&pane).build();
    overlay.add_overlay(&logo);

    let widgets = DetailsWidgets {
        pages,
        plug_in,
        empty_advice,
        empty_notice,
        title,
        mark,
        spinner,
        status,
        about,
        last_backup,
        skipped,
        explanation,
        buttons,
        buttons_line,
        notice,
        logo,
    };
    (widgets, overlay)
}

/// Makes the label under `widget` that shows `markup` as plain text show it as markup.
fn use_markup_for(widget: &gtk4::Widget, markup: &str) {
    if let Some(label) = widget.downcast_ref::<Label>()
        && label.label() == markup
    {
        label.set_use_markup(true);
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        use_markup_for(&current, markup);
        child = current.next_sibling();
    }
}

/// Makes every label inside `widget` unselectable.
fn unselectable(widget: &gtk4::Widget) {
    if let Some(label) = widget.downcast_ref::<Label>() {
        label.set_selectable(false);
    }
    let mut child = widget.first_child();
    while let Some(current) = child {
        unselectable(&current);
        child = current.next_sibling();
    }
}

/// A row of action buttons that wraps like words onto centred lines when it runs out of room.
fn action_row() -> Box {
    let row = Box::new(Orientation::Horizontal, 0);
    row.set_layout_manager(Some(crate::wrap::WrapLayout::new(8)));
    row
}

/// A new row of the media list, named by the udisks2 object path of the medium's file system.
fn new_row(object_path: &str) -> RowWidgets {
    let stick = icons::image(&icons::stick(false), STICK_SIZE);
    // A long name is cut short rather than widening the list (issue 183).
    let label = Label::builder()
        .xalign(0.0)
        .hexpand(true)
        .ellipsize(gtk4::pango::EllipsizeMode::End)
        .build();
    label.add_css_class("babawus-row-label");
    let spinner = Spinner::builder().spinning(true).build();
    let eject_symbol = icons::image(&icons::eject(), EJECT_SIZE);
    let eject = Button::builder()
        .child(&eject_symbol)
        .valign(Align::Center)
        .action_name("win.eject-stick")
        .action_target(&object_path.to_variant())
        .build();
    eject.add_css_class("circular");
    eject.add_css_class("babawus-eject");
    let stick_line = Box::builder()
        .orientation(Orientation::Horizontal)
        .spacing(SPACING)
        .build();
    stick_line.append(&stick);
    stick_line.append(&label);
    stick_line.append(&spinner);
    stick_line.append(&eject);
    let start_backup = Button::builder()
        .action_name("win.start-backup")
        .visible(false)
        .build();
    start_backup.add_css_class("suggested-action");
    start_backup.add_css_class("babawus-start-backup");
    let content = Box::builder()
        .orientation(Orientation::Vertical)
        .spacing(8)
        .margin_top(8)
        .margin_bottom(8)
        .margin_start(4)
        .margin_end(4)
        .build();
    content.append(&stick_line);
    content.append(&start_backup);
    let row = ListBoxRow::builder().child(&content).build();
    row.add_css_class("babawus-stick-row");
    row.set_widget_name(object_path);
    RowWidgets {
        row,
        stick,
        label,
        spinner,
        eject,
        start_backup,
    }
}

/// Shows `text` in `label`, or hides the label if there is none.
fn set_optional(label: &Label, text: Option<&str>) {
    label.set_label(text.unwrap_or_default());
    label.set_visible(text.is_some());
}

/// The way from the pages to the window, which is made after them.
#[derive(Clone, Default)]
struct Host(Rc<RefCell<std::rc::Weak<Window>>>);

impl Host {
    fn window(&self) -> Option<Rc<Window>> {
        self.0.borrow().upgrade()
    }
}

impl ChooseHost for Host {
    fn children(&self, entry: &Entry) -> Vec<Entry> {
        self.window()
            .map(|window| window.app.borrow().choose_children(entry))
            .unwrap_or_default()
    }

    fn row(&self, entry: &Entry) -> Option<Row> {
        self.window()?.app.borrow().choose_row(entry)
    }

    fn send(&self, event: ChooseEvent) {
        if let Some(window) = self.window() {
            window.send(Intent::Choose(event));
        }
    }
}

/// The way from a Restore window to the main window.
struct RestoreHostOf {
    window: std::rc::Weak<Window>,
    /// The name of the window's medium.
    name: String,
}

impl RestoreHost for RestoreHostOf {
    fn children(&self, item: &Item) -> Vec<Item> {
        self.window
            .upgrade()
            .map(|window| window.app.borrow().restore_children(&self.name, item))
            .unwrap_or_default()
    }

    fn row(&self, item: &Item) -> Option<RestoreRow> {
        self.window
            .upgrade()?
            .app
            .borrow()
            .restore_row(&self.name, item)
    }

    fn send(&self, intent: RestoreIntent) {
        if let Some(window) = self.window.upgrade() {
            window.send(Intent::Restore {
                name: self.name.clone(),
                intent,
            });
        }
    }
}
